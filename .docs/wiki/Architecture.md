# Architecture

FormRig is one Rust engine with several hosts around it. The engine owns the document, every solver and every file format; it is compiled as a Python module, `frg_engine`, and loaded in-process by a FastAPI service. The window, the MCP server, the Assistant and the agent dock all reach the engine through that service and the engine's one command catalogue, so a person and an agent do exactly the same things. The desktop shell and the Android app package the same service and window.

## Top-level folders

| Path | What lives there |
| --- | --- |
| `native/` | The Rust workspace (`native/Cargo.toml`, version in `[workspace.package]`) with FormRig's own crates in `native/crates/`, `native/form3d.json` (the record of the form3d engine pack) and `native/form3d-tests/` (FormRig's tests of the pack's crates) |
| `vendor/` | The form3d engine pack, unpacked by `setup/form3d.py` after its SHA-256 matches the record; not in git and outside the Cargo workspace folder |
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

Eleven crates, and since 0.19.0 three more (`frg-body`, `frg-pose` and `frg-motion`) since 0.20.0 a fourth (`frg-facesolve`) and since 0.21.0 `form3d-export` (with `frg-groom`, `frg-look`, `frg-measure` and `frg-mouth`, which it needs and FormRig does not call), which carry their own crate versions, come from form3d, the Form family's shared 3D engine pack, published from nodemode-dev/formai-binaries as a source archive. `native/form3d.json` is the pack's record (version, download address, SHA-256, crate versions, licences); `setup/form3d.py` downloads the archive, refuses it unless its SHA-256 and size match the record, and unpacks it to `vendor/form3d-<version>/`, and `[workspace.dependencies]` in `native/Cargo.toml` points at the crates there by path. `FORM3D_ARCHIVE` names a local archive instead of the download, checked the same way. The engine build, the engine check, the native tests, the Android build and CI run the step before cargo; `./formrig engine fetch` runs it alone. The pack's crates keep their own crate version (0.17.1), which FormRig does not report. Since 0.18.1 FormRig writes its own version (from `frg-io`) as the generator of saved projects and exported files and reports it from the engine, and records the pack version from `native/form3d.json` beside it where there is room: the `engine` field of a `.frig` manifest, `system.version`, the catalogue's `form3d` and `frg_engine.form3d_version()`.

| Crate | Where | Area |
| --- | --- | --- |
| `frg-core` | form3d | The document: meshes, joints, animation |
| `frg-io` | `native/crates` | Reading and writing the file formats |
| `frg-commands` | `native/crates` | The single command registry: every command, its arguments, `dispatch`, and the undo history (`native/crates/frg-commands/src/history.rs`) |
| `frg-py` | `native/crates` | The PyO3 module `frg_engine` (`Engine.dispatch`, `glb`, `weights`, `preview_pack`, `catalogue`) |
| `frg-rig`, `frg-skin`, `frg-weights`, `frg-analyze` | form3d | Skeleton building, binding, weight tools, mesh check |
| `frg-quality` | `native/crates` | Quality report |
| `frg-control`, `frg-drive` | form3d | Controls and IK, skin evaluation, drivers and correctives |
| `frg-helpers` | `native/crates` | Helper joints |
| `frg-blend` | `native/crates` | Comparing and blending weight candidates by region |
| `frg-face`, `frg-facefit`, `frg-morph` | form3d | Face rig, landmark fitting, shapes |
| `frg-lipsync` | `native/crates` | Lip sync |
| `frg-anim` | form3d | Clips, BVH and ASF/AMC, sampling, range of motion |
| `frg-spring`, `frg-retarget`, `frg-convert` | `native/crates` | Secondary motion, retargeting, adopting outside rigs |
| `frg-motionlib` | `native/crates` | The motion library: opens the unpacked form3d-motion pack, builds a `frg_pose` skeleton of the open character from the retarget chain map, and runs `frg-motion`'s retarget, idle and loop |
| `frg-facerig` | `native/crates` | The face controls and eye motion: finds the 72 face control morphs on a character and sets them from poses, values or tracker names, and turns `frg-face`'s eye motion generator into a clip of eye joint rotations and lid, look and cheek morph weights |
| `frg-facesolve` | form3d | The face rig's control table, poses and tracker naming (its body-model solving is not used) |
| `frg-gameexport` | `native/crates` | The game export: converts the open document (joint parents from the node tree, parents first, metres, bind from the inverse binds) for form3d's `form3d-export`, samples clips, carries PNG and JPEG images and reads the written file back for the report. `form3d-export` is named so as not to meet FormRig's own `frg-export` |
| `form3d-export` | form3d | The game GLB: reduced humanoid skeleton, weights merged and reduced to 4 influences, sparse morph targets, animations |
| `frg-pose`, `frg-motion`, `frg-body` | form3d | Pose skeletons and floor model, clip format and retargeting from a clip library, body model data |
| `frg-export`, `frg-raster`, `frg-ai` | `native/crates` | Export profiles and their checks, rasterised previews, AI model inputs and results |

FormRig's tests of the form3d crates are in `native/form3d-tests`, one test target per original test file. A change to a form3d crate is made in the pack as a new version, then taken here by copying its record into `native/form3d.json`; the deformer guardrails (law 13 in `CLAUDE.md`) bind it either way.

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
