<h1 align="center">formrig</h1>

<p align="center"><b>Character rigging for the form family: skeleton, skin, controls, face and retargeting from any mesh, on your own computer.</b></p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v0.10.0-f97316" alt="version v0.10.0" />
  <img src="https://img.shields.io/badge/status-early%20development-555555" alt="status early development" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-555555" alt="license Apache 2.0" />
</p>

## Status

Early development, v0.10.0. FormRig opens a character (GLB, glTF, FBX, OBJ, STL, PLY, VRM), checks the mesh and fixes scale, facing, origin and seams in one click, places rig markers for you (or lets you drag them, mirrored), and builds a skeleton for humanoids, quadrupeds, birds, multi-legged creatures, tentacles, machines and props that you can edit joint by joint. It binds the skin automatically, part by part, scores the result with a quality report, lets you paint and repair weights, adds twist and volume helper joints, corrective shapes and drivers, and builds an IK and FK control rig you can pose and key, with three bone digitigrade legs, spline tails, tentacles and necks, eye aim and pistons. A live preview shows linear blend, dual quaternion and delta mush (evaluated directly from precomputed smoothing matrices, after a patent check) with a stretch map, and weight tools add hammer, move, copy and paste, transfer onto a re-meshed model, gradient, invert, levels and quantize. It rigs faces: it finds the eyes and face landmarks (geometrically or with the optional MediaPipe add-on), adds jaw, eye, lid, tongue and lip joints, and generates the ARKit shapes, the VRM expression presets and visemes, with a hybrid profile that opens the jaw by bone, mouth placement for stylized faces and look shapes for VRM, which you can preview, edit and sculpt. Spring chains make hair, tails and cloth follow the body, with cloth grids that link neighbouring chains and jiggle bones, and lip sync turns a WAV into a viseme track. It adopts rigs made elsewhere (Mixamo, Unreal, Unity, VRM, Character Creator, Rigify, Auto-Rig Pro and more), keeping or renaming their joints without re-skinning, and retargets animation (FBX, BVH, CMU ASF/AMC, a generated range of motion and a bundled library) onto any humanoid or four-legged rig with planted feet, shared twist joints and an optional stride warp. It saves `.frig` projects and exports GLB, glTF, FBX, VRM 1.0 and 0.x, USD and BVH, with ready profiles for Unity, Unreal, Godot, Mixamo, VRChat, Blender and Maya, T pose or A pose output, FBX textures, and a validator that checks each one. AI rigging models run as optional downloads in their own environments with their licences shown first: Make-It-Animatable is built in with its warnings, cloud services (Tripo, Meshy, Anything World) use your own keys, and UniRig, SkinTokens, MagicArticulate and Puppeteer are bring-your-own recipes that you install yourself because of their licence conflicts. Their results can be compared and blended region by region with FormRig's own weights. A Local only setting, on by default, keeps every network call off, and cloud keys go to the system password store. Rigs travel to and from the other Form apps, Blender, Unity and Unreal through the GoF folder. Agents (Claude Code, Codex, Cursor and others) drive the same commands through an MCP server over stdio, from the repository or from the installed app (`formrig-engine mcp`).

## Quick start

```
./formrig_oc_install     # backend venv, Rust engine module, frontend packages
./formrig                # engine on 127.0.0.1:8270 and the window on http://localhost:5270
```

Desktop app: `./formrig install-desktop`, then `./formrig desktop dev`, or `./build_app` for an installable bundle. `./formrig doctor` checks the toolchain and ports; `./formrig help` lists every command.

Needs Node 22, Python 3.12 or newer, and Rust (the pinned 1.99.1 installs through rustup). Linux desktop builds also need the WebKitGTK 4.1 development packages.

| Service | Address | Variable |
| --- | --- | --- |
| Engine | 127.0.0.1:8270 | `FORMRIG_PORT` |
| Window (dev) | localhost:5270, HMR 5271 | `FORMRIG_FRONTEND_PORT` |
| Data folder | `~/Formrig` | `FORMRIG_DATA_DIR` |

Both servers answer this computer only.

Bring-your-own AI recipes (UniRig, SkinTokens, MagicArticulate, Puppeteer) install into `<data>/models/byo/<id>/` with one command, after you have read their licence notes (`recipes` lists them):

```
backend/venv/bin/python backend/adapters/byo/loader.py recipes
backend/venv/bin/python backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts
```

The weights then download from the AI rigging panel, which asks for consent again. Documentation is in `.docs/wiki`, starting with `Home.md`.

## What it does

- **Any character in.** GLB, glTF, FBX, OBJ, VRM, USD and more, or a mesh sent from formsculpt with GoF.
- **Guided or automatic.** Place markers like a one-click auto-rigger, let formrig guess them from the shape, or run an AI rigging model you choose.
- **Pro rig out.** IK and FK with snapping, space switching, twist and stretch, spline spines, foot roll, fingers, face blendshapes, spring bones.
- **Any creature.** Humanoids, quadrupeds, birds, multi-legged creatures, tentacles, props and mechanical rigs, with hock legs, spline chains, eye aim and pistons.
- **See the deform.** Live dual quaternion, delta mush and stretch map preview in the viewport, and weight tools for transfer, copy, gradient and more. Delta mush is computed by Direct Delta Mush; see `.docs/wiki/Patents-and-Deformers.md`.
- **Every target.** Exports for Unity, Unreal, Godot, VRM and VRChat, Blender and Maya, with retargeting of existing motion.
- **Agent ready.** `./formrig mcp` (or `formrig-engine mcp` in the installed app) serves every engine command over MCP on stdio, with a `formrig-rigging` skill that rigs a character end to end.
- **Family member.** Released by formcompiler, installed and updated by formportal, and sends rigged assets to the other form apps.

**Stack:** Tauri 2 shell · vanilla TypeScript and Vite · three.js viewport · Python and FastAPI service · Rust engine (`native/`, exposed to Python as `frg_engine`) · **Scale:** 151 engine commands, 28 themes, 30 interface languages (English plus 29 tables)

## Licence

Apache License 2.0, Copyright 2026 NodeAgentc, Inc. See `LICENSE`, `NOTICE` and `LICENSES.md`.
