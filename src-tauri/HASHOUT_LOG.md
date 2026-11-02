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
