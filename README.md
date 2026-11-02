<h1 align="center">formrig</h1>

<p align="center"><b>Character rigging for the form family: skeleton, skin, controls, face and retargeting from any mesh, on your own computer.</b></p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v0.5.0-f97316" alt="version v0.5.0" />
  <img src="https://img.shields.io/badge/status-early%20development-555555" alt="status early development" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-555555" alt="license Apache 2.0" />
</p>

## Status

Early development, v0.5.0. FormRig opens a character (GLB, glTF, FBX, OBJ, STL, PLY, VRM), checks the mesh and fixes scale, facing, origin and seams in one click, places rig markers for you (or lets you drag them, mirrored), and builds a skeleton for humanoids, quadrupeds, birds, multi-legged creatures, tentacles, machines and props that you can edit joint by joint. It binds the skin automatically, part by part, scores the result with a quality report, lets you paint and repair weights, adds twist and volume helper joints, corrective shapes and drivers, and builds an IK and FK control rig you can pose and key. It rigs faces: it finds the eyes and face landmarks (geometrically or with the optional MediaPipe add-on), adds jaw, eye, lid, tongue and lip joints, and generates the 52 ARKit shapes, the VRM expression presets and visemes, which you can preview, edit and sculpt. Spring chains make hair, tails and cloth follow the body, and lip sync turns a WAV into a viseme track. It plays animation clips (FBX, BVH, CMU ASF/AMC, a generated range of motion and a bundled library), saves `.frig` projects and exports GLB, glTF or VRM 1.0 with skin, shapes, springs and animations. Rig conversion, retargeting and more export targets arrive next, three phases per release.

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

## What it will be

- **Any character in.** GLB, glTF, FBX, OBJ, VRM, USD and more, or a mesh sent from formsculpt with GoF.
- **Guided or automatic.** Place markers like a one-click auto-rigger, let formrig guess them from the shape, or run an AI rigging model you choose.
- **Pro rig out.** IK and FK with snapping, space switching, twist and stretch, spline spines, foot roll, fingers, face blendshapes, spring bones.
- **Any creature.** Humanoids, quadrupeds, birds, multi-legged creatures, tentacles, props and mechanical rigs.
- **Every target.** Exports for Unity, Unreal, Godot, VRM and VRChat, Blender and Maya, with retargeting of existing motion.
- **Family member.** Released by formcompiler, installed and updated by formportal, and sends rigged assets to the other form apps.

**Stack:** Tauri 2 shell · vanilla TypeScript and Vite · three.js viewport · Python and FastAPI service · Rust engine (`native/`, exposed to Python as `frg_engine`) · **Scale:** 110 engine commands, 28 themes, 30 interface languages (English plus 29 tables)

## Licence

Apache License 2.0, Copyright 2026 NodeAgentc, Inc. See `LICENSE`, `NOTICE` and `LICENSES.md`.
