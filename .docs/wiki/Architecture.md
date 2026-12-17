# Architecture

FormRig is one Rust engine with several hosts around it. The engine owns the document, every solver and every file format; it is compiled as a Python module, `frg_engine`, and loaded in-process by a FastAPI service. The window, the MCP server, the Assistant and the agent dock all reach the engine through that service and the engine's one command catalogue, so a person and an agent do exactly the same things. The desktop shell and the Android app package the same service and window.

## Top-level folders

| Path | What lives there |
| --- | --- |
| `native/` | The Rust workspace (`native/Cargo.toml`, version in `[workspace.package]`) with one crate per area in `native/crates/` |
| `backend/` | The FastAPI service: `backend/app/main.py`, routers in `backend/app/routers/`, services in `backend/app/services/`, settings and guards in `backend/app/core/`, the MCP server `backend/app/mcp_stdio.py`, AI model adapters in `backend/adapters/`, the desktop sidecar entry `backend/formrig_engine.py`, the Android entry `backend/formrig_android.py`, tests in `backend/tests/` |
| `frontend/` | The window (Vite, three.js): `frontend/src/engine/` (service client and event stream), `frontend/src/workspace/` (viewport and inspector tabs), `frontend/src/shell/` and `frontend/src/ui/` (menus, dialogs, preferences, themes, languages), `frontend/src/dock/` (the shared agent dock) |
| `src-tauri/` | Tauri 2 desktop shell: splash, the engine sidecar, the titlebar (`src-tauri/src/titlebar.rs`), window state |
| `android/` | Android app (Gradle, Kotlin, Chaquopy) |
| `setup/` | One script per task behind the `./formrig` launcher (`formrig.bat` on Windows), helpers in `setup/lib.sh` |
| `integrations/` | GoF receivers for Unity (`integrations/unity`) and Unreal (`integrations/unreal`) |
| `assets/` | Icon artwork and the bundled motion clips |
| `agents/` | `agents/manifest.json`, the family agent manifest |
| `.claude/skills/`, `.agents/skills/` | The `formrig-harness` and `formrig-rigging` skills |
| `docs/` | `docs/TESTING.md` (what the test suites cover) and the README images |

## The engine crates

| Crate | Area |
| --- | --- |
| `native/crates/frg-core` | The document: meshes, joints, animation |
| `native/crates/frg-io` | Reading and writing the file formats |
| `native/crates/frg-commands` | The single command registry: every command, its arguments, `dispatch`, and the undo history (`native/crates/frg-commands/src/history.rs`) |
| `native/crates/frg-py` | The PyO3 module `frg_engine` (`Engine.dispatch`, `glb`, `weights`, `preview_pack`, `catalogue`) |
| `native/crates/frg-rig`, `frg-skin`, `frg-weights`, `frg-quality`, `frg-analyze` | Skeleton building, binding, weight tools, quality report, mesh check |
| `native/crates/frg-control`, `frg-drive`, `frg-helpers` | Controls, drivers and correctives, helper joints |
| `native/crates/frg-blend` | Comparing and blending weight candidates by region |
| `native/crates/frg-face`, `frg-facefit`, `frg-morph`, `frg-lipsync` | Face rig, landmark fitting, shapes, lip sync |
| `native/crates/frg-spring`, `frg-anim`, `frg-retarget`, `frg-convert` | Secondary motion, clips, retargeting, adopting outside rigs |
| `native/crates/frg-export`, `frg-raster`, `frg-ai` | Export profiles and their checks, rasterised previews, AI model inputs and results |

## How an action flows

1. A menu item, a palette entry, a shortcut, the Assistant or an MCP tool names a catalogue command and its JSON arguments.
2. The window sends it to `POST /api/engine/dispatch` (`backend/app/routers/engine.py`), which accepts only the window's own key (`require_window`). The MCP server (`backend/app/mcp_stdio.py`) imports the same `app.services.engine` module in its own process.
3. `backend/app/services/engine.py` holds one `frg_engine.Engine` and calls `dispatch(name, args_json)`; the Rust side validates the arguments against the catalogue, runs the command and records a document change in the undo history.
4. The service publishes an event on `GET /api/events` (server-sent events, read by `frontend/src/engine/sse.ts`); the window fetches what changed (`/api/engine/glb`, `/api/engine/weights`, `/api/engine/preview_pack`) and patches the viewport and inspector.

Long jobs (AI models, add-on installs) run in the service with progress events. Nothing listens beyond 127.0.0.1.

## Hosts

- **Development:** `./formrig` runs uvicorn on 8370 and Vite on 5370.
- **Desktop:** `setup/freeze_backend` freezes `backend/formrig_engine.py` with PyInstaller into the sidecar `formrig-engine`; `src-tauri/src/main.rs` starts it with `FORMRIG_DATA_DIR` and ends it when the window closes. The same program answers `formrig-engine mcp` on stdio.
- **Android:** Chaquopy runs `backend/formrig_android.py` with `frg_engine` built for arm64; see [Android](Android).

## The contract

1. A new capability is a command in `native/crates/frg-commands` first. The window, the palette, the Assistant and MCP read it from the catalogue; nothing keeps a second list.
2. The window holds no rig logic: it renders engine state and sends commands.
3. Every document change is one undo step.
4. Agent-facing files (`agents/manifest.json`, the `.agents/skills/` mirror) are written by `./formrig agents sync`.
5. Read the area's HASHOUT log (`native/HASHOUT_LOG.md`, `backend/HASHOUT_LOG.md`, `frontend/HASHOUT_LOG.md`, `src-tauri/HASHOUT_LOG.md`, `android/HASHOUT_LOG.md`) before changing it.

## Related

[Getting started](Getting-Started) · [Agents and MCP](Agents-and-MCP) · [Android](Android) · [Development workflow](Development-Workflow)
