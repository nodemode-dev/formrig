# FormRig

FormRig is a character rigging app of the Form family, by NodeMode. It opens a character mesh, checks it, places rig markers, builds a skeleton, binds the skin, adds controls, a face rig, shape keys and secondary motion, adopts rigs made elsewhere, retargets animation, and exports for game engines and DCC tools. Everything runs on your computer: the engine listens on 127.0.0.1 only, nothing is sent anywhere unless you turn Local only off, and there is no telemetry.

This wiki covers the 0.14 line. The pages follow the order of a normal rigging session.

## The workflow

| Step | Tab or panel | Page |
| --- | --- | --- |
| Install and start the app | none | [Install](Install) |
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
| Viseme tracks from audio | Face | [Lip sync](Lip-Sync) |
| Hair, tails and cloth that follow the body | Controls | [Secondary motion](Secondary-Motion) |
| Adopt a rig made elsewhere | Check, Skeleton | [Convert](Convert) |
| Move animation onto your character | clip strip | [Retarget](Retarget) |
| Export for Unity, Unreal, Godot, VRChat and more | Export | [Export profiles](Export-Profiles) |
| Rigging models and bring-your-own recipes | Skeleton, AI rigging | [AI models](AI-Models) |
| Keys, Local only, network rules | Preferences | [Cloud and Local only](Cloud-and-Local-Only) |
| Send rigs to other apps | Export, Home | [GoF](GoF) |
| Drive FormRig from Claude Code, Codex, OpenCode, Grok Build, Cursor or Antigravity | none | [MCP](MCP) |
| Something went wrong | none | [Troubleshooting](Troubleshooting) |

## How it is built

| Layer | Where | Role |
| --- | --- | --- |
| Engine | `native/` (Rust workspace) | The document, every solver and every file format. Exposed to Python as the module `frg_engine`. |
| Service | `backend/` (FastAPI) | Serves the engine on 127.0.0.1:8370, runs add-ons and AI model adapters, keeps keys. |
| Window | `frontend/` (TypeScript, Vite, three.js) | Draws the engine's state and sends commands. It holds no rig logic. |
| Desktop shell | `src-tauri/` (Tauri 2) | Starts the service, shows the splash and the window. |

The engine has one command registry in `native/crates/frg-commands`. The menus, the command palette, the HTTP route and the MCP server all read the same catalogue, so a person and an agent do exactly the same things. Every document change is one undo step.

## What FormRig does not do

- It does not ship or call Autodesk FBX SDK, Blender, Auto-Rig Pro, Rigify, Mixamo or AccuRIG code. It reads and writes their file formats and names, and works from published methods. See `NOTICE`.
- It does not bundle AI rigging weights. Models are downloaded into their own folders after you accept their licences. See [AI models](AI-Models).
- It keeps textures: base colour, normal, emissive, occlusion and metallic-roughness images are stored and exported where the format has a slot. See [Export profiles](Export-Profiles).
- It does not run on a network. See [Cloud and Local only](Cloud-and-Local-Only).

Licences of everything that ships are listed in `LICENSES.md`. The version history is in `CHANGELOG.md`.
