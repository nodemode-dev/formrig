# Install

## Requirements

| Needs | Version | Why |
| --- | --- | --- |
| Node | 22 | the window and its build |
| Python | 3.12 or newer | the service and the engine module build |
| Rust | 1.99.1, pinned in `rust-toolchain.toml`; rustup installs it on the first cargo run | the engine |
| WebKitGTK 4.1 development packages | Linux desktop builds only | the Tauri shell |
| Xcode command line tools | macOS desktop builds only | the Tauri shell |

Rust is installed from https://rustup.rs. A first install compiles the engine from nothing, so expect a few minutes on a small machine.

## From a clone

```
git clone <repository> formrig
cd formrig
./formrig_oc_install
./formrig
```

`./formrig_oc_install` and `./formrig install` are the same script. It does three things in order:

1. Creates `backend/venv` and installs the pinned Python packages from `backend/requirements.txt`.
2. Builds the Rust engine and installs it into that venv as the module `frg_engine` (`./formrig engine build`).
3. Installs the pinned frontend packages in `frontend/` with `npm ci`.

`./formrig` then starts the service on `127.0.0.1:8270` and the window on `http://localhost:5270` and stops both on Ctrl+C. Open the window address in a browser. On Windows use `formrig.bat` and `formrig_oc_install.bat`.

`./formrig doctor` checks the toolchain, the installs and the two ports. It prints `ready` when nothing needs fixing.

## Ports and folders

| Setting | Default | Variable |
| --- | --- | --- |
| Service | 127.0.0.1:8270 | `FORMRIG_PORT` |
| Window (dev) | localhost:5270, HMR 5271 | `FORMRIG_FRONTEND_PORT` |
| Data folder | `~/Formrig` | `FORMRIG_DATA_DIR` |

The data folder holds imported uploads (`imports/`), lip sync audio (`audio/`), add-ons (`addons/`), AI model environments (`models/`, with your own recipes in `models/byo/<id>/`), the send folder for other apps (`GoF/`), the recent list and, only where the system has no password store, your cloud keys (`keys/`).

Both servers answer this computer only. Vite runs with `host: false` and `strictPort`, and uvicorn binds 127.0.0.1.

## Commands

| Command | Does |
| --- | --- |
| `./formrig` | service and window together |
| `./formrig backend`, `./formrig frontend` | one of the two |
| `./formrig engine build` | cargo and maturin into `backend/venv` |
| `./formrig engine check` | cargo check and clippy |
| `./formrig build` | production window into `frontend/dist` |
| `./formrig serve` | the built window served by the service on 8270 |
| `./formrig i18n extract`, `./formrig i18n check` | collect the English strings, check every language table |
| `./formrig mcp` | the agent server on stdio, see [MCP](MCP) |
| `./formrig doctor` | check the installation |
| `./formrig clean`, `./formrig clean --all` | remove build output, with `--all` also the venv and `node_modules` |

## Desktop app

```
./formrig install-desktop
./formrig desktop dev
./build_app
```

`install-desktop` installs PyInstaller and checks the Rust and Tauri toolchain. `./formrig desktop dev` runs the shell against the dev servers. `./build_app` freezes the service, builds the shell and produces an installable bundle. It writes every step to `build_app.log`. Flags: `--no-install` (macOS: leave the app where it was built), `--install` (Linux: install the `.deb` with apt), `--open`, `--clean`, and `--config FILE` to merge a Tauri config. Linux builds a `.deb` by default; set `FRG_BUNDLES=deb,rpm,appimage` for more. The shell starts the service on a free port and ends it when the window closes.

On macOS the freeze is a one-folder build. When `APPLE_SIGNING_IDENTITY` is set, the freeze script signs every nested Mach-O file. FormRig has no updater of its own: formportal installs and updates it.

## Optional add-ons

These install on demand, after you accept each licence, into `<data>/addons/<name>/` in their own environment:

| Add-on | Used for | Licence |
| --- | --- | --- |
| MediaPipe | face landmarks from images (about 400 MB) | Apache-2.0 |
| Rhubarb Lip Sync | better viseme timing | MIT |
| OpenUSD (`usd-core`) | USD export (about 224 MB) | TOST-1.0 |

Add-ons need Local only turned off while they download. See [Cloud and Local only](Cloud-and-Local-Only).
