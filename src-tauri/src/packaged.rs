use std::ffi::OsString;
use std::process::Command;

pub fn launcher() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

const ENGINE: &str = if cfg!(windows) {
    "formrig-engine.exe"
} else {
    "formrig-engine"
};

pub fn engine_folder() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join("../Resources/engine"), dir.join("engine")]
        .into_iter()
        .map(|folder| folder.join(ENGINE))
        .find(|program| program.is_file())
}

pub fn command_line() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next()?;
    let rest: Vec<OsString> = args.collect();
    match first.to_str()? {
        "mcp" | "--mcp" => Some(hand_over(first, rest)),
        "run" if rest.first().is_some_and(|word| word == "mcp") => Some(hand_over(first, rest)),
        _ => None,
    }
}

fn hand_over(mode: OsString, rest: Vec<OsString>) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        eprintln!("formrig: cannot tell where the program is.");
        return 1;
    };
    let mut command = Command::new(engine_folder().unwrap_or_else(|| exe.with_file_name(ENGINE)));
    command.arg(mode).args(rest);
    if let Some(path) = launcher() {
        command.env("FORMRIG_LAUNCHER", path);
    }
    run(command)
}

#[cfg(unix)]
fn run(mut command: Command) -> i32 {
    use std::os::unix::process::CommandExt;
    let err = command.exec();
    eprintln!("formrig: the engine could not start: {err}");
    1
}

#[cfg(not(unix))]
fn run(mut command: Command) -> i32 {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("formrig: the engine could not start: {err}");
            1
        }
    }
}
