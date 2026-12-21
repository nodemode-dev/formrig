# FormRig

FormRig is a character rigging app of the Form family, by NodeMode. It opens a character mesh, checks it, places rig markers, builds a skeleton, binds the skin, adds controls, a face rig, shape keys and secondary motion, adopts rigs made elsewhere, retargets animation, and exports for game engines and DCC tools. Everything runs on your computer: the engine listens on 127.0.0.1 only, nothing is sent anywhere unless you turn Local only off, and there is no telemetry.

**Current version:** v0.21.0 · **Stack:** Rust 1.99.1 engine exposed to Python as `frg_engine`, Python 3.12 FastAPI service, vanilla TypeScript and Vite window with a three.js viewport, Tauri 2 desktop shell, Kotlin and Chaquopy Android shell · **Platforms:** macOS, Windows, Linux, Android (14 and later, arm64), plus the window in a browser when run from source

Using FormRig? Read the [User manual](User-Manual). Building it? Start with [Getting Started](Getting-Started), then [Architecture](Architecture). The workflow pages below follow the order of a normal rigging session.

## Status at a glance

| Area | State |
| --- | --- |
| Check, markers, skeleton, skin and weights, controls, export | Stable, released for macOS, Windows and Linux through formcompiler |
| Face, shapes, lip sync, secondary motion, convert, retarget | Working; see each page's limits |
| AI rigging models and bring-your-own recipes | Working where a recipe installs; models are never bundled · see [AI models](AI-Models) |
| Unity and Unreal GoF receivers in `integrations/` | **Not run** inside the real editors · see [GoF](GoF) |
| USD export | Needs the optional OpenUSD add-on |
| MCP server and the agent dock | Working · see [Agents and MCP](Agents-and-MCP) and [MCP](MCP) |
| Android app | New in 0.17.0, **in testing**: the APK is built by formcompiler as an experimental extra; 0.17.1 fixes its build · see [Android](Android) |
| Tests | Interface (vitest), engine (pytest) and native (cargo test) suites, run in CI · see [Development workflow](Development-Workflow) |

## The workflow

| Step | Tab or panel | Page |
| --- | --- | --- |
| Install and start the app | none | [Getting started](Getting-Started), [Install](Install) |
| Window, shortcuts, themes, projects | none | [Interface and files](Interface-and-Files) |
| Find and fix mesh problems | Check | [Check](Check) |
| Place or guess the markers | Skeleton, markers mode | [Markers](Markers) |
| Build and edit the skeleton | Skeleton | [Skeleton](Skeleton) |
| Bind, report, paint weights | Skin | [Skin and weights](Skin-and-Weights) |
| Animator controls and posing | Controls | [Controls](Controls) |
| Three bone legs, spline tails, eyes, pistons | Controls | [Advanced limbs](Advanced-Limbs) |
| Hammer, move, copy, transfer and more weight tools | Skin, paint | [Weight tools](Weight-Tools) |
| Twist joints, correctives, drivers | Skin, Deform section | [Deform](Deform) |
| See dual quaternion and delta mush live | Skin, Deform section | [Live deform preview](Live-Deform-Preview) |
| Quadrupeds, birds, tentacles, machines, props | Skeleton | [Creatures](Creatures) |
| Face parts, landmarks, face joints | Face | [Face](Face) |
| ARKit shapes, expressions, sculpting | Face | [Shapes](Shapes) |
| Expression poses on the 72 face controls, blinking and looking eyes | Face | [Face controls and eyes](Face-Controls-and-Eyes) |
| Viseme tracks from audio | Face | [Lip sync](Lip-Sync) |
| Hair, tails and cloth that follow the body | Controls | [Secondary motion](Secondary-Motion) |
| Adopt a rig made elsewhere | Check, Skeleton | [Convert](Convert) |
| Move animation onto your character | clip strip | [Retarget](Retarget) |
| Walks, runs, idles, sits and talks from a clip library | clip strip | [Motion library](Motion-Library) |
| Export for Unity, Unreal, Godot, VRChat and more | Export | [Export profiles](Export-Profiles) |
| One game-ready GLB: reduced skeleton, 4 influences, sparse morphs, clips | Export | [Game export](Game-Export) |
| Rigging models and bring-your-own recipes | Skeleton, AI rigging | [AI models](AI-Models) |
| Keys, Local only, network rules | Preferences | [Cloud and Local only](Cloud-and-Local-Only) |
| Send rigs to other apps | Export, Home | [GoF](GoF) |
| Drive FormRig from Claude Code, Codex, OpenCode, Grok Build, Cursor or Antigravity | none | [Agents and MCP](Agents-and-MCP), [MCP](MCP) |
| Rig on a tablet or phone | none | [Android](Android) |
| Something went wrong | none | [Troubleshooting](Troubleshooting) |

Deformer background: [Patents and deformers](Patents-and-Deformers). For contributors: [Architecture](Architecture), [Development workflow](Development-Workflow), [Releasing](Releasing) and `.docs/BRANCHING.md`.

## How it is built

| Layer | Where | Role |
| --- | --- | --- |
| Engine | `native/` (Rust workspace) | The document, every solver and every file format. Exposed to Python as the module `frg_engine`. |
| Service | `backend/` (FastAPI) | Serves the engine on 127.0.0.1:8370, runs add-ons and AI model adapters, keeps keys. |
| Window | `frontend/` (TypeScript, Vite, three.js) | Draws the engine's state and sends commands. It holds no rig logic. |
| Desktop shell | `src-tauri/` (Tauri 2) | Starts the service, shows the splash and the window. |
| Android shell | `android/` (Kotlin, Chaquopy) | Runs the same service and engine inside the app, shown in a WebView. |

The engine has one command registry in `native/crates/frg-commands`. The menus, the command palette, the HTTP route and the MCP server all read the same catalogue, so a person and an agent do exactly the same things. Every document change is one undo step.

## What FormRig does not do

- It does not ship or call Autodesk FBX SDK, Blender, Auto-Rig Pro, Rigify, Mixamo or AccuRIG code. It reads and writes their file formats and names, and works from published methods. See `NOTICE`.
- It does not bundle AI rigging weights. Models are downloaded into their own folders after you accept their licences. See [AI models](AI-Models).
- It keeps textures: base colour, normal, emissive, occlusion and metallic-roughness images are stored and exported where the format has a slot. See [Export profiles](Export-Profiles).
- It does not serve a network: the service listens on 127.0.0.1 only, and outbound calls happen only for services you switch on. See [Cloud and Local only](Cloud-and-Local-Only).

Licences of everything that ships are listed in `LICENSES.md`. The version history is in `CHANGELOG.md`.

## Editing this wiki

The source of truth is the `.docs/wiki/` folder in this repository. Change pages there on a `docs/*` branch and merge them through a pull request. The `wiki` workflow (`.github/workflows/wiki.yml`) publishes `.docs/wiki/` to the GitHub wiki on every push to `main` that touches it, and can be run by hand. Direct edits in the GitHub wiki UI are overwritten by the next publish. The GitHub wiki must have one page created by hand once, in the GitHub UI, before the first publish can clone it.

Formatting rule for every page: no emoji anywhere, no em dash (use an interpunct `·`, a comma, a colon or parentheses), versions written with dots, real paths.
