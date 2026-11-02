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

## v0.7.0 · GOF (routers/gof.py, routers/agent.py, integrations/)

- Receive folder is `FORMSCULPT_GOF`, else `~/Formsculpt/GoF` (formsculpt's default); FormRig does not set the variable. Entries listed: `target: "formrig"` or any GLB. Imported state is `<data>/gof_seen.json` (file to `sent`), so a resend shows as new. Import runs `file.import` on a file name inside the folder only.
- Send folder is `<data>/GoF`, `gof.json` in formsculpt's shape (`gof`, `app`, `version`, `up_axis`, `mm_per_unit`, `objects`) plus per entry `skin`, `joints`, `profile`, `up`. Files are `<stem>_<target>.<ext>` so targets never overwrite each other. Targets formcraft, formfabric, formsurface, blender, any: GLB through the `blender` profile; unity and unreal: FBX through their profiles. Findings and fixes come back in the reply; a profile with error findings writes nothing and answers 422 unless `options.force`.
- `POST /api/agent {"command":"load_rig","path"}` (or `args.path`) answers when the window token is sent or Agent link is on (`<data>/agent_link.json`, set by `POST /api/agent/link`, window guard). Only `load_rig`; `.frig` goes through `file.open`, the rest through `file.import`; the window refreshes from `engine.changed`.
- `/api/health` still reports `editor_linked: false`; `routers/system.py` is not GOF's, request filed to report `agent.link_on()`.
- Finding: formcraft's FBX converter fails on a FormRig FBX that embeds an animation with morph tracks ("Morph target name not found"); an FBX with `embed_anim: false` converts and shows its skeleton.
- `GET /api/gof` `targets[]` carry `running` and `version` for formcraft (8290, `FORMCRAFT_PORT`, `FORMCRAFT_SERVICE`), formfabric (8280, `FORMFABRIC_PORT`, `FORMFABRIC_SERVICE`) and formsurface (8766, `FORMSURFACE_PORT`, `FORMSURFACE_SERVICE`), ports read from each ref's own config. Probe is `GET /api/health` with urllib, proxy off, 0.6 s timeout, cached 3 s per app; Blender, Unity, Unreal and Any have no `running` key.

## v0.7.0 · CLOUD (core/outbound.py, services/secrets.py, services/cloud.py, routers/cloud.py, adapters/{tripo,meshy,anything_world})

- Preference `local_only` (default true) in `core/prefs.py`. One enforcement point, `core/outbound.py`: `require(purpose)` raises `LocalOnlyError` with the message the window shows, `urlopen(request, purpose, timeout)` checks then opens. Anything but an explicit false counts as on. Wired into `addons/registry.py` (`download`, `pip_install`) and `addons/rhubarb.py` (release list), which are every outbound path of the add-ons (mediapipe and usd go through `pip_install` and `download`). `models/installer.py` and `models/jobs.py` (HOST) read the same preference with their own check; they should call `outbound.require` so the message and rule stay single.
- Cloud adapters run as subprocesses, so they cannot call the host gate. The host hands them `FORMRIG_LOCAL_ONLY` and, only when it is off, `FORMRIG_CLOUD_KEY` through `services/cloud.env_for(adapter_id)` (never in argv, never logged; adapter stderr and errors are scrubbed of the key). An adapter started without `FORMRIG_LOCAL_ONLY=0` refuses to run and probes unavailable with the reason. HOST's `models/host.py::_env` must merge `cloud.env_for(adapter.id)` for `kind == "cloud"`; until it does, a real key never reaches an adapter.
- Keys: `services/secrets.py` adapted from formvis (service `formrig`, name = provider id). Password store through keyring (MIT) when the package and a working store exist; otherwise `<data>/keys/<id>.key`, mode 0600 in a 0700 folder, and `GET /api/cloud/status` says `store: "file"` with the sentence "No system password store is available here...". keyring is not in `requirements.txt`: adding it needs the owner's yes. A file key is moved into the store on first read and the file removed after a read-back.
- Routes (`/api/cloud`, window guard): `GET /status` (local_only, reason, keys store, per provider `configured` only, never the key or its tail), `GET|PUT /local-only {local_only}`, `PUT /{provider}/key {key}` (8 to 512 characters, no whitespace), `DELETE /{provider}/key`, `POST /{provider}/test` (403 `local_only` while on; cheap authenticated read: Tripo `GET /v3/account/balance`, Meshy `GET /openapi/v1/rigging?page_size=1`, Anything World `GET /user-processed-models?key=`). Providers: `tripo`, `meshy`, `anything_world`.
- Base address override: `FORMRIG_CLOUD_BASE_<ID>` environment variable only (for a mock or a vendor proxy), never settable through a route, so a window call cannot send a key elsewhere. Result downloads must be https unless that override is set, and never carry the key.
- Adapter flows from the vendors' documents. Tripo: `POST /v3/files` multipart (presign + PUT above 60 MB), `POST /v3/animations/rig-check`, `POST /v3/animations/rig` with `input`, `model` (default v3.0-20260909), `rig_type` (auto takes rig-check's), `spec` (biped only), `out_format: glb`, poll `GET /v3/tasks/{id}`, download `output.model_url`. Meshy: `POST /openapi/v1/rigging` with the mesh as a data URI and `height_meters`, poll `GET /openapi/v1/rigging/:id`, download `result.rigged_character_glb_url`. Anything World: `POST /rig` multipart, poll `GET /user-processed-model` (403 `Still processing` while running), download `model.rig.GLB`. Each manifest cites its endpoints and lists what is unverified.
- Vendors document no cancel call for Meshy or Anything World: cancel stops polling and the vendor job may still finish and bill. Tripo's cancel is likewise only a local stop here.
- Results are the vendor's GLB (`weights: null`); HOST imports it as a candidate.
## v0.7.0 · HOST (app/models, routers/models.py, adapters/stub)

- Model host extends the add-on framework: it reuses `registry.download`, `host_python`, `AddonError` and the one-thread-per-install job pattern, but keeps its own venv builder because model environments need a pinned python (`manifest.python`) and live in `<data>/models/<id>/`, not `<data>/addons/<id>/`. The host never imports adapter code: `<python> -u adapter.py` with JSON lines on stdio, stderr kept in `<job>/adapter.log`.
- Consent: install needs `accept_license`; any licence note of severity `conflict` also needs `accept_conflicts`. Code is fetched by pinned commit (init, fetch depth 1, checkout, `.git` removed), weights by sha256 (trust on first use is recorded when the manifest has none). Offline env vars are set for every non-cloud adapter so a model cannot fetch anything on its own.
- Network rule is `app.core.outbound.require`; cloud adapters get `cloud.env_for(id)` merged into their environment (probe and run).
- Adapters with no code, weights or requirements (stub, cloud) are never installed; they run on the host python. A manifest whose folder name differs from its id is skipped and listed under `skipped`.
- Result import: joints list, or a rigged GLB read by `glbread.py` (first glTF skin, JOINTS_n/WEIGHTS_n of the first skinned mesh, mesh 0). `.npz` weights need `weights` (V by J float) and `joint_names`; a small npy reader replaces numpy (not in the backend venv). Row vertex numbers must be the exported mesh order; no vertex transfer is done when a vendor re-meshes (not done).
- Jobs: one at a time, last 20 finished kept, cancel sends `cancel` then terminates by PID after 5 s. Events `models.job`.
- Stub adapter: placement from accessor min/max with node transforms, VRM names, optional nearest-bone soft weights (two bones).
## v0.7.0 · ADAPTERS (adapters/{unirig,skintokens,magicarticulate,puppeteer,make_it_animatable,byo,_common}, LICENCES.md)

- Shared code lives in `adapters/_common/rigio.py` (numpy only): stdio loop, job runner with cancel and process-tree kill, GLB reader, RigNet text parser, frame fit, weight writer. The folder name starts with `_` so discovery skips it; it must stay beside the adapters.
- Frame handling: model output is aligned to the input GLB by trying the 24 proper axis rotations plus uniform scale and translation, scored by mean nearest-neighbour distance; a fit worse than 5 percent of model size is an error, never a guess. Weights go to input vertices by nearest vertex, written for mesh 0 only.
- GPL forks (Michelangelo, PartField) are not in the code field: the installer fetches one repo, so they are commit-pinned codeload tarballs in `weights` (sha256 null, trust on first use), extracted at first run. Both are named in `conflict` licence notes, so consent needs `accept_conflicts`.
- `mesh2sdf` has no wheel: the requirement list carries `--no-binary mesh2sdf` beside the global `--only-binary :all:`; `tetgen` is pinned to 0.6.4 for the same reason. The host must keep that interplay.
- Offline mode: OPT-350m and Qwen3-0.6B configs ship as weights entries so `HF_HUB_OFFLINE=1` holds.
- Make-It-Animatable needs the gated `bones.fbx` from the Mixamo dataset: the probe says how to place it; the Auto-Rig Pro path of upstream is never called (clean-room rule 11).
- Puppeteer skinning is capped at 70 joints; above that the skeleton is returned alone and the host voxel bind runs.
- No dependency added to the repo. Per-model pins are in the manifests. No checkpoint was downloaded.
- Verified here: describe and probe through the host on 8860 (all five give `no_cuda`, `not_installed`); converters on synthetic samples built from the documented formats, not real model output.
