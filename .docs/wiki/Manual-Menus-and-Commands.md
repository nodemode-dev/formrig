# Manual: Menus and commands

Every menu item, rail button and inspector tab in FormRig, with its shortcut. Ctrl means Cmd on a Mac. Every item is also a command: Edit > Command Palette... (Ctrl+K) finds any of them by name, and Edit > Keyboard Shortcuts... (Ctrl+/) changes their keys.

## File

| Item | Shortcut | What it does |
| --- | --- | --- |
| New Rig | Ctrl+N | Starts an empty document |
| Import Character... | Ctrl+I | Opens a GLB, glTF, FBX, OBJ, STL, PLY or VRM model (a BVH file goes to Retarget as a motion) |
| Open Project... | Ctrl+O | Opens a `.frig` project |
| Open Recent | | The last projects (up to ten), and Clear Recent |
| Save | Ctrl+S | Saves the `.frig` project |
| Save As... | Ctrl+Shift+S | Saves under a new name |
| Export GLB..., Export glTF..., Export VRM..., Export BVH... | | Writes the rig in that format; the Export tab has the target profiles |
| Send to... | | formcraft, formfabric, formsurface, Blender, Unity, Unreal or Any app, through the GoF folder; see [GoF](GoF) |
| Exit | | Closes FormRig |

## Edit

| Item | Shortcut |
| --- | --- |
| Undo | Ctrl+Z |
| Redo | Ctrl+Shift+Z or Ctrl+Y |
| Cut, Copy, Paste, Select All | Ctrl+X, Ctrl+C, Ctrl+V, Ctrl+A (in text fields) |
| Command Palette... | Ctrl+K |
| Keyboard Shortcuts... | Ctrl+/ |
| Preferences... | Ctrl+, |
| Preferences (submenu) | Opens one section directly: General, Interface, Workspace, Performance, Rigging Defaults, File Handling, Plugins, AI Models, Providers |

Undo keeps the last 50 steps (or about 1 GiB). Opening a project or starting a new rig clears it; an import can be undone.

## View

| Item | Shortcut | What it does |
| --- | --- | --- |
| Frame | F | Fits the model in the viewport |
| Shaded, Wire, X-ray | 1, 2, 3 | The view style |
| Skeleton | Shift+S | Shows or hides the skeleton |
| Terminal | Ctrl+` | Opens or closes the agent dock |
| New Terminal | | A new terminal tab in the dock |
| Claude Code | Ctrl+Shift+` | The Claude Code tab in the dock |
| Zoom In, Zoom Out, Actual Size | Ctrl+=, Ctrl+-, Ctrl+0 | The interface size |
| Use the Desktop's Titlebar (next start) | | Linux only |
| Home | | Shows Home |
| Command Palette... | Ctrl+K | |

The palette also holds Install Claude Code, Install Codex, Install Cursor, Install Antigravity, Install Grok Build, Install OpenCode and Install Ollama, Toggle Inspector, and Light or Dark.

## Rig

Markers, Skeleton, Paint weights, Controls and Face switch the viewport into that mode and back. They are greyed out until a model with a mesh is open, and Paint weights until the model is bound. Rig > Controls is greyed out with the note "Arrives in a later version"; pose controls from the rail's Pose controls button and the Controls tab instead.

## Window

Home, Jobs (a panel listing the work running in the background, with a count) and Assistant.

## Help

About FormRig and Keyboard Shortcuts....

## The rail

The column of buttons on the left of the viewport (a row at the top on a phone): Select, Orbit, Frame (F), Shaded (1), Wireframe (2), X-ray (3), Skeleton (Shift+S), Markers, Paint weights and Pose controls.

## The inspector

The tabs on the right: Check, Skeleton, Skin, Controls, Face and Export. Each has its own chapter: [Check](Check), [Skeleton](Skeleton), [Skin and weights](Skin-and-Weights), [Controls](Controls), [Face](Face), [Export profiles](Export-Profiles).

## Mode keys

| Keys | Where | Does |
| --- | --- | --- |
| Space; Left, Right | Viewport focused | Play or pause the clip; step one frame while paused |
| Tab, Shift+Tab, M | Markers mode | Next marker, previous marker, mirror toggle |
| W, E, R, K | Pose mode | Move gizmo, rotate gizmo, reset the selected control, key the pose |
| [ and ], Shift, Ctrl | Painting and sculpting | Brush size, invert, smooth |

Mouse in the viewport: left drag orbits (or paints in paint mode), the middle button or Alt+left orbits in paint mode, the right button pans, the wheel zooms.

## Changing shortcuts

Edit > Keyboard Shortcuts... lists every command. Search, click a row and press the new keys (Escape cancels). If the keys belong to another command, FormRig says which; press them again to move them. Each row can be cleared or reset; Reset All restores every default. Your keys are kept in this window's storage.

## Related

[User manual](User-Manual) · [Interface and files](Interface-and-Files) · [Manual: Preferences](Manual-Preferences)
