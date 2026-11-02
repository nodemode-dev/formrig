# Changelog

Versions follow `v*.*.*` with dots. Dates are UTC.

## 0.4.0 · 2026-11-02

- Controls: Build controls adds an animator's control rig to a bound character without touching its skeleton: IK and FK arms and legs with snapping between them (the hand stays put to well under a millimetre), soft IK and stretch, foot roll, bank and toe controls, finger curl, spread and fist, a spline spine, spaces and pinning. Pose mode shows the control shapes in the viewport with move and rotate handles, a click-to-select body picker, and Key pose writes the pose into a clip. A pose solves in about a millisecond.
- Helper joints: Add helpers inserts twist joints along the upper arms, forearms, thighs and shins and volume joints at the hips and knees, and moves part of the skin onto them. On the owner's Lola character the range of motion score rises from 70 to 89, and forearms twisted 180 degrees keep their thickness instead of collapsing.
- Correctives and drivers: the new Deform section on the Skin tab generates a corrective shape for a bent joint (dual quaternion, delta mush or volume method) that fades in with the bend, and adds parameters and drivers between joints, parameters and shapes. Bake writes the drivers into a clip. Correctives, drivers and helpers survive saving, GLB export and re-import.
- Creatures: Quadruped (digitigrade or plantigrade, ears, jaw), Bird, Multi-leg (up to eight pairs), Tentacle, Mechanical (parts, pistons, wheels) and Prop (sockets) templates now guess their markers and build skeletons. Any marker can be skipped to leave its limb out, Snap to centre puts a marker on the centre line, and FormRig recognises arms, legs, front and hind legs, tails and necks on skeletons it did not build.
- Every new interface string is translated in all 29 languages.

## 0.3.0 · 2026-11-02

- Bind: the Skin tab lists every separate part of the model with a suggested treatment (body, rigid for eyes, teeth and props, cloth, hair) you can change, then Bind computes the skin weights part by part. The default method follows the shape through the body's volume, so arms do not grab the torso and fingers do not grab each other; closest, hierarchy and heat methods are there too. A typical character binds in about a second.
- Quality report: after a bind, a score out of 100 and six checks (binding, bleed between unrelated parts, range of motion, symmetry, influence caps for Unity and Unreal, parts) with the worst places listed. On the owner's Mixamo characters FormRig's own binds score close to the artist weights they ship with.
- Paint weights: a heat map of any joint's weights, every influence at once, the value under the cursor, a brush with replace, add, subtract, scale, smooth and sharpen, mirror painting, locks, and flood, smooth, mirror, prune, limit, normalise and reset tools. Every stroke is one undo step.
- Clips: import FBX or BVH animation and it is fitted to your skeleton (Mixamo names map to FormRig's), generate a Range of motion clip, or pick from six bundled 100STYLE clips (CC BY 4.0, Ian Mason). Play, pause, scrub, loop and change speed in the new strip under the viewport, and watch the skin and joints move. Clips are saved in projects and exported in GLB and glTF.
- Every new interface string is translated in all 29 languages.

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
