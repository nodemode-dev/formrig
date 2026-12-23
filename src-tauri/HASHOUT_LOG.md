# src-tauri HASHOUT_LOG

Decisions and removed code for the desktop shell, newest last.

## 0.1.0 · port from formfabric 0.12.0 and the formvis boot map

- Ported `main.rs`, `reveal.rs`, `traffic_lights.rs`, `text_edit.rs`, `window_state.rs`, `packaged.rs` by hand edits of copies. Boot constants kept family-wide: splash 360 by 200, 16 px radius (CSS and native), `SPLASH_MIN` 2.6 s, `BAR_FINISH` 220 ms, `FALLBACK` 20 s, title row 38 px, main window concealed at alpha 0 on macOS.
- Splash hook renamed `formrigSplashDone`, in `frontend/public/splash.html` and `reveal.rs` `show_main` together.
- Removed the updater: `tauri-plugin-updater`, the `check_for_update` and `install_update` commands, `FoundUpdate`, `UpdateReport`, `updater_configured`, the `plugins.updater` config block, their capability permissions and `build.rs` entries. formportal updates the app. The page must not call those two commands.
- Kept formfabric's child handling: `kill_backend` runs on `RunEvent::Exit`, on a renderer restart choice and on the failed-start dialog (SIGTERM, then kill), so the engine always exits with the shell and formportal is never blocked by a stray process.
- Engine contract: sidecar and folder name `formrig-engine`; env `FORMRIG_PORT=0`, `FRG_WINDOW_TOKEN`, `FORMRIG_LAUNCHER`, `FORMRIG_DATA_DIR` (from `--user-data-dir`). Window globals `__FRG_ENGINE__` and `__FRG_WINDOW__`, injected only when the page origin equals the engine URL.
- Project extension `.frig` in `PROJECT_EXT` and `fileAssociations` (role Editor, name "FormRig project"). Event names `formrig://open-paths` and `formrig://exit-requested`. Crash page scheme `formrig-shell`.
- `packaged::command_line` hands only `mcp` to the engine (formfabric also had `agents`, which FormRig does not ship).
- Drag and drop handler stays off (`disable_drag_drop_handler`) so files reach the page.
- `tauri.conf.json`: `devUrl` http://localhost:5270, `frontendDist` ../frontend/dist, `macOSPrivateApi` true, no `plugins` section. CSP `connect-src` also allows `blob:` and `data:` for viewport model loading. Resources ship `LICENSE` and `NOTICE` (this repo's notice file has no extension).
- macOS bundle override ships the one-folder engine as `Resources/engine` and drops `externalBin`.
- `Cargo.lock` started from formfabric's lock so crate versions match the sister; cargo dropped the updater crates and renamed the root package.
- Icon: original skeleton chain (four joints, bones, dashed IK target ring) on the family dark tile, paint colours #3A7BFF #9A5CFF #FF4F7A #FFAE2B. Source `assets/formrig_icon.svg`, 1024 px `assets/formrig_icon.png`, monochrome `assets/formrig_glyph.svg`. The set in `src-tauri/icons` was produced with `@tauri-apps/cli@2.12.3 icon` from a scratch copy; formfabric ships the same six files and no Square logos, so none are kept.
- Scripts: `setup/freeze_backend` freezes one-folder on macOS (signs every nested Mach-O when `APPLE_SIGNING_IDENTITY` is set) and one-file sidecar elsewhere, then runs `--selfcheck`; `build_app` accepts `--config FILE` and passes it to `tauri build`; `--no-install` kept. Env overrides `FRG_TARGET`, `FRG_PYI_ARCH`, `FRG_BUNDLES`. Dropped formfabric's agents.py data file, ptyprocess/winpty hidden imports, terminal service imports and the wasm engine step.
- The sidecar also gets `FORMRIG_DESKTOP=1` and `FORMRIG_PARENT_PID` (the shell's own pid). The engine's parent watch then exits it within about 1.5 s when the shell dies abnormally; `kill_backend` covers clean exits. FormPortal blocks updates while any process under the install folder runs, so the engine must never outlive the window.

## v0.8.0 · RELEASE

- Icons: the set in `src-tauri/icons` was checked against `assets/formrig_icon.svg` rendered with rsvg-convert (the 1024 px PNG matches it exactly; 32, 128, 256 and 512 px differ by resampling only). Kept as is: six files, icns with every size, ico with 16 to 256.
- `build_app` and `build_app.bat` install `@tauri-apps/cli@2.12.3` with `--no-save` when `frontend/node_modules/.bin/tauri` is missing, because `frontend/package.json` does not list the CLI. `FRG_TAURI_ARGS` passes extra flags to `tauri build` (used here for `--ignore-version-mismatches`, see below).
- Closed by the lead: `src-tauri/Cargo.lock` had tauri 2.12.5 while `@tauri-apps/api` was 2.11.1, so `tauri build` refused without the flag. `@tauri-apps/api` is now 2.12.4 (published 2026-10-14) in `frontend/package.json` and its lock.
- Closed by the lead: `collapsible_match` at `src/main.rs:417`; the quit check is now a guard on the `ExitRequested` arm.
- CI: `./formrig i18n check` runs in the scripts job. The macOS signing walk in `freeze_backend` was dry-run with stub `file` and `codesign`: deepest files first, symlinks and data skipped, executable last.
- Drafts for formcompiler, formportal and formsculpt are in the planning sidecar `drafts/`.

## v0.10.0 · PARENT

- Icon: the owner supplied a new app icon (a rendered bone chain with IK rings on the dark tile, 1024 px RGBA with its own transparent margin and shadow). It is now `assets/formrig_icon.png`, the source the build scripts already use; the six files in `src-tauri/icons` were regenerated from it with `@tauri-apps/cli 2.12.3 icon` in scratch (Square, Android and iOS outputs not kept, as before). The old vector source `assets/formrig_icon.svg` is removed because it no longer matches; `assets/formrig_glyph.svg` stays as the monochrome mark for small UI uses. Checked at 32 and 128 px.

## v0.12.0 · ROUNDTRIP

- A `.frgreturn` file (JSON manifest of edits sent back from Unity or Unreal) is accepted wherever a `.frig` was: the single-instance callback (Windows and Linux argv) and `RunEvent::Opened` (macOS) both pass through `is_project`, which now also accepts the new extension; `open_paths` splits the two kinds. A return is not sent to the page: the shell posts `{"path": ...}` to `/api/gof/return/open` with the window token over a plain `std::net::TcpStream` (HTTP/1.1, `Connection: close`, 2 s connect and 5 s read and write timeouts) on a short thread, so the page need not be loaded and no crate was added. The engine port and token are stored in `Opens` when the sidecar prints its port; a return that arrives earlier waits in `Opens.returns` and is posted then (one lock covers both, so none is lost). `tauri.conf.json` gains the `frgreturn` file association (role Viewer, mime `application/x-formrig-return`).
- Not compiled here: the machine has no webkit2gtk, so `src-tauri` does not build. The new helpers `is_return` and `post_return` were copied to a scratch crate and run against the engine on 8910 (posted, 200, 6 ms); `hand_over`, `link_engine` and the `open_paths` change use only calls already in the file, and were read through, not built. No Tauri plugin was added (deep links stay deferred as in research 27).
- Left alone: the macOS `RunEvent::Opened` arm still filters through `is_project`, so a double click on a `.frgreturn` reaches `open_paths` and the same split.

## v0.13.0 · SHELL

- First real build: `cargo build` in `src-tauri` (debug, WebKitGTK 4.1) compiled with no warnings. Hop proved under Xvfb with a session bus, the engine on 8960 (a scratch launcher script in the gitignored `binaries/` stood in for the sidecar and pinned port and data dir; removed afterwards): time from launch to the `gof.return` event was about 1.5 s cold (argv at start, includes engine boot), 0.55 to 0.68 s through a second instance, and the same through `gio open` with a scratch desktop entry for `application/x-formrig-return`. One shell and one engine remained.
- Fixed: a `.frgreturn` given as a relative path on the first launch was never posted, because the engine requires an absolute path and `setup` passed no working directory to `paths_from_args`. `setup` now passes the process working directory, as the single-instance callback already did with the cwd it receives.

## v0.16.0 · the Windows installer ends a running engine

- `windows/hooks.nsh`, wired through `bundle.windows.nsis.installerHooks`, runs `"$SYSDIR\taskkill.exe" /F /T /IM formrig-engine.exe` before install and before uninstall, then waits 800 ms. An engine left running (a window that did not quit cleanly, or the hard kill on Windows quit that leaves no time for the engine's own teardown) held `formrig-engine.exe` and its folder open, so the installer stopped with a file-in-use error. `formrig-engine.exe` is the one engine name on Windows (`externalBin` and `packaged::ENGINE`). The MSI is unchanged.

## v0.16.0 · the AppImage on Wayland desktops

- `src/system_wayland.rs` is the family's module from FormVis 2.10.1 with `FORMRIG_BUNDLED_WAYLAND` and the `formrig:` message. On Linux, `main()` calls `system_wayland::use_system_wayland()` right after `packaged::command_line()` (the `formrig engine` and `formrig mcp` subcommands exit there and never open a window), before the builder. In an AppImage it starts the window once more with the system's `libwayland-*` in `LD_PRELOAD`, so a newer Mesa EGL no longer stops WebKitGTK with `EGL_BAD_PARAMETER`; `FORMRIG_BUNDLED_WAYLAND=1` keeps the AppImage's own copies. deb, rpm and Flatpak builds are not AppImages and are untouched.

## v0.16.0 · the AppImage's entry in the applications menu

- `src/desktop_entry.rs` is the family's module, unchanged. `DESKTOP` names `ai.nodemode.formrig` (the bundle identifier, also the icon name), FormRig, the catalogue summary as the comment and `Graphics;3DGraphics;`. The builder manages `DesktopEntry` on Linux and `setup` calls `desktop_entry::sync` first, which runs after the Wayland restart in `main()`. Only an AppImage (`APPIMAGE` set) writes `~/.local/share/applications/ai.nodemode.formrig.desktop` and copies its hicolor icons; deb and rpm installs have their own entry.
- `desktop_entry_status` and `desktop_entry_set(on)` are in `invoke_handler` on every system: on Linux they answer the module's status, elsewhere `{ "outcome": "none", "appimage": false, "enabled": false, "path": "" }`. Both are in `build.rs` and allowed in `capabilities/default.json`, since the window is the engine's remote origin.

## v0.16.0 · the interface size

- `src/ui_scale.rs` is the family's module, unchanged: the scale is the web view's own page zoom (sharp text, the monitor's scaling still applies on top), kept in `ui-scale.json` in the app's config folder, clamped to 50 to 200%. `ui_scale::apply` runs at `PageLoadEvent::Started` in the main window's `on_page_load`, before the existing `Finished` branch, so a reload paints at the kept size. `ui_scale_get` and `ui_scale_set` are in `invoke_handler` and `build.rs`, and the capability allows them and `core:webview:allow-set-webview-zoom`.
- `window_state::ui_zoom` and the zoom kept in the window place stay as they are: no page calls `ui_zoom`, so `place.zoom` stays 0 and `restore` never zooms. The family scale is the one the window uses.

## v0.16.1 · Tauri 2.13, matching the window's npm packages

- `tauri build` checks that the `tauri` crate and `@tauri-apps/api` are on the same minor release and stops when they are not. Dependabot moved `@tauri-apps/api` and `@tauri-apps/cli` to 2.13.0 while `Cargo.lock` kept `tauri` 2.12.5, so every desktop build of 0.16.0 stopped before bundling. When Dependabot moves the npm packages to a new minor release, `Cargo.lock` has to move in the same change: `cargo update -p tauri -p tauri-build -p tauri-plugin-dialog -p tauri-plugin-shell -p tauri-plugin-single-instance -p webkit2gtk` in `src-tauri`, then `setup/notices.py` to rewrite the notices. Run it from a Python 3.12 environment with the backend's requirements and with `npm ci` done in `frontend`: without the window's packages the npm entries lose their licence texts, and the runtime entry names the Python it runs on. A new crate that publishes no licence file needs its texts in `licenses/crates/<name>-<version>` with a `SOURCE.txt`, or `tests/rb04/test_setup_notices.py` fails.
- Tauri 2.13 uses gtk 0.19 and webkit2gtk 3, so the Linux-only `webkit2gtk` dependency behind `window_state::watch_renderer` is on 3 as well; two majors would each link `gtk-3` and Cargo refuses that. `rust-version` is 1.92, the oldest Rust tauri 2.13 builds with; with 1.77.2 Cargo's resolver kept tauri on 2.12.

## v0.17.0 · FormRig's own titlebar (discussion #43, CONTRACTS.md C4)

- `src/titlebar.rs` is FormAvatar 0.17.0's module with FormRig's name, and one change: `titlebar_set` only writes `titlebar.json` in the app's config folder and never calls `set_decorations`, so the window is never redrawn with other decorations after it shows; the setting takes effect at the next start.
- `main()` builds the main window with `.decorations(titlebar::decorated(&handle))`: decorated on macOS (the traffic lights over the page's 38 px title row, overlay style as before) and on Linux when "Use the desktop's titlebar" is on; undecorated on Windows and by default on Linux. A first initialization script sets `window.__FORMRIG_TITLEBAR` to `mac`, `desktop` or `own` before any page script, so the page's boot script picks its classes before the first paint.
- `titlebar_get` and `titlebar_set` are in `invoke_handler` and `build.rs`, and the capability allows them with `core:window:allow-start-resize-dragging` (the page's resize edges) and `core:window:allow-internal-toggle-maximize`. `core:window:allow-set-decorations` is gone: nothing changes decorations at run time any more.
- macOS keeps only the global menu bar, built from the page's command list (`ui/native-menu.ts`); no menu bar is drawn in any window there.
- Removed code: none in the shell.

## v0.23.0 · the engine's start has a limit

- `src/engine_start.rs` is FormWav's and FormFabric's pattern with FormRig's names. The window waited for ever for an engine that never printed its address, and `setup` panicked (`expect`) when the engine program was missing or could not be spawned. Now a missing program, a refused spawn, an engine that stops, one that is silent for 90 seconds and a window that cannot be built each end in one dialog with a plain sentence, the engine's last 12 lines and the path of its log (`Logs/formrig-engine.log` in the data folder, `--user-data-dir` and `FORMRIG_DATA_DIR` honoured), and the app quits. After an exit the shell waits one more second for the lines still in the pipe.
- The spawn failure is reported from its own thread, because `blocking_show` may not run on the main thread inside `setup`.
- Removed code: the two `expect` calls on the engine and the sentence "The FormRig engine failed to start. Please relaunch the app."

## v0.23.0 · the Windows engine in one folder, and run mcp

- `tauri.windows.conf.json` ships `binaries/formrig-engine-files` beside the sidecar: a one-file engine unpacked itself into %TEMP% at every start and security software can hold it there past the window's limit. `setup/freeze_backend.bat`, which FormCompiler calls through `formrig.bat`, builds `--onedir --contents-directory formrig-engine-files` and checks the engine where its folder is beside it. Linux and macOS are unchanged.
- `packaged::command_line` hands `run mcp` and `--mcp` to the engine as it does `mcp`.

## v0.23.0 · what the window remembers

- `window_store.rs` is FormPath's file with FormRig's name. The engine listens on a new port at every start and a web view keeps localStorage per origin, port included, so the theme, the panel sizes and the dock tour's flag were lost at each start. The first initialization script puts the kept entries back before any page script runs, then saves every change to `window-store.json` in the app's config folder through `window_store_set` (in `build.rs`, the handler list and the capability; a missing one fails silently). It answers the engine's own origin only.

## v0.23.1 · no browser menu on the plain page

- `window_state.rs` `CRASH_PAGE` carries one line of script that cancels `contextmenu`: the page replaces the window's own, so the window's guard (`frontend/src/ui/browser-menu.ts`) is not in it. It has no text field, so nothing is kept.
