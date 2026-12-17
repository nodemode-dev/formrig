# Getting started

The short path from nothing to a running FormRig. [Install](Install) has every detail: the requirements table, the ports and the data folder, every command, the desktop bundle options and the optional add-ons.

## Download the app

The desktop app for macOS, Windows and Linux is built and released by formcompiler. Download it from formai.tools (the README's Download table links each platform) or install and update it through FormPortal. FormRig has no updater of its own.

FormRig for Android needs Android 14 or later on a 64-bit ARM (arm64) device. formcompiler builds the APK as the experimental `android` extra of a release and attaches it to that release as formrig-VERSION-android-arm64.apk. See [Android](Android).

## Run from source

Requirements: Node 22, Python 3.12 or newer, Rust 1.99.1 (pinned in `rust-toolchain.toml`) and git. Desktop builds also need the WebKitGTK 4.1 development packages on Linux and the Xcode command line tools on macOS.

macOS and Linux:

```bash
git clone git@github.com:nodemode-dev/formrig.git
cd formrig
./formrig_oc_install     # backend venv, the Rust engine built into it as frg_engine, frontend packages
./formrig doctor         # toolchain, installs and ports; prints ready when nothing needs fixing
./formrig                # service on 127.0.0.1:8370 and the window on http://localhost:5370
```

Windows (Command Prompt or PowerShell in the repository folder):

```bat
formrig_oc_install.bat
formrig.bat doctor
formrig.bat
```

`./formrig backend` and `./formrig frontend` start one half alone. `./formrig build` builds the window and `./formrig serve` serves it from the service on 8370. `FORMRIG_PORT` moves the service port and `FORMRIG_DATA_DIR` the data folder (`~/Formrig` by default).

## Build the desktop app

```bash
./formrig install-desktop   # PyInstaller and a check of the Rust and Tauri toolchain
./formrig desktop dev       # the Tauri window against the dev servers
./build_app                 # freeze the service, build the shell, produce an installable bundle (build_app.log)
```

On Windows use `build_app.bat` (the `setup/*.bat` twins carry the same steps). `./formrig desktop build` builds the window, freezes the service and runs `tauri build` without the install steps of `./build_app`; `./formrig app` runs `./build_app`.

## Run the tests

`./formrig test` runs the interface tests (vitest), the engine tests (pytest in `backend/`) and the native tests (`cargo test --workspace --locked` in `native/`); `./formrig test interface`, `engine` or `native` runs one layer. These are the suites CI runs. See [Development workflow](Development-Workflow).

## Next

[Architecture](Architecture) for how the parts fit, [Interface and files](Interface-and-Files) for the window, and [Check](Check) to begin a rig.
