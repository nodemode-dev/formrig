# Interface and files

## Layout

The title bar and menus sit on top, the status bar at the bottom. In between:

- the rail on the left: select, orbit, markers and paint weights, plus the view modes;
- the viewport in the middle, with the workflow strip above it (Check, Markers, Skeleton, Bind, Controls) and the clip strip under it;
- the inspector on the right, with the tabs Check, Skeleton, Skin, Controls, Face and Export.

The status bar shows the engine, the GPU, the document name, the rig stage, and the joint and triangle counts. Home covers the viewport until a document is open. The layout is built once and patched in place, so panels do not move when content changes.

## Home

Start, Recent, Projects and Outputs pages. Start has a Start from a character card and eight New rig templates (Humanoid, Humanoid with face, Quadruped, Bird, Multi-leg, Tentacle, Prop, Mechanical). A Received section lists models other Form apps have sent you, see [GoF](GoF).

## Keyboard shortcuts

| Keys | Does |
| --- | --- |
| Ctrl or Cmd + I | import a character |
| Ctrl or Cmd + O, S, Shift+S | open a project, save, save as |
| Ctrl or Cmd + Z, Shift+Z (or Y) | undo, redo |
| Ctrl or Cmd + K | command palette |
| Ctrl or Cmd + , | Preferences |
| Ctrl or Cmd + / | keyboard shortcuts |
| 1, 2, 3 | shaded, wire, X-ray |
| F | frame the model |
| Shift + S | show or hide the skeleton |
| Space | play or pause the clip when the viewport has focus |
| Left, Right | step one frame while paused |
| Tab, Shift+Tab, M | next marker, previous marker, mirror toggle (markers mode only) |
| W, E, R, K | move gizmo, rotate gizmo, reset the selected control, key the pose (pose mode only) |
| `[`, `]`, Shift, Ctrl | brush size, invert, smooth (painting and sculpting) |

Mouse: in paint mode the left button paints, the middle button or Alt+left orbits, the right button pans.

## Preferences

Sections: General, Interface, Workspace, Performance, Rigging Defaults, File Handling, Plugins, AI Models and Providers; every setting is described on [Manual: Preferences](Manual-Preferences). Interface holds the themes of `frontend/src/ui/themes.ts` (30 at 0.17.1), an accent colour, the language and the text size. The language list has 30 entries: English plus 29 translation tables. Local only and the cloud keys are in AI Models, see [Cloud and Local only](Cloud-and-Local-Only). Settings are stored in the browser or the app under the key `formrig.prefs`, and the theme under `nodemode_ui_settings`.

## Files

| Format | Read | Write |
| --- | --- | --- |
| GLB, glTF | yes, with spring bones and the custom properties of nodes (first skin only; other skins lose weights with a warning) | yes |
| FBX | yes (converted to Y up and metres; animation-only files are read as clips) | yes, FBX 7.4 binary |
| OBJ, STL, PLY | yes (PLY big endian is refused) | no |
| VRM | read as GLB | VRM 1.0 and 0.x |
| BVH | clips | yes |
| ASF with AMC (CMU) | clips | no |
| USD | no | through the OpenUSD add-on |
| `.frig` | yes | yes |

Import by menu, by dropping a file on the window, or by an agent. A `.frig` project is a zip with a manifest.json and a scene.glb inside. It keeps the rig state, skin, clips, controls, drivers, correctives, helpers, face data, shapes and expressions. Candidates from AI models and spring simulation state are kept for the session only. The format and its manifest fields do not change between versions; a new field is only ever added, and older versions ignore it. The manifest's `version` is the project format, `app_version` the FormRig release that saved it, and since 0.18.1 `engine` names the form3d engine pack that release was built from.

Undo and redo keep the last 50 steps (or about 1 GiB). Opening a project or starting a new rig clears the history. Importing a file is a step like any other: undo brings back the character that was open before, and Save goes to its project again. When a file holds something FormRig does not keep, a notice after the import names it.
