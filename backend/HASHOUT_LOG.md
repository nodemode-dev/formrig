# HASHOUT_LOG · backend

Living context for the FastAPI engine service. What would be comments in `backend/` lives here, newest first. Read before editing.

## v0.3.0 · WEIGHTS

- `GET /api/engine/weights?joint=N` (window-guarded read like `/glb`, `joint` from -1 to 65535): `application/octet-stream` of little-endian float32, one value per vertex of every mesh in document order (the order `glb()` writes), `x-frg-epoch`, `x-frg-counts` (comma-separated vertex counts per mesh), `no-store`. `joint=-1` gives the dominant joint index per vertex as float32 (-1 for none). 204 with the epoch when the document has no skin, 400 when the joint does not exist. Bytes, counts and epoch are read under the engine lock.
- `services/engine.py` gained `weights(joint)` returning `(epoch, counts, bytes)`.
- `x-frg-counts` must be added to `expose_headers` in `main.py` for the cross-origin dev setup (not done here; main.py is not in this area).

## v0.1.0 · 2026-11-01

### Shape

- Ported from formfabric's service (Apache-2.0, nodemode-ai): core (isolation, loopback guard, prefs, quiet log, window guard), the engine, events and recent services, and the system, engine and events routers, renamed by hand. Left out for now: terminal, Claude Code, chat, scripting, plugins, MCP router, autosave and the terminal socket.
- `app/mcp_stdio.py` is a stub that prints `FormRig MCP arrives in a later version` to stderr and exits 2, so `./formrig mcp` has a target until Phase 24.

### Engine

- `services/engine.py` imports `frg_engine`; without it every engine route answers 503 with `the engine module is not built; run ./formrig engine build`, and `/api/health` reports `engine.native=false`.
- `engine.changed` is published inside `services.engine.dispatch` so every caller broadcasts it. `file.import`, `file.open` and `file.save` successes are noted in the recent list (`<data>/recent.json`, 20 entries, pruned of missing files).
- `GET /api/engine/glb` returns `Engine.glb()` bytes as `model/gltf-binary` with `x-frg-epoch` (exposed to CORS), or 204 when the document is empty. It reads under the same lock as dispatch, so bytes and epoch always agree.
- `POST /api/engine/upload`: filename reduced to its basename and `[A-Za-z0-9._ -]`, extension whitelist glb gltf fbx obj stl ply vrm frig, streamed to `<data>/imports/` in 1 MB blocks with a 2 GB cap (a partial file is deleted on any failure). `.frig` dispatches `file.open`, everything else `file.import`.

### Events

- `/api/events` is server-sent events in formfabric's shape: a `hello` first, then one unnamed `data:` JSON message per event, `{"seq","type":"engine.changed","epoch","name"}`, and `: ping` every 15 s. The type lives in the payload, not in an `event:` line, so one fetch-stream parser serves every message type.

### Process

- `formrig_engine.py` is the dev and PyInstaller entry. `FORMRIG_PORT` unset runs on 8270 in dev; 0 (the desktop shell) finds a free port before uvicorn starts so the `Uvicorn running on http://127.0.0.1:PORT` line names the real port. `FORMRIG_PARENT_PID` makes it exit with the shell. `--selfcheck` imports the whole app and exits 0 even before the native module is built.
- `boot_backend` runs `python formrig_engine.py` rather than `uvicorn --reload`, so dev and desktop share one entry; reload is off.
- `oc_install` is self-contained (it does not source `setup/lib.sh`) so the backend installs on its own.
- Window token: the desktop shell passes `FRG_WINDOW_TOKEN` (32 characters or more); the service pops it from its environment and accepts only the `x-frg-window` header on window routes. Without a token the exact-origin rule applies and a warning is logged. Every guarded route also requires a Host of 127.0.0.1 or localhost on a configured port. formfabric's in-app agent token is not ported.
- Env names: `FORMRIG_PORT`, `FORMRIG_FRONTEND_PORT`, `FORMRIG_DATA_DIR`, `FORMRIG_DIST`, `FORMRIG_DESKTOP`, `FORMRIG_CORS_ORIGINS`, `FORMRIG_ACCESS_LOG`, `FORMRIG_PARENT_PID`, `FRG_WINDOW_TOKEN`.

### Requirements

- fastapi 0.141.1, uvicorn[standard] 0.53.0, python-multipart 0.0.32, maturin 1.11.5; pyinstaller 6.22.3 for the desktop freeze (GPL-2.0 with the bootloader exception, a build tool only). macOS files are unpinned, as in formfabric. No terminal packages (ptyprocess, pywinpty).

## v0.5.0 · LIPSYNC (addons/rhubarb.py, addons/audio2face.py, routers/audio.py)

- Audio lives in `<data>/audio/` (wav, ogg; 512 MB cap; name collisions get a numeric suffix). `POST /api/audio/upload`, `GET /api/audio`, `GET /api/audio/{name}`. References to audio are a file name or an absolute path that resolves inside that folder.
- `POST /api/lipsync/basic`, `/rhubarb`, `/audio2face` (window guard). Basic and Rhubarb run the cues through `lipsync.apply`. Rhubarb answers 409 `{"addon":"rhubarb"}` when not installed; audio2face always answers 409 `{"addon":"audio2face"}`.
- Rhubarb add-on installs the official release zip for the platform (assets Rhubarb-Lip-Sync-<ver>-Linux, macOS, Windows .zip, read from the GitHub latest-release API; only urls under the project's release download prefix are accepted; sha256 checked when the API gives a digest), unpacks it with a path check, finds `rhubarb` beside a `res` folder, runs `--version`, and writes `installed.json`. Not verified here: the archive layout and the install itself (no release downloads in this sandbox).
- Command line: `rhubarb -f json --machineReadable -r <pocketSphinx|phonetic> --extendedShapes <GHX subset> [-d dialog.txt] <audio>`, all documented options; the input file is last; the result is read from stdout, failures from the `failure` event on stderr. Cues are validated (shape A to H or X, 0 <= start <= end).
- Audio2Face-3D is a slot: status reads "not available on this platform" unless `FORMRIG_AUDIO2FACE_SDK` names an existing folder, install always raises with the NVIDIA Open Model licence url, nothing is downloaded.

## v0.5.0 · FACE-AI (addons framework, mediapipe, routers/face.py)

- `app/addons/registry.py` lists module names lazily (`MODULES`); a missing file is skipped. One install thread per add-on, job state in memory (`idle|running|done|error`, fraction, message, error, open_url). `remove_tree` refuses anything outside `<data dir>/addons`. Venvs are built with `host_python()` (3.12 first) in a subprocess so a frozen sidecar does not try to clone its own interpreter.
- Routes under `/api/addons`: list and progress use the window read guard, install and delete the window guard; install needs `{"accept_license": true}` else 403.
- MediaPipe add-on: `mediapipe==0.10.32` binary wheels only in `<data>/addons/mediapipe/venv`, plus `face_landmarker.task` (float16, v1) from storage.googleapis.com checked against a pinned sha256. Measured size 403 MB. The detector runs as `python -I -c <RUNNER>` with a JSON request file, so nothing in the frozen app needs a script file. Transitive packages (numpy, opencv-contrib-python, matplotlib and others) are not pinned.
- `POST /api/face/landmarks/ai` renders views, runs the detector, fuses with the engine and stores source `mediapipe`. 409 `{"addon":"mediapipe"}` when not installed, 422 with per-view results when no face is found, 409 when the document epoch changes mid-run.

## v0.5.0 · CMU

- `EXTENSIONS` of the upload route gained `.asf` and `.amc`. With `purpose=clip` an `.asf` is only stored in `<data>/imports/` and the reply is `{"ok": true, "result": {"stored": path, "waiting_for": "amc"}}`; the `.amc` upload then runs `anim.import`, which finds the skeleton beside it. With `purpose=open` both answer 415 like `.bvh`.
- `GET /api/library/clips`: an entry's file may sit in a subfolder of the clips folder (resolved path must stay inside it); `.amc` entries need a `skeleton` entry naming an existing `.asf` and the reply adds `skeleton`. The frozen app already bundles the whole `assets/clips` tree (`--add-data` is recursive), so `cmu/` ships.
- Checked on port 8670 with the window token: 11 library clips (6 BVH, 5 CMU), asf then amc upload imported 141_16 on X Bot (22 mapped), amc upload with `purpose=open` gave 415.
- Finding for the owner of `setup/freeze_backend.bat`: line 16 has `"%ROOT%\assets\clips;clips"--collect-submodules` with no space, which breaks the Windows freeze.

## v0.6.0 · WRITERS (addons/usd.py, usd/convert.py, routers/export.py)

- Add-on `usd`: `usd-core==26.11` (TOST-1.0, PyPI METADATA says `LicenseRef-TOST-1.0`, no dependencies, binary wheels only) in `<data>/addons/usd/venv`, 224 MB measured, built by the host python (3.12 here). Registered by adding `usd` to `registry.MODULES`. Install, status and remove follow the mediapipe pattern; `installed.json` holds the version read from `Usd.GetVersion()`. Measured through the add-on API in a scratch data dir: the licence gate answers 403, install reaches `done`, delete returns `installed:false`.
- Route `POST /api/export/usd {"path"}` (window guard, prefix `/api/export`): absolute path ending in `.usd .usda .usdc .usdz`, existing folder. The engine writes a temporary GLB (`file.export`), the converter runs in the add-on venv as `python -I app/usd/convert.py request.json` and writes into a temporary folder, then the file is copied beside the target and renamed over it. Answers 409 `{"addon":"usd"}` when not installed, 422 for an empty document or a bad path, 503 without the engine, and `{path, bytes, usd: stats}` otherwise. `.usd` and `.usdc` are crate files, `.usdz` goes through `UsdUtils.CreateNewUsdzPackage`.
- Converter facts (OpenUSD UsdSkel documentation): a SkelRoot holds one Skeleton (`joints` as path tokens parents first, `bindTransforms` = inverse of the glTF inverse bind matrices, `restTransforms` = local to the parent joint), meshes with `skel:skeleton`, `primvars:skel:jointIndices` and `jointWeights` (element size = most influences on any vertex, zero padded), identity `geomBindTransform` (glTF skinned vertices are already in bind space), BlendShape prims with sparse `offsets`, `normalOffsets` and `pointIndices`, `skel:blendShapes` and `skel:blendShapeTargets`, and a SkelAnimation (`translations`, `rotations`, `scales`, `blendShapes`, `blendShapeWeights`) from the first glTF animation, bound with `skel:animationSource`. glTF column-major arrays are read as USD row-major matrices, which is the same transform in USD's row-vector convention. Joint names are made valid identifiers (`mixamorig:Hips` becomes `mixamorig_Hips`); the original names and glTF node indices are kept in `formrig:jointNames` and `formrig:jointNodes` on the Skeleton. UVs are flipped in v, materials become UsdPreviewSurface with the base colour.
- Non-joint nodes between joints are folded into the joint transforms (a static `pre` matrix), so an armature node above the root keeps its place. UsdSkel stores animation `scales` as half3, so a root joint scaled 0.01 (Mixamo FBX) reads back as 0.0100021: 0.2 mm on a 1.8 m character, measured.
- Verification with pxr (scratch, usd-core 26.11 in a venv built through the add-on): MPFB2 with face, ponytail and 75 ARKit shapes (72 joints, 13548 vertices): topology valid, bind transforms equal inverse(IBM) exactly, joint names equal, 2710 sampled vertices have the same influence sets and weights to 0, 75 blendshape names equal and sparse deltas within 1e-9, 95 weight samples within 7.7e-7. Walk clip on the same rig (299 frames at 60): joint skeleton-space translations equal the engine's `pose.solve` to 9e-7 m, and `ComputeSkinnedPoints` equals an independent linear blend skinning over 120 vertices and 5 times to 8.5e-7 m. X Bot with the same clip: 65 joints, 2.2e-4 m (the half scale). `UsdUtils.ComplianceChecker` (OpenUSD's own `complianceChecker.py`, fetched into scratch because the wheel does not ship `usdchecker`): 0 errors, 0 failed checks, 0 warnings on `.usdc`, `.usda` and `.usdz` output; the Usd Validation Framework with all 30 registered validators: 0 errors.
- Freeze note for the owner of the freeze script: `app/usd/convert.py` is run as a file, so the frozen sidecar needs `--add-data app/usd:app/usd` (there is no `__init__.py` on purpose, so it is not collected as a module that imports `pxr`).
- Not done: textures (the document stores none), more than the first clip, cubic spline interpolation (read as linear), joint scale held in float, unskinned meshes with morph targets bind to the skeleton without joint influences (not exercised), `UsdSkel` extents on the Skeleton and SkelRoot.
