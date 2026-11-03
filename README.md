<p align="center">
  <img src="assets/formrig_folder_icon.png" alt="formrig logo" width="160" />
</p>

<h1 align="center">formrig</h1>

<p align="center"><b>The rigging studio of the form family: skeleton, skin, controls, face & retargeting from any mesh, on your own computer.</b></p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v0.13.0-f97316" alt="version v0.13.0" />
  <img src="https://img.shields.io/badge/Node.js-22-339933?logo=nodedotjs&logoColor=white" alt="Node.js 22" />
  <img src="https://img.shields.io/badge/Python-3.12%2B-3776AB?logo=python&logoColor=white" alt="Python 3.12+" />
  <img src="https://img.shields.io/badge/Rust-1.99.1-000000?logo=rust&logoColor=white" alt="Rust 1.99.1" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-555555" alt="license Apache-2.0" />
</p>

## What it is

formrig (FormRig in the app) is a desktop rigging studio for macOS, Linux & Windows, built in the image of its siblings formvis & formsculpt. It takes any mesh or an already rigged character & hands back a production rig: a skeleton, skin weights scored by a quality report, an IK & FK control rig, a face w/ the ARKit shapes & VRM expressions, secondary motion & retargeted animation, exported ready for Unity, Unreal, Godot, VRM, VRChat, Blender & Maya. Everything runs locally; the network stays off unless you turn a cloud service on w/ your own key. Projects save as `.frig` files.

**Stack:** Tauri 2 shell · vanilla TypeScript + Vite · three.js viewport · Python + FastAPI · Rust engine (`native/`, exposed to Python as `frg_engine`) · **Scale:** v0.13.0, 178 engine commands, 28 themes, 30 interface languages

## Highlights

- **Any character in** GLB, glTF, FBX, OBJ, STL, PLY, VRM & USD, or a mesh sent from formsculpt through GoF, & weight edits made in Unity or Unreal come back as a returned file you review & apply; a mesh check fixes scale, facing, origin & seams in one click
- **Guided or automatic** place markers like a one-click auto-rigger, let formrig guess them from the shape, or run an AI rigging model you choose; skeletons for humanoids, quadrupeds, birds, multi-legged creatures, tentacles, machines & props
- **Skin that holds** per-part binding, a quality report w/ range of motion cards, weight painting w/ layers, masks & flatten, twist & volume helpers that never lower range of motion, weight files (FormRig, Maya XML & JSON), & weight tools: hammer, move, copy & paste, transfer onto a re-meshed model w/ a harmonic fill, gradient, invert, levels & quantize
- **Pro control rig** IK & FK w/ snapping, space switching, stretch, spline spines, foot roll, fingers, three bone digitigrade legs, spline tails & tentacles w/ FABRIK drag, eye aim w/ VRM limits & pistons that key their stretch
- **See the deform live** linear blend, dual quaternion, a painted per-vertex mix of the two & Direct Delta Mush in the viewport w/ blend shapes & a stretch map, switched w/o a flash (delta mush is evaluated directly after a patent check, see [Patents and Deformers](.docs/wiki/Patents-and-Deformers.md))
- **Faces** eyes & landmarks found geometrically or w/ the MediaPipe add-on, a joint face rig, the ARKit 52 shapes, VRM presets & visemes, a hybrid profile that opens the jaw by bone, stylized mouths, a synthesised tongue, look shapes, & lip sync from a WAV
- **Secondary motion** spring chains, cloth grids that link neighbouring chains, jiggle bones, colliders & a VRChat PhysBones limit check
- **Adopt & retarget** keeps or renames rigs from Mixamo, Unreal, Unity, VRM, Character Creator, Rigify, Auto-Rig Pro & more w/o re-skinning, & retargets FBX, BVH & CMU clips onto humanoid or four-legged rigs w/ planted feet, hand reach, shared twist joints & stride & orient warping
- **Every target** GLB, glTF, FBX (w/ textures), VRM 1.0 & 0.x, USD & BVH, profiles for each engine, T pose or A pose output w/ armpit repair & a validator per profile; AI models run as consent downloads in their own environments, cloud services use your keys, & Local only is on by default
- **Agent ready** `./formrig mcp` (or `formrig-engine mcp` in the installed app) serves every engine command over MCP on stdio for Claude Code, Codex & Cursor, w/ a `formrig-rigging` skill that rigs a character end to end

## Quick Start

### Requirements

Node 22, Python 3.12+ & Rust (the pinned 1.99.1 installs through `https://rustup.rs`). Linux desktop builds also need the WebKitGTK 4.1 development packages. `./formrig doctor` checks them.

### macOS & Linux

```shell
chmod +x formrig_oc_install formrig
./formrig_oc_install
./formrig
```

Desktop app:

```shell
./formrig install-desktop
./formrig desktop dev
./build_app
```

### Windows

```shell
formrig_oc_install.bat
formrig.bat
```

### Ports

| Service | URL | Notes |
|---|---|---|
| Frontend | http://localhost:5270 | Vite dev server, HMR on 5271, `server.host` false, `strictPort` |
| Backend | http://127.0.0.1:8270 | FastAPI/uvicorn, local only; `./formrig serve` also serves the built interface here |

### Bring-your-own AI models

UniRig, SkinTokens, MagicArticulate & Puppeteer are recipes you install yourself bc of their licence conflicts; `recipes` lists them:

```shell
backend/venv/bin/python backend/adapters/byo/loader.py recipes
backend/venv/bin/python backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts
```

## Configuration

| Variable | Purpose |
|---|---|
| `FORMRIG_DATA_DIR` | where the engine keeps projects, models, received GoF files & settings (default `~/Formrig`) |
| `FORMRIG_PORT` | the backend port (default 8270; the desktop app uses a free port) |
| `FORMRIG_FRONTEND_PORT` | the Vite dev server port (default 5270, HMR one above) |
| `FORMRIG_CLIPS` | a different folder for the motion clip library |
| `FORMRIG_CORS_ORIGINS` | extra allowed origins for the backend, comma separated |
| `FORMRIG_ACCESS_LOG` | `1` turns the uvicorn access log on |
| `APPLE_SIGNING_IDENTITY` | optional: sign every binary of the macOS build made by `./build_app` |

Set them in the shell. No `.env` is read or committed; cloud keys go to the system password store.

## Architecture

```
formrig/
├── native/                the Rust engine workspace: one crate per area (rig, skin, weights, control, drive, face, spring, retarget, export, ai ...)
│   ├── crates/frg-commands  the single command registry read by the window, the palette & MCP
│   └── crates/frg-py        the PyO3 module frg_engine
├── backend/               the engine service (FastAPI): dispatch, files, jobs, AI adapter host, keys, GoF, the MCP server
│   └── adapters/          AI model adapters & bring-your-own recipes
├── frontend/              the interface (vanilla TS + Vite)
│   ├── src/workspace/     viewport, inspector tabs, controls, skin & paint, face, motion, retarget, export, deform preview
│   ├── src/shell/         Home, menus, title bar, status bar, session
│   ├── src/ui/            dialogs, controls, icons, i18n tables in 30 languages
│   └── src/styles/        tokens & stylesheets (tokens only, z-index from the scale)
├── src-tauri/             the desktop shell (Tauri 2): splash, reveal, engine sidecar, `.frig` association
├── setup/                 install, boot, freeze, desktop & i18n scripts behind ./formrig
├── integrations/          Unity & Unreal GoF receivers
├── .docs/wiki/            the GitHub wiki pages
├── .github/workflows/     CI: typecheck, engine build & clippy, i18n check, wiki publish
├── build_app              the desktop build, start to finish
└── assets/                motion clips & the icon artwork (repo-level art; the build uses only formrig_icon.png)
```

## Platform status

The Linux desktop build is built & opened here; the macOS & Windows bundles, the system password stores on them, & `formrig-engine mcp` from those installs are configured but untested. Local AI models need an NVIDIA GPU & were not run here; cloud services were tested against a mock vendor only. The live deform preview, 60,000 vertices included, was measured under software rendering (about 300 to 660 ms a frame); a frame cost on a real GPU is still open.

## Development

Branch & release rules are in [BRANCHING.md](BRANCHING.md); docs live in [.docs/wiki](.docs/wiki/Home.md). Changes follow the family's rules: single-region hand edits, zero DOM flash, tokens only, no emoji, decisions & removed code in the `HASHOUT_LOG.md` of `frontend/`, `backend/`, `native/` & `src-tauri/`, & the deformer patent guardrails in `CLAUDE.md`. Commits are Conventional Commits as `nodemode-ai <mackin@nodemode.ai>` w/o attribution trailers. Project skills are `formrig-harness` & `formrig-rigging` in `.claude/skills` & `.agents/skills`.

## Status

Early development, v0.13.0. Turns 1 to 8 built the planned app end to end, Turn 9 added advanced limbs, the live deform preview & weight tools, & Turn 10 added retarget & face pass 2, cloth grids & jiggle, FBX textures, the installed MCP entry & the Direct Delta Mush design-around. Turn 11 closed the open items w/ hand IK & orient warp, a quadruped pose bake & armpit repair, FABRIK drag & a scale channel, a lip-slit mouth & synthesised tongue, a binary deform preview w/ blend shapes & harmonic weight transfer; the armpit at 45 degrees on Michelle & Soldier, Soldier's mouth & real-GPU frame times stayed open. Turn 12 added the round trip from Unity & Unreal, paint layers, weight files & the blend mask, closed those armpit & mouth items w/ a fitted armpit & proportion-based mouth, corrected the rig name tables, & ran Rhubarb & an AppImage for real. Turn 13 applied the owner's add-on licence decisions (a headless MediaPipe w/ every licence part shown, Make-It-Animatable as a recipe that builds), added Add & Replace influences layers & Maya JSON weights, & fixed hard-edge returns, cloth snaps & the desktop hop; real-GPU frame times stay open. The owner's checks on real Mixamo & MPFB2 characters, real engines, GPUs & macOS & Windows machines are still to come.

## Contributors

- nodemode-ai · owner

## Licensing

Apache-2.0, Copyright 2026 NodeAgentc, Inc. See `LICENSE`, `NOTICE` & `LICENSES.md`.
