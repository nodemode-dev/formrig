# Changelog

Versions follow `v*.*.*` with dots. Dates are UTC.

## 0.2.0 · 2026-11-02

- Check: a new first tab lists what is wrong with a mesh (scale and units, facing, up axis, off-centre origin, unwelded seams, open or non-manifold edges, zero-area triangles), how it is posed (T, A or other) and its separate parts (body, eyes, teeth, hair, props), each problem with a one-click fix that keeps any existing skin valid.
- Markers: pick a template (Humanoid with finger detail, spine, neck and tail counts, and an optional face; Quadruped and Bird as a first pass) and press Guess markers. On a T-posed humanoid the guesses land within about a centimetre of a hand-made rig; drag any marker to correct it and its mirror follows.
- Skeleton: Build skeleton turns the markers into a named humanoid skeleton (hips to fingers, VRM bone names) that you can move, add to, rename, remove, reparent, mirror and roll, joint by joint. It is bound rigidly for now so it exports as a working rig; real skin weights come in 0.3.0.
- FBX characters with skeletons (such as Mixamo exports) now show their joints in the right places.
- Exported GLB and glTF skins always pass the Khronos validator: weights sum to exactly one.
- Every interface string is translated in all 29 languages.

## 0.1.0 · 2026-11-01

- FormRig opens. A rounded splash with the FormRig mark shows while the engine starts, then the window appears whole, with no white frame.
- Home: Start, Recent, Projects and Outputs pages, a "Start from a character" card with the formats FormRig reads, and eight New rig templates (Humanoid, Humanoid with face, Quadruped, Bird, Multi-leg, Tentacle, Prop, Mechanical). The templates open an empty rig for now; their skeletons arrive in 0.2.0.
- Open characters from GLB, glTF, FBX, OBJ, STL, PLY and VRM, by menu, by dropping them on the window, or from another app or agent through the engine. FBX is converted to Y up and metres on the way in.
- A 3D viewport with shaded, wire and X-ray modes, the skeleton drawn over the model, and joints you can hover and click.
- The Skeleton inspector: mesh and skin counts, a filterable joint tree that stays in step with the viewport, and the selected joint's parent, position and children. Skin, Controls, Face and Export tabs are in place for the coming releases.
- Save and open `.frig` projects; export GLB or glTF with the skin, joints and morphs kept. Undo and redo.
- Preferences with General, Interface (28 themes, accent, language, text size), Workspace, Performance, Rigging Defaults, File Handling, Plugins and AI Models. Rigging Defaults and AI Models are stored now and used from later releases; Local only is on by default.
- The same menus in the window or in the macOS menu bar, a command palette, keyboard shortcuts and a status bar with the engine, GPU, document, joint and triangle readouts.
- One-command install, boot, doctor, desktop and app scripts, CI that runs on `main` and on `compile_v*` branches, and the FormRig agent skill.

## 0.0.1 · 2026-11-01

- The repository exists: Apache-2.0 licence with the NodeAgentc, Inc. 2026 copyright line, a notice that states the clean-room position, ignore rules that keep model weights out of the tree, and a readme that marks the project as planning.
- No app code yet. The development plan is with the owner for approval.
