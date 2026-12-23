#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tauri::{Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;

#[cfg(target_os = "linux")]
mod desktop_entry;
mod engine_start;
mod packaged;
mod reveal;
#[cfg(target_os = "linux")]
mod system_wayland;
mod text_edit;
mod titlebar;
mod traffic_lights;
mod ui_scale;
mod window_state;
mod window_store;

const PROJECT_EXT: &str = "frig";
const RETURN_EXT: &str = "frgreturn";
const FALLBACK_SIZE: (f64, f64) = (1323.0, 860.0);
const MIN_SIZE: (f64, f64) = (980.0, 640.0);
const SCREEN_FRACTION: f64 = 0.9;

#[cfg(target_os = "linux")]
const DESKTOP: desktop_entry::Spec = desktop_entry::Spec {
    id: "ai.nodemode.formrig",
    name: "FormRig",
    comment: "FormRig is a rigging studio for 3D characters: skeleton, skin, controls, face and retargeting from any mesh, on your own computer. Agents rig over MCP.",
    categories: "Graphics;3DGraphics;",
};

#[cfg(target_os = "linux")]
#[tauri::command]
fn desktop_entry_status(app: tauri::AppHandle, state: tauri::State<'_, desktop_entry::DesktopEntry>) -> desktop_entry::Status {
    desktop_entry::status(&app, &state, &DESKTOP)
}

#[cfg(target_os = "linux")]
#[tauri::command]
fn desktop_entry_set(app: tauri::AppHandle, state: tauri::State<'_, desktop_entry::DesktopEntry>, on: bool) -> Result<desktop_entry::Status, String> {
    desktop_entry::set_enabled(&app, &DESKTOP, on)?;
    Ok(desktop_entry::status(&app, &state, &DESKTOP))
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
fn desktop_entry_status() -> serde_json::Value {
    serde_json::json!({ "outcome": "none", "appimage": false, "enabled": false, "path": "" })
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
fn desktop_entry_set(on: bool) -> serde_json::Value {
    let _ = on;
    desktop_entry_status()
}

struct Backend(Mutex<Option<CommandChild>>);

#[derive(Default)]
struct Opens {
    ready: bool,
    paths: Vec<String>,
    returns: Vec<String>,
    link: Option<(u16, String)>,
}

struct OpenQueue(Mutex<Opens>);
struct ExitGate(AtomicBool);
struct RestartAfterExit(AtomicBool);

fn kill_backend(handle: &tauri::AppHandle) {
    let state = handle.state::<Backend>();
    let child = state.0.lock().ok().and_then(|mut slot| slot.take());
    if let Some(child) = child {
        #[cfg(unix)]
        {
            let pid = child.pid().to_string();
            let signal = |sig: &str| {
                std::process::Command::new("kill")
                    .args([sig, pid.as_str()])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            };
            if signal("-TERM") {
                for _ in 0..30 {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    if !signal("-0") {
                        return;
                    }
                }
            }
        }
        let _ = child.kill();
    }
}

fn renderer_choice(handle: &tauri::AppHandle, choice: window_state::Choice) {
    open_exit_gate(handle);
    match choice {
        window_state::Choice::Restart => {
            kill_backend(handle);
            handle.restart();
        }
        window_state::Choice::Quit => handle.exit(0),
    }
}

fn close_splash(handle: &tauri::AppHandle) {
    if let Some(splash) = handle.get_webview_window("splash") {
        let _ = splash.close();
    }
}

enum Step {
    Event(CommandEvent),
    Ended,
    Late,
}

fn start_limit(late: &tauri::async_runtime::Sender<Step>, limit: std::time::Duration) {
    let late = late.clone();
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        let _ = late.blocking_send(Step::Late);
    });
}

fn engine_failed(handle: &tauri::AppHandle, failure: engine_start::Failure, tail: &engine_start::Tail) {
    let args: Vec<String> = std::env::args().collect();
    let text = engine_start::message(&failure, &tail.lines(), engine_start::engine_log(user_data_dir_arg(&args)).as_deref());
    eprintln!("formrig: {text}");
    close_splash(handle);
    let _ = handle
        .dialog()
        .message(text)
        .title(engine_start::APP)
        .kind(MessageDialogKind::Error)
        .blocking_show();
    kill_backend(handle);
    handle.exit(1);
}

fn open_exit_gate(handle: &tauri::AppHandle) {
    handle.state::<ExitGate>().0.store(true, Ordering::SeqCst);
}

fn ask_page_to_quit(handle: &tauri::AppHandle) -> bool {
    if handle.state::<ExitGate>().0.load(Ordering::SeqCst) || window_state::loop_page_shown() {
        return false;
    }
    let ready = handle
        .state::<OpenQueue>()
        .0
        .lock()
        .map(|opens| opens.ready)
        .unwrap_or(false);
    if !ready || handle.get_webview_window("main").is_none() {
        return false;
    }
    handle.emit("formrig://exit-requested", ()).is_ok()
}

fn show_main_window(handle: &tauri::AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn is_return(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(RETURN_EXT))
}

fn post_return(port: u16, token: &str, path: &str) -> bool {
    use std::io::{Read, Write};
    use std::time::Duration;
    let name = serde_json::to_string(path).unwrap_or_else(|_| "\"\"".into());
    let body = format!("{{\"path\":{name}}}");
    let request = format!(
        "POST /api/gof/return/open HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nx-frg-window: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut buffer = Vec::new();
    let _ = stream.take(64).read_to_end(&mut buffer);
    String::from_utf8_lossy(&buffer).contains(" 200 ")
}

fn hand_over(handle: &tauri::AppHandle, paths: Vec<String>) {
    let link = match handle.state::<OpenQueue>().0.lock() {
        Ok(mut opens) => {
            if opens.link.is_none() {
                opens.returns.extend(paths.iter().cloned());
            }
            opens.link.clone()
        }
        Err(_) => None,
    };
    if let Some((port, token)) = link {
        std::thread::spawn(move || {
            for path in paths {
                post_return(port, &token, &path);
            }
        });
    }
}

fn link_engine(handle: &tauri::AppHandle, port: u16, token: &str) {
    let queued = match handle.state::<OpenQueue>().0.lock() {
        Ok(mut opens) => {
            opens.link = Some((port, token.to_string()));
            std::mem::take(&mut opens.returns)
        }
        Err(_) => Vec::new(),
    };
    if !queued.is_empty() {
        hand_over(handle, queued);
    }
}

fn open_paths(handle: &tauri::AppHandle, paths: Vec<String>) {
    let (returns, paths): (Vec<String>, Vec<String>) = paths.into_iter().partition(|path| is_return(path));
    if !returns.is_empty() {
        hand_over(handle, returns);
        show_main_window(handle);
    }
    if paths.is_empty() {
        return;
    }
    let send = match handle.state::<OpenQueue>().0.lock() {
        Ok(mut opens) => {
            if opens.ready {
                Some(paths)
            } else {
                opens.paths.extend(paths);
                None
            }
        }
        Err(_) => None,
    };
    if let Some(paths) = send {
        let _ = handle.emit("formrig://open-paths", paths);
        show_main_window(handle);
    }
}

fn is_project(path: &std::path::Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXT) || ext.eq_ignore_ascii_case(RETURN_EXT))
}

fn paths_from_args(args: &[String], cwd: Option<&str>) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| {
            let path = std::path::PathBuf::from(arg);
            let full = match cwd {
                Some(dir) if path.is_relative() => std::path::Path::new(dir).join(path),
                _ => path,
            };
            is_project(&full).then(|| full.to_string_lossy().into_owned())
        })
        .collect()
}

#[tauri::command]
fn take_pending_opens(queue: tauri::State<OpenQueue>) -> Vec<String> {
    match queue.0.lock() {
        Ok(mut opens) => {
            opens.ready = true;
            std::mem::take(&mut opens.paths)
        }
        Err(_) => Vec::new(),
    }
}

#[tauri::command]
fn confirm_exit(app: tauri::AppHandle, cancel: Option<bool>) {
    let restart = app
        .state::<RestartAfterExit>()
        .0
        .swap(false, Ordering::SeqCst);
    if cancel == Some(true) {
        return;
    }
    open_exit_gate(&app);
    if restart {
        kill_backend(&app);
        app.restart();
    }
    app.exit(0);
}

fn user_data_dir_arg(args: &[String]) -> Option<String> {
    args.iter()
        .enumerate()
        .find_map(|(i, a)| {
            a.strip_prefix("--user-data-dir=")
                .map(str::to_string)
                .or_else(|| {
                    (a == "--user-data-dir")
                        .then(|| args.get(i + 1).cloned())
                        .flatten()
                })
        })
        .filter(|dir| !dir.is_empty())
}

fn single_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_single_instance::Builder::<tauri::Wry>::new()
        .callback(|app, args, cwd| {
            open_paths(app, paths_from_args(&args, Some(&cwd)));
            show_main_window(app);
        })
        .build()
}

#[cfg(unix)]
fn fill_random(buf: &mut [u8]) -> std::io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(buf)
}

#[cfg(windows)]
fn fill_random(buf: &mut [u8]) -> std::io::Result<()> {
    #[link(name = "advapi32")]
    extern "system" {
        fn SystemFunction036(buffer: *mut u8, length: u32) -> u8;
    }
    let ok = unsafe { SystemFunction036(buf.as_mut_ptr(), buf.len() as u32) };
    if ok != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn window_token() -> String {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes).expect("the operating system gave no random bytes for the window token");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn window_script(url: &str, token: &str) -> String {
    let url = serde_json::to_string(url).unwrap_or_default();
    let token = serde_json::to_string(token).unwrap_or_default();
    format!("(function(){{if(location.origin!=={url})return;window.__FRG_ENGINE__={url};window.__FRG_WINDOW__={token};}})();")
}

fn main() {
    reveal::mark_launch();
    if let Some(code) = packaged::command_line() {
        std::process::exit(code);
    }
    #[cfg(target_os = "linux")]
    system_wayland::use_system_wayland();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "linux")]
    let builder = builder.manage(desktop_entry::DesktopEntry::default());
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(window_state::on_renderer_stopped);
    let app = builder
        .plugin(single_instance())
        .manage(OpenQueue(Mutex::new(Opens::default())))
        .manage(ExitGate(AtomicBool::new(false)))
        .manage(RestartAfterExit(AtomicBool::new(false)))
        .manage(window_state::Memory::default())
        .on_window_event(|window, event| {
            window_state::track(window, event);
            if window.label() == "main"
                && matches!(
                    event,
                    WindowEvent::Resized(_)
                        | WindowEvent::Focused(_)
                        | WindowEvent::ThemeChanged(_)
                        | WindowEvent::ScaleFactorChanged { .. }
                )
            {
                traffic_lights::place(window);
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && ask_page_to_quit(window.app_handle()) {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            take_pending_opens,
            confirm_exit,
            window_state::ui_zoom,
            traffic_lights::set_window_title,
            reveal::app_ready,
            text_edit::text_edit,
            desktop_entry_status,
            desktop_entry_set,
            ui_scale::ui_scale_get,
            ui_scale::ui_scale_set,
            titlebar::titlebar_get,
            titlebar::titlebar_set,
            window_store::window_store_set
        ])
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Backend(Mutex::new(None)))
        .setup(|app| {
            #[cfg(target_os = "linux")]
            desktop_entry::sync(app.handle(), &DESKTOP);
            let handle = app.handle().clone();
            reveal::round_splash(&handle);
            let launch_args: Vec<String> = std::env::args().collect();
            let launch_dir = std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned());
            open_paths(&handle, paths_from_args(&launch_args, launch_dir.as_deref()));
            let engine = match packaged::engine_folder() {
                Some(program) => Ok(app.shell().command(program)),
                None => app
                    .shell()
                    .sidecar("formrig-engine")
                    .map_err(|_| engine_start::Failure::Missing),
            };
            let token = window_token();
            let started = engine.and_then(|engine| {
                let mut sidecar = engine
                    .env("FORMRIG_PORT", "0")
                    .env("FORMRIG_DESKTOP", "1")
                    .env("FORMRIG_PARENT_PID", std::process::id().to_string())
                    .env("FRG_WINDOW_TOKEN", &token);
                if let Some(path) = packaged::launcher() {
                    sidecar = sidecar.env("FORMRIG_LAUNCHER", path);
                }
                if let Some(dir) = user_data_dir_arg(&launch_args) {
                    sidecar = sidecar.env("FORMRIG_DATA_DIR", dir);
                }
                sidecar
                    .spawn()
                    .map_err(|err| engine_start::Failure::NotStarted(err.to_string()))
            });
            let (mut rx, child) = match started {
                Ok(pair) => pair,
                Err(failure) => {
                    std::thread::spawn(move || {
                        engine_failed(&handle, failure, &engine_start::Tail::default())
                    });
                    return Ok(());
                }
            };
            *app.state::<Backend>().0.lock().unwrap() = Some(child);

            tauri::async_runtime::spawn(async move {
                let pattern = regex::Regex::new(r"http://127\.0\.0\.1:(\d+)").unwrap();
                let (tx, mut events) = tauri::async_runtime::channel::<Step>(64);
                let late = tx.clone();
                tauri::async_runtime::spawn(async move {
                    while let Some(event) = rx.recv().await {
                        if tx.send(Step::Event(event)).await.is_err() {
                            break;
                        }
                    }
                    let _ = tx.send(Step::Ended).await;
                });
                start_limit(&late, engine_start::ADDRESS_WAIT);
                let mut port: Option<u16> = None;
                let mut stopped = false;
                let mut tail = engine_start::Tail::default();
                let mut failure = engine_start::Failure::Stopped(None);
                while let Some(step) = events.recv().await {
                    let text = match step {
                        Step::Event(CommandEvent::Stdout(bytes) | CommandEvent::Stderr(bytes)) => {
                            String::from_utf8_lossy(&bytes).into_owned()
                        }
                        Step::Event(CommandEvent::Terminated(ended)) => {
                            failure = engine_start::Failure::Stopped(ended.code);
                            stopped = true;
                            start_limit(&late, engine_start::EXIT_WAIT);
                            continue;
                        }
                        Step::Event(_) => continue,
                        Step::Ended => break,
                        Step::Late if stopped => break,
                        Step::Late => {
                            failure = engine_start::Failure::TimedOut;
                            break;
                        }
                    };
                    for line in text.lines() {
                        tail.push(line);
                    }
                    port = pattern
                        .captures(&text)
                        .and_then(|found| found[1].parse::<u16>().ok());
                    if port.is_some() && !stopped {
                        break;
                    }
                    port = None;
                }
                drop(events);
                drop(late);
                match port {
                    Some(port) => {
                        link_engine(&handle, port, &token);
                        let url = format!("http://127.0.0.1:{port}");
                        let place = window_state::load(&handle);
                        let (width, height) = if place.width > 0.0 {
                            (place.width, place.height)
                        } else {
                            handle
                                .primary_monitor()
                                .ok()
                                .flatten()
                                .map(|monitor| {
                                    let logical =
                                        monitor.size().to_logical::<f64>(monitor.scale_factor());
                                    (
                                        logical.width * SCREEN_FRACTION,
                                        logical.height * SCREEN_FRACTION,
                                    )
                                })
                                .unwrap_or(FALLBACK_SIZE)
                        };
                        let builder = WebviewWindowBuilder::new(
                            &handle,
                            "main",
                            WebviewUrl::External(url.parse().unwrap()),
                        )
                        .title("FormRig")
                        .visible(reveal::BUILD_VISIBLE)
                        .background_color(reveal::BACKGROUND)
                        .inner_size(width, height)
                        .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
                        .decorations(titlebar::decorated(&handle))
                        .disable_drag_drop_handler()
                        .initialization_script(window_store::script(&handle, &url))
                        .initialization_script(format!("window.__FORMRIG_TITLEBAR = {:?};", titlebar::mode(&handle)))
                        .initialization_script(window_script(&url, &token))
                        .on_navigation({
                            let handle = handle.clone();
                            move |url| match window_state::shell_choice(url) {
                                Some(choice) => {
                                    renderer_choice(&handle, choice);
                                    false
                                }
                                None => true,
                            }
                        });
                        let builder = if place.width > 0.0 {
                            builder.position(place.x, place.y)
                        } else {
                            builder.center()
                        };
                        #[cfg(target_os = "macos")]
                        let builder = builder
                            .title_bar_style(tauri::TitleBarStyle::Overlay)
                            .hidden_title(true);
                        let builder = builder.on_page_load(|window, payload| {
                            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                                ui_scale::apply(window.as_ref());
                            }
                            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                                traffic_lights::place(&window.as_ref().window());
                            }
                        });
                        if let Ok(window) = builder.build() {
                            reveal::conceal(&window);
                            traffic_lights::place(&window.as_ref().window());
                            window_state::restore(&window, &place);
                            window_state::watch_renderer(&window);
                        } else {
                            engine_failed(
                                &handle,
                                engine_start::Failure::Window,
                                &engine_start::Tail::default(),
                            );
                        }
                    }
                    None => engine_failed(&handle, failure, &tail),
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the FormRig app");

    app.run(|handle, event| match event {
        RunEvent::Exit => {
            window_state::flush(handle);
            kill_backend(handle);
        }
        RunEvent::ExitRequested { api, .. } if ask_page_to_quit(handle) => {
            api.prevent_exit();
        }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let paths = urls
                .iter()
                .filter_map(|url| url.to_file_path().ok())
                .filter(|path| is_project(path))
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            open_paths(handle, paths);
            show_main_window(handle);
        }
        _ => {}
    });
}
