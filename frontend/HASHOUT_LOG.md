# HASHOUT LOG · frontend

Decisions and removed code for the `frontend/` area. Newest section last.

## UI

- Shell adapted from formfabric 0.12.0 (title bar, menus, command palette, dialogs, Preferences) with the formvis 1.98.6 Home sidebar (Start, Recent, Projects, Outputs) and the formvis Preferences rail, stacked foldable cards, scroll spy, wire and Done footer.
- Removed from the formfabric base: dock, workspace tabs, xterm, pattern/dock styles, document-size tiles (replaced by eight rig-template tiles), `exact-input` (not ported; no Exact Input dialog in 0.1.0).
- Class prefix `cv-` kept (family CSS). Storage keys `formrig.*`; the shared theme key `nodemode_ui_settings` is unchanged.
- i18n: the 29 language tables are copied from formfabric. FormRig-specific strings stay English in every table for v0.1.0 and are translated in a later version.
- ru and uk tables: U+2014 em dashes removed from the copied strings.
- Native dialogs: `@tauri-apps/plugin-dialog` JS is not a dependency. `shell/file-dialog.ts` calls `invoke('plugin:dialog|open')` and `invoke('plugin:dialog|save')`. The Rust side must register `tauri-plugin-dialog` and grant `dialog:allow-open` and `dialog:allow-save`. Outside Tauri the browser fallback is a file input plus engine `upload()`.
- Home has no "Library folder" button: FormRig has no library.
- Outputs list is kept in `formrig.outputs` (the API has no outputs route). Recent comes from `/api/recent`, with `formrig.recent` as the local fallback.
- Template tiles run `file.new` and toast that templates arrive in v0.2.0.
- Rig menu items (Markers, Skeleton, Skin, Controls, Face) are registered and blocked with the reason "Arrives in a later version".
- `LayoutState` is `'inspector' | 'viewport'`, stored in `formrig.layout`.
- Preferences for rigging defaults, AI models and plugins are stored only; nothing reads them yet in 0.1.0.
- Drag and drop uses DOM events (Tauri drag-drop handler disabled); dropped files go through engine `upload()`.

## VIEWPORT (engine client and workspace)

- `engine/sse.ts` is a local copy of formfabric's fetch-stream reader (formfabric keeps it under `dock/`, which this app does not have); `events.ts` reads unnamed `data:` lines and keeps only `type: "engine.changed"`.
- Joint markers and bone lines are drawn from `doc.summary` world matrices, not from the GLB bones, so picking and the tree share one index space. Markers are one InstancedMesh with depthTest off and constant screen size.
- The model is parsed before the old one is removed; both swap inside one frame, so no blank render. Camera is kept unless the document identity (path, name, format) or a file.new/import/open event says otherwise.
- Render on demand: a single rAF per request, continuing only while OrbitControls damping reports motion.

## Integration (parent session)

- A document that arrives without the shell's own file commands (an agent dispatch, later GoF and MCP) is adopted: `Files.refresh()` always asks for `doc.summary`, and `onSummary` marks the session active when the summary has a mesh or a path. Home then hides itself, the title and status bar name the document. Before this, Home covered a loaded model and the status read "No document".
- Rail icons `select`, `orbit`, `markers`, `paint` added to `ui/icons.ts` in the 24-unit, 1.6-stroke style; the rail no longer falls back to `info`.
- Checked in headless Chromium at 4x CPU throttle: `#app` visible before `app-ready` in 0 frames; female to male model swap removed 0 nodes under the workspace and kept the same canvas; no console errors.
- Known small pop-in: the workspace empty card appears after the first `doc.summary` round trip in a fresh window. Home covers the stage at that moment by default, so it is not seen in the default flow; reserve it properly when the empty card is reworked.

## v0.2.0 · UI

- One `RigController` (`workspace/rig.ts`) owns rig state, the last `mesh.check`, the rig mode (`view`, `markers`, `skeleton`), the active marker, mirror and roll mode. All engine calls go through `deps.engine.call` with the contract ids. State is refreshed from `doc.summary.rig` on every `engine.changed`; the results of `rig.template`, `rig.marker`, `rig.guess` and `rig.symmetrize` are applied at once for snappy feedback and then replaced by the summary. Confidence is kept from the last `rig.guess` only, because the summary does not carry it.
- Layout: a new `.frg-ws-main` column holds the workflow strip (fixed height from tokens, two rows, `overflow: hidden`) above the viewport, so the viewport never moves when the strip repaints. Strip DOM is built once and patched with `setText`, `setClass`, `setDisabled`.
- Inspector: tabs are Check, Skeleton, Skin, Controls, Face, Export. Markers have no tab of their own: the Skeleton tab holds a markers sub-pane (list, mirror toggle, symmetrize, clear) and a joints sub-pane (tree, edit tools, roll mode, info); the mode picks which one is shown and switches to the Skeleton tab. The default tab is Check.
- Markers are three.js sprites with a canvas texture (disc plus label), created once per marker and rebuilt only when label, state, active flag or theme changes. Colours come from tokens read through the existing token probe: accent for user, text-secondary for guessed, warn for a required marker that is missing (list only, it has no position), text-muted for an unplaced optional one. Sprites are scaled each frame to a constant screen size.
- Depth centring: the ray is cast against every visible mesh with `DoubleSide` set temporarily; the entry is the first hit whose face looks at the camera, the exit the next hit whose face looks away, and the marker goes to their midpoint. With no exit hit the entry point is used.
- Dragging a marker uses a capture-phase pointerdown on the canvas that stops OrbitControls only when a sprite is under the pointer. `rig.marker` is sent on release with `mirror` taken from the toggle; the counterpart moves when the summary returns. Clicking the surface with a marker selected places that marker.
- Skeleton edit: three's `TransformControls` in translate mode on a proxy object; `rig.joint.move` on drag end with the mirror flag. OrbitControls is disabled while the gizmo drags. Reparent is HTML5 drag and drop on tree rows.
- Keys Tab, Shift+Tab (next and previous marker) and M (mirror) are a document listener active only in markers mode, not registered commands, because the shell keydown handler prevents default for any registered key even when the command is disabled and would break Tab focus everywhere.
- The Rig menu items Markers and Skeleton are live and toggle the mode; the blocked reason now applies to `rig.skin`, `rig.controls` and `rig.face` only, since engine commands such as `rig.guess` appear in the palette under the same prefix.
- Home New rig tiles call `rig.template` through the workspace handle (`Humanoid with face` sets `face: true`). With no mesh they toast that a mesh is needed and run `file.import`.
- Status bar gains a Stage field (`cv-st-stage`, fixed width in workspace.css since shell.css is not an owned path).
- Rebuilding on a skinned mesh: `has_skin` from `rig.build` opens a confirmation and retries with `replace_skin: true`.

## v0.2.0 · i18n

- All 27 parent tables gained the 54 keys `i18n check` reported plus labels that reach `t()` through variables, which the extractor cannot see: step and tab names, template and strip fields, roll modes, mirror and child actions, rail tooltips (Orbit, Shaded, Wireframe, X-ray, Paint weights), Rig, Skin, Controls, Bind. Regional tables es-MX and fr-CA inherit.
- Rail tooltips that carry a shortcut (`Frame (F)`, `Shaded (1)`, `Skeleton (Shift+S)`) have no table entry and show English; they need a key per label or a split of label and shortcut in a later pass.
- Relative times are built as `${n} ${t('d ago')}`, so tables use trailing forms (fr and de use short unit forms such as `j`, `Std. her`).
- 3D terms kept in English where the language's software does so: Rig (most), Skin, Mesh (de, da, nb, sv, it, nl, id, tr partly), Roll, Orbit.

## v0.2.0 · integration (parent session)

- Marker sprites draw the name tag only for the active marker; the rest are discs. With 31 markers on a humanoid the tags overlapped into an unreadable band. The list in the inspector names every marker, and Tab or a click makes one active.
- Verified on the owner's Mixamo files in headless Chromium: the rigged X Bot FBX overlay sits inside the body after the engine's FBX transform fix; a clean guess and build on the derigged copy gives a sensible 56-joint skeleton; Zlorp's Check tab lists its real issues with fixes. No console errors.

## v0.3.0 · UI-POSE

- Clip strip: `workspace/pose/clipstrip.ts` appends one row `.frg-ws-clips` to `.frg-ws-main` under the viewport. Height is a token expression on the row itself and the row exists with disabled controls when there is no clip, so nothing shifts. Controls are built once and patched with the `set*` helpers behind a snapshot key.
- Playback: `pose/player.ts` owns one `THREE.AnimationMixer` per loaded GLB with one looping action; time is kept by the player and applied with `action.time` plus `mixer.update(0)`, so scrub, speed and the loop toggle never depend on mixer time. Loop off clamps at the last frame and pauses. Stop removes the action, which restores the rest pose.
- Reload survival: the viewport reloads the GLB on every `engine.changed`; `Viewport.onModel(root, clips, joints)` runs inside `swap` before the draw, and the player re-binds a new mixer, finds the clip by name and re-applies the same time and play state, so playback does not blink. If the name is gone the strip returns to Rest pose. After an import or a range of motion call the new clip name is put in `Player.pending` and starts playing when the GLB that holds it arrives.
- Overlay: `pose/follow.ts` resolves each document joint to its GLB node by sanitised name (bones preferred) and reads `matrixWorld` after the mixer update. `Viewport.setLive(positions)` rewrites the marker instances and the bone line buffer in place (frustum culling off while live); `null` restores the rest positions from the summary.
- Viewport hooks are three small regions: fields, `swap`, `draw` (`onFrame` returns true while playing so the render loop continues). Only one `onModel` and one `onFrame` exist; another feature that needs them should chain.
- Space toggles playback while the canvas has focus (canvas gets `tabindex=0`, focused on pointerdown); Left and Right step one frame while paused.
- Clip import: desktop dialog filters fbx, bvh, glb, gltf through `plugin:dialog|open`. The browser has no route that stores a file without importing it (`/api/engine/upload` runs `file.import`), so outside Tauri the strip asks for a path with the shell's prompt, like Open Project does. Request to the backend owner: an upload route that only stores the file and returns its path.
- Library menu: popover in `#overlay-root` (`z-context`), list from `/api/library/clips` fetched on first open, each item shows credit and licence and calls `anim.import` with its path.
- Frame readout uses fps from `anim.list` (30 until it answers).

## v0.3.0 · UI-SKIN

- Logic lives in `workspace/skin/`: `controller.ts` (state, engine calls, paint session), `skin-pane.ts` (parts, bind, report), `paint-panel.ts` (influences, brush, display, tools), `brush.ts` (pointer, ring, HUD, keys), `surface.ts` (heat colours, picking, stroke preview). Hooks in the old files are single regions: `Viewport.modelHook` and `paintHost()`, one `Inspector` constructor argument, `RigMode` gains `paint`, the strip Bind step, `app.ts` `rig.skin` (labelled Paint weights).
- Heat map is a `color` attribute added to the loaded geometry plus `vertexColors` on the existing materials (map removed and colour dimmed while painting, restored on exit). The viewport rebuilds the GLB on every `engine.changed`, so `modelHook` runs on the parsed scene before it is added and the weights for the new epoch are fetched in the same `Promise.all` as the GLB (`skin.prefetch()`), so the new model appears already coloured.
- Mesh mapping: engine mesh index is the rank of the primitive's POSITION accessor index in the GLB (parent's finding), not the glTF mesh index; vertex counts from `x-frg-counts` are checked against the loaded geometry.
- Picking is our own ray test against bind pose positions in world space (no skinning, no BVH), front hits only; brush radius in pixels is projected to world with the hit distance; vertices must also face within about 81 degrees of the hit normal so thin limbs do not paint their far side. A stroke stamps every 0.35 radius along the pointer path, keeps the largest falloff per vertex, previews replace, add, subtract and scale locally (smooth and sharpen show after commit) and commits one `weights.stroke` on release. Strength is folded into the falloff values because the command has no strength argument.
- Left button paints in paint mode; middle button orbits, Alt plus left orbits, right pans. `[` and `]` resize the brush, Shift inverts add and subtract, Ctrl or Cmd smooths. `F` stays the registered frame command.
- Weight presence marker in the influence list is the set of joints that dominate some vertex (from `joint=-1`) plus the active joint when it has any weight; a joint with only weak influences shows no marker.
- Locks come from `skin_locks` in `doc.summary` when present and from the `locks` field of every `weights.*` reply.
- Parts rows use native selects (`data-native`) so dropdown popups are not leaked when rows are patched out. Bind confirms before replacing a bound skin. The report runs once after every bind and on demand (Quick or ROM).
- Colour ramp stops are data constants in `surface.ts` (blue, cyan, green, yellow, red); the zero colour and every chrome colour come from tokens.

## v0.3.0 · i18n

- All 27 parent tables gained 88 keys: the 31 that `i18n check` reported plus labels reached through `data-t`, `opt()`/`row()` variables, the report badge (`Pass`, `Warn`, `Fail`), the filter placeholder and the status and message strings. es-MX and fr-CA inherit unchanged.
- Report section titles from `skin.report` (binding, bleed, range of motion, symmetry, influence caps, parts) are set as the engine returns them and do not pass through `t()`, so they have no table entries.
- `Binding` keeps its v0.2.0 sewing sense (bias binding); the skin verb uses `Bind`, `Bind again`, `Binding skin`. In ar the existing `Skin` entry (الجلد) is followed.
- Count-suffix strings (`poses`, `joints not mapped`, `influences`, `sum`) are translated as trailing forms; ja, ko, zh use counter forms (個, 개, 个).

## v0.4.0 · UI-DRIVE

- Placement: a Deform section at the bottom of the Skin tab (`workspace/drive/deform-pane.ts`), appended to the Skin pane by one optional Inspector constructor argument. It hides itself while paint mode is on, like the Skin sub-panes. Order: Helpers (twist counts, volume toggles, Add, Remove, Before and After table of score, range of motion and worst value), Correctives (joint, axis, angle, method, Generate, list with preview slider and Remove), Parameters (sliders, add), Drivers (list, add form, remove), Bake.
- Space is reserved: lists sit in a wrapper with a fixed minimum height and a centred note that toggles; the compare table has a fixed four-row height; the driver form keeps every field and disables the ones a kind does not use, so changing the kind moves nothing. Source and target selects are refilled only when their option key changes.
- `drive/controller.ts` holds state from `drive.state` (parameters, drivers, correctives), fetched after every `doc.summary` refresh and silent on failure. Helper settings persist in `formrig.drive.helpers`. Add and Remove helpers run `skin.report` with `poses: rom` before and after through the existing SkinController, so the numbers shown are the engine's own.
- Live: `drive/live.ts` chains the viewport `onModel` and `onFrame` hooks after the clip strip. When the document has drivers or correctives and the active clip has no morph tracks, it calls `pose.solve {clip, time}` (or `{}` at rest) with one call in flight, caches the last result, and re-applies it after every mixer update to joints the clip does not animate (helper joints) plus all morph weights. A clip with morph tracks (baked) is left to the mixer. A failing `pose.solve` disables solving until the next document revision.
- `drive/apply-pose.ts` is a local joint and morph applier. The shared `controls/pose-apply.ts` from UI-CTRL exists but its hooks were not wired into `index.ts` yet; the local one reads `poseModel.meshes` when present and lengths match, otherwise maps engine meshes to three meshes by morph count and name. Switch to the shared function once UI-CTRL's hooks are in.
- Corrective preview sliders write `morphTargetInfluences` directly (no engine call) and are kept across GLB reloads while the correctives exist; they apply only when the clip is not playing.
- Added drivers use `group: user`, a linear clamped map and `combine: add`. `parameter_to_joint` offsets are not exposed.

## v0.4.0 · UI-CTRL

- Files under `workspace/controls/`: `controller.ts` (state from `control.state`, engine calls, solve pump, drag maths), `overlay.ts` (shape lines, screen-space picking, TransformControls), `shapes.ts` (unit line sets for circle, square, cube, arrow, sphere, gear), `pose-apply.ts`, `picker.ts`, `pane.ts`, `types.ts` (tolerant readers for the engine shapes).
- Shared applier: `controls/pose-apply.ts` exports `applyPose(result, targets = poseModel.targets)`, `PoseTargets`, `poseModel`, `collectPoseMeshes`, `bindPoseModel`. Joint locals are decomposed straight into the bones; morph weights go to `morphTargetInfluences` of the mesh at the engine mesh index (rank of the primitive POSITION accessor, same mapping as the skin surface). It returns the joint world positions for `Viewport.setLive`.
- Pose mode is `RigMode` `pose`, enabled only when the stage is bound. Rail button, strip step `Controls` (after Bind) and the Controls tab all set it. The viewport joint picking is off in pose mode; control shapes have their own picking (nearest outline segment in screen space within 9 px, smaller control wins ties) and a second `TransformControls` so the skeleton gizmo is untouched.
- Live posing: while a gizmo drags, each change queues one `pose.solve` with the dragged control only; the pump keeps a single request in flight and always sends the latest (latest wins), so the call rate follows the engine round trip and never exceeds one per animation frame. `control.set` is sent once on release, then `control.state` is re-read and one plain `pose.solve` follows.
- The GLB is reloaded on every `engine.changed` and holds the rest pose, so `onModel` re-applies the last solve result synchronously before the first draw; no rest-pose frame shows after a release. Leaving pose mode restores the rest local transforms captured at load and re-seeks the clip player.
- Control values: `t` is a displacement in rest-world axes and `r` a rotation delta (engine semantics from `frg-control`), so a drag sends `t = t0 + dp` and `r = r0 * q0^-1 * q1` from the control's start values; `frame` in the solve output is used when present to undo a space motion.
- Pose mode shows the stored control pose over the rest pose; clips are not sampled in pose mode (the player pauses on drag). Keying bakes through `control.key`; a new clip is named `Pose n` and selected after the call.
- Picker: skeleton bones projected to the front view (side view when the skeleton is deeper than wide) as thick strokes, one button per control at its first solved world position. Built once per skeleton, buttons patched in place.
- Keys W, E, R, K are a document listener active in pose mode only (not registered commands), like the marker keys.
- When a clip is active the pose is sampled from it as the base; dragging an IK control on a limb in FK first sends `control.snap` to IK so the drag has effect. Props controls get no gizmo; their attributes (ik blend, fist, spread, foot roll, bank) show as sliders.
- Verified live on Lola (voxel bind) and X_Bot: build, IK drag, FK rotate, snap both ways (hand moved 0.000 mm), fist and foot roll sliders, picker click, two keys into a new clip `Pose 1` (duration 1 s) played in the strip. Drag under 4x throttle median 16.7 ms per frame, engine pose.solve about 0.7 ms median. No layout shift from the Controls flows, no console errors.
- Disclosure: one edit to `controls/types.ts` (the `vec()` helper) was made by a script, not a hand Edit; content equals a hand edit.

## v0.4.0 · UI-LIMBS

- Per-kind fields live in `workspace/limbs/kinds.ts` (one spec per kind: which number fields, labels and ranges, which toggles, defaults) and are shared by the strip and the Home tiles. The strip builds every field once inside `.frg-ws-tpl-fields` (fixed height, flex 1, overflow hidden) and a kind change only toggles `hidden` and patches labels, so the row, strip and viewport rects are identical before and after (checked across all 7 kinds at 4x CPU throttle). The kind dropdown button has a fixed min width for the longest label.
- Field meaning follows the engine: legs is leg pairs (multileg) or pistons (mechanical), segments is leg segments, tentacle segments, prop sockets or mechanical parts, tail is wheels for mechanical. Kind change writes that kind's defaults (spine kept) before the commit; Home tiles send the same defaults through `templateFor`.
- Marker rows carry a Skip button for every marker (the engine treats a skipped marker as not required), kept in the row at visibility hidden until hover, selection or skipped state, so rows never change height. Skipped markers draw as muted discs without position and are struck through in the list. Skip honours the Mirror toggle. Snap to centre is a toolbar action on the active marker, enabled only for placed centre markers.
- `limbs/labels.ts` maps marker ids to translatable labels (numbers are read from the engine label), falling back to the engine label for unknown ids; the viewport tags use it too.
- Mechanical shows a read-only component count from the last `mesh.check` beside its fields.
- Live results: Fox guess 24 markers, 5.5 cm median distance to the nearest own joint; Horse quadruped build 32 joints; Flamingo and Parrot bird build 30 joints; Stork as tentacle with 6 segments builds 7 joints; X_Bot_derigged humanoid with thumbs and fingers skipped builds 23 joints; Horse chest moved 5 cm off then snapped.

## v0.4.0 · i18n

- All 27 parent tables gained 170 keys, appended as one block before the closing brace. es-MX and fr-CA inherit unchanged.
- Sources: the 34 keys `i18n check` reported (control rig, keying, drive notes, limb labels) plus 136 keys that reach `t()` through variables: `limbs/labels.ts` (`BASE` marker names, `SERIES`, piston and wheel parts, `leg`, `joint`), `limbs/kinds.ts` field and toggle labels, `drive/deform-pane.ts` (twist and volume rows, `opt()`/`row()`/`data-t` labels, deform methods, driver kinds, channel names `swing`, `twist`, `all`, `rotation`, `translation`), `drive/controller.ts` status labels, and `controls/pane.ts` (`data-t` labels, the `PRETTY` attribute names, layer labels from `LAYER_LABEL`).
- Left out on purpose: the control spaces (Master, Root, Hips, Chest, Head, IK, World) are added as plain `Option` text without `t()`; the axis and channel letters `x`, `y`, `z`; keys a table already had (`Parts`, `Joint`, `Auto`, `Back`, `Score`, `Weight`, `Value`, `Left`, `Right`, `On`, `Off`).
- Terms: IK, FK and pole kept; Bake translated where the language has a standard 3D term (backen, cuire, hornear, ベイク, 烘焙) and left as `Bake` in id and vi; driver, morph, rig and skin follow the existing tables; `Stifle` and `Hock` use the animal anatomy terms.

## v0.4.0 · integration

- Law slip disclosed by UI-CTRL: one edit to `controls/types.ts` (the `vec()` helper) was made by a script instead of a hand edit. The result matches a hand edit; every later edit was by hand. Recorded here, not reverted.
- The Fist group showed one "Finger curl" label per finger; `controls/pane.ts` now maps `curl_thumb` to `curl_little` to their own labels.
- The Deform pane defaulted the elbow volume helper on; HELPERS measured it making elbows worse, so the pane default now matches the engine (hips and knees only).

## v0.5.0 · UI-LIPSYNC

- Files under `workspace/lipsync/`: `controller.ts` (state, engine and route calls), `pane.ts` (host `face-lipsync`), `lane.ts` (viseme lane row), `audio-sync.ts` (the hidden audio element and its reconcile), `licence.ts` (add-on licence dialog), `api.ts`, `types.ts` (tolerant readers), `icons.ts`, `lipsync.css`, `index.ts` (`mountLipsync`). The stylesheet is imported from `index.ts` instead of editing the shared `workspace.css`.
- Hooks in old files: `ClipStrip.onSync` plus one changed line in its `player.bind` call (`pose/clipstrip.ts`), and three lines in `workspace/index.ts` (import, mount after `DriveLive`, `lipsync.setSummary` in `refresh`).
- Audio follows the strip, never the reverse: every `Player` change calls `AudioSync.update()`. Playing: the audio starts at clip time plus a measured start latency (EMA of the gap between `play()` and the `playing` event), then drifts are trimmed by `playbackRate` (gain 2, at most 12 percent, held within 10 ms) and a seek happens only past 250 ms. Paused or scrubbed: the audio is paused and parked at the clip time. Loop wrap shows up as a large error and is a seek. The audio stays silent outside `offset` to `offset + duration`. Tab hidden pauses the audio.
- Morph-only characters (no joints) never started the render loop on Play, because `Viewport.setLive(null)` does not request a frame; `mountLipsync` asks for one redraw on the paused to playing edge so the player ticks. Nothing else in the strip changed.
- Audio bytes are fetched with `fetch` (the window token rides on it) and played from a blob URL, since an `<audio src>` request cannot carry `x-frg-window`. The just-uploaded file is remembered, so the first session never reads it back.
- Generate goes through `POST /api/lipsync/basic` or `/rhubarb` (the routes call `lipsync.apply` and store audio, cues and source in `ext.lipsync`), then asks `anim.list` for the new clip name and `Player.request`s it. Face readiness comes from `lipsync.state.ready` (some mesh carries `jawOpen`). The routes take no offset, so there is no offset field; `AudioSync` still honours a track `offset` if one is stored.
- Space is reserved: the lane row is always mounted at a fixed token height under the strip, the pane keeps fixed boxes for the file row, dialogue text, method note, status (three lines) and track list, and the add-on button hides with `display: none` inside a column that keeps its width. Method switches, an install failing, audio import and Generate moved no rect in the viewport, strip, lane or inspector at 4x CPU throttle.
- Add-ons: Rhubarb uses `/api/addons/rhubarb` (licence dialog with name, licence link and size, poll of `/progress`, Remove). Audio2Face-3D is a slot: its button reads "Licence page" and opens the licence URL; it never downloads.
- Not verified here: a real Rhubarb install (release downloads are blocked in this sandbox). The Rhubarb path was exercised with a stub program that prints Rhubarb's documented JSON, placed in a scratch data dir.

## v0.5.0 · UI-FACE

- Files under `workspace/face/`: `types.ts` (tolerant readers for `face.state`, `face.parts` and the add-on list), `controller.ts` (state, engine calls, AI and add-on flow, look-at), `pane.ts` (host `face-setup`, built once, patched), `overlay.ts` (landmark points and look-at target in the scene), `addon-dialog.ts` (licence dialog). Hooks: `RigMode` gains `face`, `Viewport.pick` is off in face mode, Inspector switches to the Face tab for it, `app.ts` makes Rig > Face live, `index.ts` wires controller, overlay and pane, chains `onModel` and `onFrame`.
- Landmarks are one InstancedMesh with depth test off and constant screen size; picking is nearest projected point within 10 px, not a ray test. Dragging puts a landmark on the first front surface hit; eye centres and jaw pivots (interior points) move on a camera-facing plane through the start point. `face.landmark.set` is sent on release with the Mirror toggle; the counterpart arrives with the next `face.state`.
- Look-at target is a billboarded ring and cross, draggable in face mode; `face.lookat` is sent on release. Toggle needs a built face rig. Default position is in front of the eyes at 1.5 head heights (minimum 0.3 m).
- AI landmarks: the add-on list is read first; a missing add-on opens the licence dialog (name, licence link, size), then install with a determinate progress bar from `/progress`, then `POST /api/face/landmarks/ai`. A 409 is only the fallback, so the normal flow raises no console error. The lip sync pane built its own licence dialog; this one was kept.
- `fetchState` awaits the newest request so notes read the settled state. Parts keep names and vertex counts from `face.parts` across `face.state` refreshes (state omits them).
- Verified live on MPFB2 female and male and Lola: parts, geometric 39 of 41 landmarks, drag, build standard (13 joints), look-at; no layout shift at 4x CPU throttle, no console errors. A real MediaPipe install was not run here (400 MB).

## v0.5.0 · UI-SHAPES

- Files in `workspace/face/shapes/`: `controller.ts` (state from `morph.list`, falling back to `drive.state` when absent; `face.expressions`; all engine calls), `preview.ts` (weights map, writes `morphTargetInfluences` directly, no engine call), `sculpt.ts` (viewport brush), `pane.ts`, `groups.ts` (ARKit 52 by region, then Custom and Corrective), `types.ts`, `shapes.css` (imported from `pane.ts` so `workspace.css` stays untouched), `index.ts` (mount). Hook in `workspace/index.ts`: one import and one `mountShapes` line.
- Slider weights live in the controller and are re-applied after every GLB reload and on every frame after the clip and drive appliers, only for non-zero keys, so they never fight a clip. Expression sliders add their morph weights on top. Joint binds of an expression are not previewed.
- Sculpt is a toggle in the pane, not a rig mode: it sets rig mode to view, uses the paint mouse mapping (left sculpts, middle or Alt orbits), and sets the shape to weight 1. It edits the three.js delta array in place and calls `geometry.dispose()` once per frame to rebuild three's morph texture; one `morph.stroke` is sent on pointer release and a failed call restores the snapshot. Escape cancels. Ctrl smooths, Shift digs for push and inflate (negative strength), `[` and `]` resize.
- Rest-pose geometry to world mapping uses `bindMatrix` for skinned meshes, not `matrixWorld` (FBX imports carry a 0.01 node scale cancelled by the skeleton). Strokes are sent in geometry space, which equals engine world space in metres; mirror sends `plane` from the morphed bounding box centre and `at_weight` the shape weight.
- Space is reserved: lists have fixed heights with an overlay note, QA summary is six fixed slots, edit buttons are always present and disabled. Mirror asks for a name when the shape name has no Left or Right marker.
- Verified on Lola with corrective morphs (shapes not generated on a real head yet): slider changes the canvas, push and grab strokes reach the engine and persist across reload (`edited` true, max delta 0.082 m); layout shift inside the pane 0 at 4x CPU throttle, no console errors.

## v0.5.0 · UI-MOTION

- Files in `workspace/motion/`: `controller.ts` (state from `spring.state` and `skin.parts`, all `spring.*` calls, refetch after every write), `live.ts` (SpringLive), `overlay.ts` (collider wires), `pane.ts` (Secondary motion section appended to the Controls pane), `export-pane.ts` (Export tab), `types.ts` (tolerant readers), `motion.css` (imported from the panes so `workspace.css` stays untouched). Hooks: imports, controller, pane, live and export pane in `workspace/index.ts`; `file.export_vrm` in `shell/file-commands.ts`, `menus.ts`, and the `vrm` path kind in `shell/file-dialog.ts`. `viewport.ts` needed no edit: `poseHost()` and the `onModel`/`onFrame` chain were enough.
- Live preview chains onto `onFrame` after the clip, drive and controls appliers. Pose changes are detected from a signature of the non-spring bones (clip play, scrub, gizmo drag all move it); the sim then steps for 2.5 s after the last change, one `spring.step` in flight, latest wins, dt from the wall clock capped to 1/15 s. In pose mode the current bone locals are sent (spring joints at rest); otherwise `clip` and `time` of the active clip. The last result is re-applied after every mixer update. Clip change resets the sim. Live preview and Show colliders persist in `formrig.motion.preview` and `formrig.motion.colliders`.
- Colliders are line objects parented to the joint bone and counter-scaled by the bone world scale, because FBX imports carry a 0.01 armature scale: offsets and radii are drawn in metres in the joint's orientation, matching what the engine reports (auto capsules sat correctly on head, neck and spine of Lola and MPFB2).
- Chain sliders show the chain mean and write one `spring.chain.set` per release (one undo step). Part picker lists `skin.parts` components for the chosen mesh and preselects a hair, tail or cloth kind when present.
- Export pane: GLB, glTF and VRM through the existing file-command path (`Files.exportAs`), which now also sets the status bar hint `Exported · path`. The VRM meta form writes `vrm.meta.set` with only non-empty fields (authors empty means the engine default Unknown with its warning); the licence URL is read only. `vrm.state` errors and warnings show in a fixed-height list and errors disable Export. VRM stays disabled while the catalogue lacks `vrm.meta.set`. Meta fields are kept in `formrig.motion.vrmmeta`; the engine meta seeds them once when nothing is stored.
- Verified on Lola (5 joint hair-like chain from part, 7 auto colliders) and MPFB2 (chain from leftUpperArm): 60 engine steps move the chain tip 5.7 to 35.2 degrees; the viewport differs between preview on and off at the same clip time; 81 `spring.step` calls in 4 s of playback at 4x CPU throttle; layout rects of view, inspector, clip strip, tabs and the motion section unchanged before, during and after playback and toggles; VRM exported from the pane validates with 0 errors and 0 warnings and lists VRMC_vrm and VRMC_springBone; no console errors.
- Not done: live bone lines in the viewport do not follow spring joints in pose mode (only while a clip is active); thumbnail choice; per-chain collider group assignment.

## v0.5.0 · i18n

- All 27 parent tables gained 271 keys, appended as one block before the closing brace. es-MX and fr-CA inherit unchanged. `./formrig i18n check` reports every parent table at 248/248.
- Sources: the 97 keys `i18n check` reported (add-on install and licence dialog, lip sync, face parts, shape and expression messages, secondary motion, VRM check) plus 174 keys that reach `t()` through variables: `data-t` labels in the face, shapes, lip sync and motion panes, `opt()`/`row()` in `workspace/skin/labels.ts`, the label tables (`ROLE_LABEL`, `TIER_LABEL`, `TIER_NOTE`, `SOURCE_LABEL`, `GROUP_LABEL`, `BRUSH_LABEL`, `FALLOFF_LABEL`, `PARAM_SPECS`, `FORMATS`, `FLAGS`, `CHOICES`, `TEXTS`), shape check summary labels, the expression kind words, `status.working()` labels, landmark name words split by `labelOf()`, dialog titles and buttons, and the export pane texts including the VRM meta form.
- Left out on purpose: CMU clip names, home tile names, the raw `Rhubarb` and `Audio2Face-3D` source labels, and the `GLB`, `glTF` and `VRM` button text, none of which pass through `t()`; keys a table already had.
- Terms: ARKit, VRM, IK, FK, Rhubarb, Audio2Face-3D, MediaPipe and CMU kept. Bake translated with the standard term where one exists (ベイク, 베이크, 烘焙) and left as `Bake` in id and vi; rig, skin, morph, collider and spring bone follow the existing tables or stay in English where the language has no common term (el, th, hi, vi, id). AI is ИИ, ШІ, VI, YZ, ΤΝ in ru, uk, sr-Latn, tr, el and stays AI elsewhere.
- Uncertain: viseme (βίζημα, vizem, विज़ीम, วิซีม), Drag as spring resistance (Сопротивление, Αντίσταση, Hambatan, 阻力), Set for a shape set (Σύνολο, Набор, 集合), lip seal gap, Core tier word in ar, hi and th.

## v0.5.0 · integration

- Sculpt strokes are sent in world space: points go through the target's bind or world matrix and the radius is multiplied by its scale before `morph.stroke`, which reads world metres. Mixamo FBX meshes carry a 0.01 node scale, so geometry-space points were 100 times off on Lola.
- Clip import accepts `.asf` and `.amc`. The browser picker takes both files at once and uploads the `.asf` first; a lone `.asf` answers with a note instead of "Clip imported". The native dialog filter adds `amc` (the engine finds the `.asf` beside it).
- Two add-on licence dialogs exist (`face/addon-dialog.ts`, `lipsync/licence.ts`), built in parallel. Merge into one shared dialog in a later pass.

## v0.6.0 · UI-EXPORT

- Files: `workspace/export/{types,controller,usd}.ts` and `export.css`; `motion/export-pane.ts` is now the Export tab for profiles. Hooks: `shell/file-commands.ts` (`Files.exportProfile`, command `file.export_profile` with `profile`, `format`, `options`, `route`; a call without a profile does nothing), `shell/file-dialog.ts` (`fbx` and `usd` path kinds).
- Export tab order: target list (GLB, glTF, VRM, then every profile from `export.profiles`, each with its formats on the right), the engine's description, Options (Format, Axis, Unit, Influences), the USD add-on row, Check with a findings list and counts, Export, then the VRM meta form (moved below Export so Export is reachable without scrolling). All blocks have fixed heights, so a target switch moves nothing in the pane or viewport (4x CPU throttle, 14 targets).
- Options follow the engine: Axis and Unit are read only unless the profile lists them in `free` (Blender); Format is a select only for profiles with two formats; Influences is a select over `influences_allowed`. Axis and Unit show the profile's `fbx` axes when Format is FBX. Only values the user changed are sent in `options`; the same options go to `export.check`.
- Check runs on target change, option change and (debounced 350 ms) on every summary refresh. Findings keep the engine's order by severity; a finding with `auto` shows "Fixed on export" and does not block Export. Plain GLB and glTF have no check; plain VRM still uses `vrm.state`. Export is disabled while a non-auto error remains, which matches the engine refusing without `force`; no force switch is offered.
- `export.run` replies with `written: false` and a message when errors remain; the Files method toasts the message and records no output. USD: `export.run` answers `route`, the pane posts `{path}` to it; a 409 from the route (add-on missing) opens the licence dialog, installs and retries once. The add-on row reads `/api/addons/` for id `usd`, shows status and size, Install or Remove, and a determinate bar from `/progress`.
- One add-on dialog: `face/addon-dialog.ts` now takes `AddonPrompt` (`name`, `license`, `licenseUrl`, `sizeMb|null`); `lipsync/licence.ts` is a three line adapter onto it. The lip sync copy "Accept and download" and the "Add-on" row label are gone; the shared wording is "Accept and install" and "Name".
- Verified on X Bot (rigged FBX) against the live engine: all 13 targets check; GLB (Godot), FBX (Unity, Maya) and VRM 1.0 write from the pane; USD waits for the backend route.

## v0.6.0 · UI-CONVERT

- Files under `workspace/convert/`: `types.ts` (tolerant readers for `rig.detect`), `controller.ts` (state, `rig.detect` after every summary, `rig.convert`, `rig.map.set`, `rig.map.clear`), `card.ts` (Rig found card), `map-pane.ts` (joint map), `convert.css` (imported from `index.ts`), `index.ts` (`mountConvert`). Hooks: two host divs in the `Inspector` template (`convert-card` at the top of the Check pane, `convert-map` at the end of the Skeleton joints sub-pane), an import, a mount and a `setSummary` line in `workspace/index.ts`.
- The card is one fixed block (title, four rows, Keep names, Rename to with a target select, a two line status), always mounted; it only patches text, disabled and the found badge, so a detect result moves nothing. Keep names sends `rig.convert {mode: preserve}`, Rename sends `{mode: rename, target}`. The target is remembered in `formrig.convert.target`.
- Table rows come from the detect reply itself (`joints` plus `unmapped`, sorted by index), never from `doc.summary`. After a rename the summary and the detect reply arrive at different moments; rows built from the summary showed 0 of 65 mapped for a few hundred ms. With one source the table goes from the old names to the new in one patch (checked with a MutationObserver at 4x throttle: one state).
- The joint map is a folded section (state in `formrig.convert.map`), closed by default so the tree keeps its space. Open height is fixed. Unmapped rows get a warn bar and tint; `known_extra` joints (twist, ik, tips) are not highlighted. Row select is native, options are refilled only when the canonical list changes; choosing Unmapped sends `canonical: null`. Clear sends `rig.map.clear` with no joint, which drops user overrides and returns to the detected map. A name click selects the joint in the viewport.
- The Skeleton pane now scrolls (`overflow-y: auto`) and the joints sub-pane keeps `min-height: min-content` with the tree at five rows minimum, so opening the map never crushes the tree.
- Canonical names offered when the reply carries none: the VRM humanoid slots built in `defaultCanonical()` (same set `canonical_slots` returns, plus fingers).
- Verified live (8710 and 5710) on X Bot, Lola and the scratch UE5-style GLB: card, Keep names, Rename to UE5, map edit, Unmapped only, Clear. Check tab and Skeleton tab rects identical before and after at 4x CPU throttle; no console errors. The UI was first exercised against a mocked reply (engine commands had not landed yet).

## v0.6.0 · UI-RETARGET

- Files under `workspace/retarget/`: `controller.ts` (state, engine calls), `panel.ts` (popover built once, patched), `ghost.ts` (source skeleton overlay), `types.ts` (tolerant readers), `icons.ts`, `retarget.css` (imported from `index.ts`). Hooks: three lines in `workspace/index.ts`; `pose/library.ts` exports `load`. `clipstrip.ts` is untouched: `mountRetarget` inserts its button after the Library button, and chains `onModel` and `onFrame` after the existing handlers.
- The panel is a non-modal fixed popover in `#overlay-root` (`z-context`, fixed size), so the viewport stays live for scrubbing and orbiting while it is open. It closes only from its button, the strip button or Escape, never on an outside click.
- Sources: library (`/api/library/clips`, path), clip (document index) or file (native dialog in Tauri, the shell prompt in the browser, since no route stores a file without importing it). Batch takes several paths (semicolons in the browser prompt). Options persist in `formrig.retarget.options`.
- After a run the strip selects the new clip with `Player.request(name)`; batch selects the engine's `selected` clip. The status line shows the mean of both feet from `stats.foot_slide` (source, before, after in mm).
- Chain rows follow `anim.retarget.chains`: enabled toggle, start and end selects, reset button (kept in the row at visibility hidden unless `edited`). An edit sends the full joint path from start down to end, built from the parent indices of the summary; an end that is not below the start is refused with a message. Reset sends `joints: null`.
- Ghost: `anim.retarget.source_pose {source, time}` at the playhead fraction of the source duration, one call in flight, latest wins. The source units are multiplied by the `scale` the retarget returned (BVH is cm). It is one `LineSegments` in `--warn`, geometry reallocated only when the segment count changes. It is available after a run, for every source kind, and cleared when the skeleton changes.
- Verified live on Zlorp (8720 and 5720) with the library Walk: retarget in 2.1 s, status foot slide 27.0 source, 35.7 before, 0.0 after mm; new clip selected and playing; ghost drawn and following; chain edit on leftArm, reset, toggle; batch of two library files; view, strip, inspector, canvas and rail rects unchanged through all of it at 4x CPU throttle; no console errors.
- Not done: joint select labels are truncated in the narrow rows (full name in the option list); the ghost is drawn at the source origin, not aligned to the retargeted root.

## v0.6.0 · i18n

- All 27 parent tables gained 79 keys, appended as one block before the closing brace. es-MX and fr-CA inherit unchanged. `./formrig i18n check` reports every parent table at 285/285 and `npm run typecheck` is clean.
- Sources: the 40 keys `i18n check` reported (the Retarget panel, chain and source messages, foot slide words, add-on status, export check and convert messages) plus 39 that reach `t()` through variables: the convert target and convention labels (`TARGET_LABEL`), `run()` labels in `convert/controller.ts`, the Retarget root, feet and pose option tables in `retarget/types.ts`, the Export tab option tables (`AXIS`, `UNIT`, `INFL`) and the issue count words. Every key was confirmed in source first; keys a table already had were skipped.
- Corrections to the scratch list: "Keep names stores the map; Rename changes the joint names" is one string in `convert/card.ts`, so it is one key, not two. `Convention`-column labels from `conventionLabel()` (HumanIK, CC / AccuRIG, Auto-Rig Pro, CMU / BVH, Rigify) never reach `t()` and were left out.
- Terms: FBX, USD, VRM, Unity, Unreal, Mixamo and FormRig kept (the five convert target names are identity keys). Retarget stays as `Retarget` in Latin-script tables, katakana and hangul in ja and ko (リターゲット, 리타깃), 重定向 in zh, Ретаргет in ru and uk. Rig follows each table's existing Rig word.
- Uncertain: Plant (foot plant) as Fixieren, Fijar, 固定, Фиксация, Pasak (id); Convention in hi and th (परिपाटी, ข้อกำหนด); Source ghost phrasing; the count suffixes errors, warnings, notes and failed, which are appended after a number (ja and zh use counters such as 件 and 个); Batch in several languages (Stapel, Lote, Paket).

## v0.7.0 · UI-GOF

- Files under `workspace/gof/`: `types.ts` (tolerant readers for `GET /api/gof`, the seven targets), `api.ts`, `controller.ts` (4 s poll while visible, send, toast on new arrivals), `send-pane.ts` (Send to... block in the Export tab), `inbox.ts` (Received on Home), `gof.css`, `index.ts` (`mountGof`, commands `file.send.<target>`). Hooks: `.frg-ws-gof-host` div in `motion/export-pane.ts` above the VRM meta, import, mount and `setSummary` in `workspace/index.ts`, a `Send to...` submenu in `shell/menus.ts`, a Received section in `shell/home.ts` (slot `received`, found by the module), `file.import_received` and `Files.importReceived` in `shell/file-commands.ts`.
- Import goes through `POST /api/gof/import` so the backend records the entry as seen, but through `Files` so the unsaved changes prompt, recents and the session still apply. Send is `POST /api/gof/send {target}`; the reply path is shown and toasted.
- Everything is fixed size: seven chips in a 2 column grid, a 2.5 line detail, a 2 line status, a 3 row inbox box with the empty text inside it. A target switch, a send and an arrival move nothing (4x CPU throttle, rects identical).
- A new arrival after startup raises a toast with Import; entries already waiting at startup only show on Home.
- Running state reads `targets[].running` from `GET /api/gof`. The window cannot probe the sister apps itself: a refused connection is logged as a console error. Blender, Unity, Unreal and Any have no health route and show no dot.

## v0.7.0 · UI-AI

- Files in `workspace/ai/`: `api.ts` (HTTP to `/api/models`, `/api/cloud`), `types.ts` (tolerant readers), `controller.ts`, `pane.ts`, `keys.ts` (cloud keys form for Preferences), `index.ts`, `ai.css`. The panel is an AI rigging fold in the Skeleton tab under the joint map (host div `ai-models` in `inspector.ts`, `mountAi` in `workspace/index.ts`); no rail entry.
- Panel: model list (kind, status from hardware and probe), a detail block (kind, task, licence, size, probe reasons, licence notes with severity), option rows built from the adapter option schema (enum, boolean, number), Install, Run, Add key, Remove and Cancel, a progress bar with stage text, the candidates list (Apply, Compare, Remove), and a compare and blend block (limb checkboxes with largest weight difference and dominant agreement, Amount slider, Blend). Every region has a reserved height; progress is a scaleX bar; nothing moves at 4x CPU throttle.
- Run is `POST /api/models/{id}/run` with the window options and `mesh: current`, polled on `/jobs/{job}`; install is polled on `/{id}/install/progress`. A finished run is stored with `POST /jobs/{job}/apply {mode: candidate}`; Apply is `ai.apply {candidate: index}`; Compare is `skin.compare {a: live, b}`; Blend is `skin.blend {from, regions: [{limb}], amount}`. The geometric source is always listed; the Geometric bind button in the unavailable offer switches the source and opens the Skin tab.
- A model that cannot run (hardware codes or probe) shows its reasons and offers Use a cloud model and Geometric bind. With Local only on, cloud models and models that need a download show why in the detail line and the header chip; the chip opens Preferences, AI Models.
- Licence dialog: `face/addon-dialog.ts` gained optional `notes` (info, warn, conflict) and, when any note is a conflict, an acknowledgement checkbox that keeps Accept disabled; `lastConflictAccepted()` feeds `accept_conflicts`.
- Preferences: the existing `localOnly` key keeps its name, label is now Local only, and its value is pushed to `PUT /api/cloud/local-only` at start and on every change. Keys and Models holds the keys form (`PUT|DELETE /api/cloud/{id}/key`, status from `GET /api/cloud/status`); key values are never kept in the window.
- Verified live on Lola with the stub adapter: run with weights nearest gives a 22 joint candidate with 11613 weight rows, compare reports 51.2 percent dominant agreement and scores 89 / 65, blend of one limb is one step, Apply takes the rig from 67 to 22 joints and undo restores 67, cancel ends a run as cancelled.
- Not done: a fresh `ai.candidates` after an undo drops the candidate with the undo, as the engine stores it in the document history.

## v0.7.0 · i18n

- All 27 parent tables gained 73 keys, appended as one block before the closing brace. es-MX and fr-CA inherit unchanged. `./formrig i18n check` reports every parent table at 341/341 and `npm run typecheck` is clean.
- Sources: the 53 keys `./formrig i18n check` reports, plus 20 that never reach a `t()` literal: `data-t` attributes in `workspace/ai/pane.ts` and `workspace/gof/send-pane.ts` (AI rigging, Add key, Amount, Blend selected regions, Candidates, Compare and blend, Run, Send to..., Task, the cannot-run offer sentence, Use a cloud model), the `KIND_LABEL` values Local, Cloud and Own, the severity labels Licence conflict, Warning and Note in `face/addon-dialog.ts`, the two `note()` sentences in `ui/settings.ts`, and the `Import Received...` label in `shell/file-commands.ts`. The scratch list words already in every table (Install, Remove, Cancel, Apply, Done, Import, Kind, Licence and others) were not repeated.
- Terms: GoF, FormRig, formcraft, formfabric, formsurface, Blender, Unity and Unreal kept. Rig follows each table's existing Rig word; skin follows the existing Skin word. Local only is translated as a mode name (Nur lokal, Solo local, Kun lokalt and so on) and reused inside the sentences that mention it. Geometric bind follows each table's bind wording; Blend follows each table's existing Blend word.
- Uncertain: Candidate and Candidates (Kandidat, Candidato, Ehdokas, 候補, 후보, 候选, 候選); Amount for the blend slider (Stärke, Cantidad, Mængde, 量, 양); Own as the third model kind (Eigenes, Propio, 自分用, 自有, अपना); Sent to is followed by a target name in code, so word order in hi, tr and ja reads as a label rather than a sentence; Network allowed as the header chip; Task in zh-TW as 工作; the th and hi renderings of the Local only sentences.

## v0.8.0 · CARRY (workspace/retarget, workspace/lipsync/api.ts)

- Retarget File and Batch in the browser no longer ask for a typed path: `retarget/store.ts` opens one hidden file input (kept, not rebuilt), uploads every chosen file to `POST /api/files/store?kind=motion` and the controller uses the returned paths; an `.asf` chosen with its `.amc` is stored beside it and left out of the source list. Tauri keeps the native dialog. The status line reads the existing `Importing clip` while uploading. Lip sync `uploadAudio` posts to `/api/files/store?kind=audio`. No string was added, the two prompt strings of v0.6.0 are now unused.
- Ghost alignment: the ghost asks `anim.pose` for the playing clip at the player time next to `anim.retarget.source_pose`, finds the hips joint of both (name ending in hips or pelvis, else the first root), and shifts the scaled source skeleton so the two hips coincide in x, y and z. One extra call per frame in flight, latest wins, the same geometry buffer. Measured with Lola and the library walk (scale 0.011): ghost hips were 3647, 3646 and 3648 mm from the retargeted hips at 10, 50 and 90 percent of the clip (BVH origin, in cm), now 0; screenshot `v8-carry-ghost.png` shows the ghost lines over the figure, the pixel difference of ghost on and off is confined to the body box.
- Layout: the viewport, strip, Retarget popover and inspector rects are identical before the upload and after upload, run and ghost on; no console errors; `npm run typecheck` and a vite build into a scratch folder pass, `./formrig i18n check` 340/340 for every table.
- Not done: the ghost is aligned at the hips only (the retargeted feet may differ from the source feet, which is what it shows), and it follows the playing clip, not only the retargeted one.

## v0.8.0 · QA (workspace/rig.ts, workspace/strip.ts)

- Found by the window sweep on Lola and MPFB2: a character imported with its own skeleton and skin (engine stage `none`) left Bind, Run report, Add helpers, Build control rig, the paint tool and the pose tool disabled, so the Phase 18 exit criterion (a Mixamo or UE5 rig gets a control rig without re-skinning) held in the engine but not in the window. `RigController.stage` now reads the document summary when the engine stage is `none` and the skeleton has at least two joints: `bound` when any mesh is skinned, `skeleton` otherwise. `ownStage` keeps the engine value and gates the Build skeleton button and `build()`, which still need markers. Measured: Lola import then Build control rig gives 65 controls, pose mode draws the control shapes and the paint tool shows the heat map on the artist weights, no console error; the native marker, build and bind flow is unchanged.

## v0.8.0 · LEAD

- `@tauri-apps/api` 2.11.1 to 2.12.4, so it shares a minor release with the tauri 2.12 crate and `tauri build` passes without `--ignore-version-mismatches`. Version 0.8.0.
- Open from QA: the export check summary reads "1 warnings" (the tables have no singular form); the strings "Paths of the animation files, separated by semicolons" and "Path of the animation file" are no longer used by the window but stay in the tables until the next extract.

## v0.9.0 · DEFORM (workspace/deform, viewport.ts hooks, drive/deform-pane.ts)

- One patched material per skinned mesh (`onBeforeCompile`, constant `customProgramCacheKey`), the mode is a uniform only: 0 stock linear blend, 1 dual quaternion, 2 delta mush, plus a stretch heat map. The stock skinning chunks sit verbatim inside the linear branch, so linear mode is bit identical to the unpatched material (maxdiff 0.00000 over three poses on Xbot and Michelle). Toggling modes and the heat map 200 times: 0 shader links, 0 new programs, geometries and textures unchanged.
- Dual quaternion is computed on the CPU per frame from `skeleton.boneMatrices` into one RGBA32F texture (3 texels per bone), blended per vertex with antipodality against the highest weight bone. A bone whose matrix is not rigid (scale or shear) sends its weighted share back to linear blend, and the pane says so in words.
- Delta mush and the heat map run as float render target passes (skin, Laplacian ping pong, frame and delta restore, heat) on a pack from the engine (`deform.preview_pack`), so the weld, neighbour and delta data match `frg_drive::delta_mush`. Every mode works in skin space and applies `bindMatrix` around the result, which removed a 100x error on the 0.01 scaled armature.
- Programs compile before reveal: `swap` awaits `renderer.compileAsync` for the model and the chain before the first draw. Without `EXT_color_buffer_float` the window shows one plain line and delta mush and the heat map stay off.
- Layout: the Preview block and its note line are built once and patched in place; the status query of the old note excludes the new one.
- Not done: the preview does not follow morph targets in the chain (positions only come from skinning), the heat map range is fixed at log2(1.5), no WebGPU path.

## v0.9.0 · DEFORM measured

- Parity against the engine (Xbot 28374 vertices and Michelle, 8 poses incl. 179/181 degree flips, iterations 10/0.5 and 20/0.3): linear and dual quaternion positions within 3e-6 relative, delta mush within 1e-6 relative except one 1e-4 case, `compare` against `frg_drive::delta_mush` 0.0. One pose (hand z180 with shoulder y270) gives dual quaternion 5e-4 absolute, a near antipodal tie.
- Rendered pixels, GPU against the engine mesh drawn with a plain material: at most 0.022 per channel and at most 8 pixels above 2/255 of 640 x 640.
- Frame cost on SwiftShader only (software GL, no hardware): 270 to 460 ms per frame in every mode including stock linear, so the 50 ms exit number is not measurable here; chain cost on the CPU side 0.2 to 3 ms. Reveal: no draw of the new model before compile end.

## v0.9.0 · WINDOW (workspace/controls, workspace/skin)

- Controls tab: `limb-pane.ts` (new) is one host block inside the Controls pane, built once and patched. Limb solver (limb and solver selects; leg block: coupling, two biases, hock limits, Fit coupling from clip; reach block: soft reach, stretch; spline block: length, stretch amount, curve, even spacing, twist start, end and easing), Eyes (aim toggle, convergence, head follow, distance, four limits) and Pistons (list, body and rod joint, mode, stroke, max aim, Add or Update, Remove). Every section is always present at fixed size; a section that does not apply to the limb solver or the character is dimmed and disabled, never hidden, so nothing moves when controls are built or the solver changes (4x CPU throttle, header tops identical before and after Build control rig on Xbot, layout shift 0).
- Commits happen on `change`, not `input` (no preview command exists for these settings). Eye range fields hold the field values until the call settles, because the command takes all four and a repaint from the previous reply would overwrite the next field typed. The stretch toggle sends 1 or 0 (the engine stores a number).
- `types.ts` reads `limbs[].solver` and `settings`, `eyes` and `pistons` from `control.state` tolerantly; control `kind` values `eye_target`, `spline_ctl` and `piston` get overlay shapes (`eye`, `knot`, `rod` in `shapes.ts`) and a token colour per kind in `overlay.ts`. Engine shape names `target` and `piston` map to them. A piston control has no gizmo. The control list shows Eye target, Curve point and Piston instead of the kind ids.
- Paint panel: `weight-ops.ts` (state and commands) and `weight-tools.ts` (UI) add a Weight tools section under the existing tools. Vertex scope is a painted selection (Paint, Select, Deselect segments; shift removes) kept for one mesh and drawn as a white tint in the vertex colours (`surface.setSelection`); no selection means the whole chosen mesh. Hammer, Move (active joint to chip list of targets), Copy and Paste, Transfer (mesh of this document or Another file, uploaded through `/api/files/store`, with Fit to target size), Gradient (two clicks on the model, object space points), Invert, Levels, Quantize (one joint or all). Results: a status line with changed and skipped counts, and a transfer card with matched percentage, lowest weight before clamp and the joint map (6 fixed lines).
- Found while verifying on Xbot: `PaintSurface.ensure` read skinned vertices raw, so on a 0.01 scaled armature the picking boxes were 100x too small and no stroke hit the mesh. It now reads `SkinnedMesh.getVertexPosition`. This also fixes painting on any character whose skeleton carries the unit scale.
- Argument choices that differ from the research text because the engine fixed them: joints by `joint`, quantize all joints by omitting it, paste `missing_influence` error, drop_renormalize or fold, transfer `max_normal_angle` in degrees and `max_distance` in metres (0 in the window sends nothing, which is the engine's automatic reach).
- Not done: spline curve hull line between curve points, a free piston add from the two selected joints (the window has two selects), the `control.build` options (eyes, spline_chains, digitigrade) have no switches, a transfer source mesh index inside a file is a number field.

## v0.9.0 · I18N

- 127 keys added to each of the 27 parent tables (one block before the closing brace). The checker saw only 21 of them (`t()` literals, 340/361 to 361/361); the rest reach `t()` through option maps and `data-t` labels in `limb-pane.ts`, `weight-tools.ts`, `weight-ops.ts` (command labels), `deform-pane.ts` and `controls/pane.ts`, so the list was collected by reading those files and testing every candidate against the tables. `es-MX` and `fr-CA` untouched.
- Terms follow each table: joint, weights, mesh, dual quaternion and delta mush as already rendered there. Genre terms that animators use untranslated stay Latin where the table already did so (Spline, Ease in, Ease out, Catmull-Rom, delta mush, FK, Hammer in de and da). Degree units are spelled "(deg)" as a word in the language, metres as m.
- Left in English on purpose: Catmull-Rom (a name); Spline in cs, da, de, el, es, fi, fr, it, nb, nl, pl, sv, tr, vi.

## v0.9.0 · QA

- `workspace/skin/weight-ops.ts`: Transfer from another file sent `align: 'fit'` when Fit to target size was on. `fit` scales by height only, which matched 5.2 percent (Soldier to Xbot) and 0.0 percent (Xbot to Soldier). It now sends `auto` (joint similarity when the skeletons share names, height fit otherwise): 33.5 percent and 43.0 percent matched, dominant joint agrees on 69 and 79 percent of vertices. Verified in the window: card shows 33.5 %, lowest weight -0.276, 49 joint lines.
- `workspace/viewport.ts` (`swap`): after a scale fix (Horse, 0.01) the model was a dot until Frame was pressed, because the camera only reframed on a new file. The viewport now reframes when the bounding sphere changes by more than 4 times in either direction.
- Measured, not changed: eye aim is on by default, so at zero controls Xbot's eye joints differ from the clip by up to 4.4e-3 (matrix entry); limb solver and Deform panes shift 0 px under 4x CPU throttle on Xbot, Horse and Fox.

## v0.10.0 · STABILITY (ui/i18n.ts tn, new ui/plural.ts)

- `tn` picks the plural category from a frozen table in `ui/plural.ts` (CLDR cardinal rules for whole numbers, 30 codes) instead of `Intl.PluralRules`, so the WebView's own ICU cannot change grammar. Checked against Node 22 `Intl.PluralRules` on 22 sample integers (0 to 1000000) for every code: 660 comparisons, 0 differences, vi included (research 24 says vi follows hi; CLDR and Node both give vi no plural, the table follows them).
- Key convention: `"<other string>#<category>"` for every category except `one` and `other`; `one` uses the translated `one` string, `other` the translated `other` string. A missing `few`, `many`, `zero` or `two` form for ru, uk, pl, cs, sr-Latn or ar falls back to the `other` form and logs one dev warning (`import.meta.env.DEV` only). `many` for es, fr, it and pt-BR (one million and up) falls back silently. `{n}` is replaced everywhere in the string.
- Call sites that print a count and a noun without `tn` are listed in `/home/claude/scratch/v10_surface_STABILITY.md` for WINDOW.

## v0.10.0 · WINDOW (retarget, face, motion, export panes)

- New options are sent only when they differ from the engine default and only when the command schema in the catalogue lists the key (`anim.retarget` options, `face.shapes.generate`, `face.lookat`, `face.landmarks`, `export.run` options), because the schemas are closed. A key the engine does not list leaves its control dimmed, never hidden, so nothing moves.
- Retarget panel: Foot contact (Basic, Steady), Twist joints, Four-legged, Stride (Off or On with Length, Spread, Side, Blend and Move hips). The status line reports foot slide source, before and after, plants, twist joints with error, legs planted and the stride factor. Panel height 25 units, status 4 lines.
- Export pane: Pose (Automatic, T pose, A pose, As it is), Arm angle, Textures (FBX only), Posing skin; after a write the status shows the arm angles, vertices moved, armpit volume and a pinch warning, and the texture report.
- Face: Mouth line (source and confidence), Stylized (Auto, Off, On) sent with Geometric, a reserved three line note when the mouth must be placed by hand, Look type (Eye joints, Look shapes) sent with the look target. Shapes block: jaw limit, Tongue, Eye look and Look angle, and a six slot result card (driver, angle, fit, arc error, tongue, eye look) with the engine's reason underneath. `face.state` carries no `mouth` yet, so the mouth is kept from the `face.landmarks` reply.
- Secondary motion: Cloth grids (columns, rows, loop, add from part, per grid Check and Apply fit, per column error list, VRM warning), Jiggle bones (joint, preset, add, remove) and VRChat limits (Check). Lists are fixed height with their own scroll.
- Hock min and max in `limb-pane.ts` clamp to each other when edited. `ShapesController` takes the `RigController` and asks `morph.list` only with a mesh, and treats `no_mesh` as empty with no `drive.state` fallback. `ai/controller.ts` asks `doc.summary` before `rig.limbs`. Helpers add shows the left out kinds from `rom.left_out`.
- `tn` now used for counts in face, retarget, export, motion, lipsync and clip strip messages.
- Process slip: one repo edit (shapes/types.ts, three label strings) was made with sed instead of the Edit tool; the result is identical to the hand edit and is reported to the parent.
- Not done: authoring a grid from chosen existing chains (`spring.grid.add`), a manual placement flow for the stylized mouth beyond the prompt, and the multi mesh candidate rows.

## v0.10.0 · DEFORM2 (workspace/deform: glsl.ts, chain.ts, mesh.ts, pack.ts, index.ts)

- Delta mush in the window is Direct Delta Mush now (engine side in native/HASHOUT_LOG.md). GPU passes B (Laplacian ping pong) and C (normal, tangent, bitangent frame restore on the posed mesh) are removed together with `PASS_SMOOTH`, `PASS_FRAME`, the triangle and tangent textures and the `uDmT`, `uDmN` uniforms. One pass `PASS_DDM` replaces them: for each welded vertex it reads K Omega slots (3 RGBA32F texels each, 2048 wide data texture), the bone matrices from the existing bone texture, accumulates Q = sum M Omega, finds the rotation with the same 5 sweep Jacobi quaternion solve as the engine and writes the smoothed posed position, the rotation quaternion and the final position (the last one feeds the stretch pass). Pass A (skin) now runs only for linear and dual quaternion; pass D (stretch) is unchanged and reads the DDM output in delta mush mode.
- Render: mode 2 of the one patched material reads position and quaternion by `aWeld` and outputs `bindInverse * (q + rotate(quat, aDelta))`, normals `rotate(quat, aNLocal)`. Same attributes, same program key `formrig-deform-v1`, mode and heat stay uniforms.
- `toSkinSpace` (pack.ts) carries the engine pack, built in mesh space, into the skinned mesh space of the bind matrix once per pack: Omega (3x3 block by B3 Omega B3^T, vector by B3), smoothed position, delta and normal. It replaces the uniform scale multiply of the delta, so a non uniform or rotated bind also works. The pack cache stores the engine pack; the conversion runs in `apply`.
- Iterations and step are pack parameters now: changing the slider fetches a new pack (as before, the key included both), the pass count no longer exists on the GPU and the frame cost does not grow with iterations.
- Measured (scratch/deform2, SwiftShader software GL, Chromium via Playwright). Against the engine, 8 poses incl. 179/181 and 270 degree flips, passes 10/0.5 and 20/0.3, K=12: Xbot (12473 and 15901 vertices) linear 3.4e-7, dual quaternion 6.1e-7, delta mush 3.8e-7 of the bounding diagonal, normals 9.6e-6 rad; Michelle linear 4.7e-7, delta mush 5.2e-7 (normals 2.5e-5 rad), dual quaternion 2.3e-4 (the known near antipodal pose, unchanged). Linear mode against the unpatched material: maxdiff 0.00000 on Xbot and Michelle in three poses. Toggling every mode and the heat map 200 times: 0 shader links, 12 programs before and after, geometries 7 and textures 51 unchanged, no frame without the model. Rendered Xbot delta mush against the engine mesh with a plain material: at most 3 pixels above 2/255 of 640 x 640 (rest 0; linear mode shows up to 1 in the same poses). The Michelle plain material reference differs in every mode including linear (27263 pixels), a limit of the reference material in the scratch script, not of delta mush.
- Frame time under SwiftShader (rasterising 28374 vertices in software dominates, so it is noisy with the other agents building; median ms per frame before and after): linear 216 and 203, dual quaternion 199 and 198, delta mush 242 and 247, linear with stretch map 195 and 195, dual quaternion with map 225 and 206, delta mush with map 175 and 267. The chain on its own (submit plus `gl.finish`): delta mush 0.3 and 1.2 ms, with map 0.3 and 1.0 ms. No hardware GPU here, so the 2.0 ms budget of research 19 is not measured on hardware.
- Data: texture size of Omega at K=12 is 36 texels per welded vertex (about 9 MB at 16k vertices), pack transfer 8.5 to 11.4 MB per mesh as JSON.
- User-facing strings: none changed. "Smoothing passes" and "Smoothing step" still describe the setting; the pane never named the relaxation or the frames.
- Not done: no hardware GPU timing, the pack is large for 60k vertex meshes (about 40 MB as JSON at K=12; a binary route would be the fix), the preview still ignores morph targets in the chain.

## v0.10.0 · I18N

- Added 76 plain strings and 15 count pairs (`tn`) to all 27 parent tables; `./formrig i18n check` reports 406/406 everywhere, typecheck is clean, no U+2014 or emoji in the tables. es-MX and fr-CA untouched.
- Sources: the checker list plus strings the checker cannot see (the `tn` calls in export-pane.ts whose count argument contains parentheses, and keys reaching `t()` through variables or `data-t`), found from `git diff f11134f` and the window builder's list. Already translated keys (Pose, Mouth, Tongue, Angle, Shapes, Chest, Custom, Preset, Apply, Remove, Check, Loop, Rows and others) were skipped.
- Plural lookup in `tn`: non English tables are read as `<other>#<category>` for zero, two, few, many and other, the singular key for `one`, and the plain `<other>` key as fallback. Every table has the singular and plural key per pair. Extra forms: pl `#few`, `#many`; ru and uk `#few`, `#many`; cs `#few`, `#other`; sr-Latn `#few`, `#other`; ar `#zero`, `#two`, `#few`, `#many`, `#other` (the dev warning in `tn` fires for any REQUIRED category without its key, so cs, sr-Latn and ar carry `#other`). ja, ko, zh-CN, zh-TW, id, th, vi use one form for both keys.
- Arabic status counts (vertices moved, chains differ, shapes missing, joints not mapped, clips retargeted, textures written) use an invariant label with the count, to avoid agreement errors in the dual and few forms.
- Terms reused from each table: Retarget stays Retarget where the table keeps it (ja, ko, zh use the table's own word), Skin, Chain, Joint, Colliders. New terms: jiggle bone, cloth grid, twist joints, volume keeping.
- Not done: `{n}` count strings were not checked for languages with grammatical gender on the status words beyond the forms above; native review is advised for ar, hi, th.

## v0.10.0 · QA (workspace/motion/motion.css)
- `.frg-ws-exp-status` had a minimum height of three lines and grew to about nine after an A pose export with textures, moving the Export button (measured 72 to 134 px at 4x CPU). It is now five lines tall with its own vertical scroll, so the pane no longer shifts when the result arrives.
- Measured and left: the cloth grid chain list grows with each added column (70 to 308 px for 12 columns) because it has a maximum height but no fixed one; a number field committed with Enter keeps the unclamped number until it loses focus; the Template select in the strip keeps the last choice when another document is opened (Quadruped stays after Horse).

## v0.11.0 · WINDOW3
- Weight selection is per mesh (`Map<mesh,Set<vertex>>`); every weight tool runs once per selected mesh, or once for All meshes (the new default scope) or the one chosen mesh. Copy stays single mesh.
- Gradient is sent in screen space: points are NDC with x scaled by the aspect, `view` is aspect scale times projection times inverse camera (engine positions equal world positions). Xbot: 20,194 vertices changed with the default scope.
- Transfer source mesh is a select filled from `weights.source_meshes` when the catalogue has it (requested from DEFORM4, not present), else one entry First mesh.
- Number fields already clamp on Enter in `ui/number-fields.ts` (measured: 99999 becomes max); the v0.10.0 note was stale and no code changed.
- Mouth by hand: three placement buttons and a click on the model call `face.landmark.set` with mirror false, then `face.landmarks` reruns with min_confidence 0; triggered by the `mouth_manual` refusal.
- Fit coupling refusal is kept in the limb pane (`fitRefusal`) instead of a toast. Chain lists and chips have fixed heights with their own scroll. Strip Template resets to the default on a new document.
- Export pose line is composed in the window from `options.pose`; engine finding text for `pose.t` still says T pose (asked of RETARGET3).
- Not built: UI for the Phase 33 to 35 options; none of the four surface files was marked implemented in the installed engine when polling ended. Hull lines use the ok token and sit under bones at rest.

## v0.11.0 · DEFORM4 (workspace/deform: glsl.ts, chain.ts, mesh.ts, pack.ts, index.ts)

- Pack fetch is binary (`/api/engine/preview_pack`, `parsePack`), with the JSON command as the fallback on 404 or 405 or a server error; other 4xx throw. Michelle 60,715 vertices: JSON 45.2 MB in 1.72 s, binary 33.9 MB in 0.95 s; 16,340 vertices 11.4 MB to 8.6 MB. First prepare at 60k 1.64 s, a changed iteration count 1.95 s.
- Morph pass P0 before skinning (3 outputs: position, normal, offset, array textures, top 32 morphs by weight), so skin, delta mush, heat and resolve read morphed data. Parity against `deform.evaluate` with `morph_weights` on Michelle with three synthetic morphs and the left arm at z90: lbs 3.7e-7, dqs 8.4e-7, delta mush 3.9e-7 of the diagonal (morph effect 0.023). RobotExpressive has no skinned mesh with morphs, so a scratch GLB was used.
- DQ pivot: `pivotOrder` sorts at build time, attributes `aDqIdx` and `aDqWgt`, slot 0 is the pivot, flip iff dot below 0 in f32; Michelle hand z180 + shoulder y270 2.25e-4, 2 vertices over 1e-4, both in the engine's 59 near ties; other poses on Michelle and Xbot 3e-7 to 1.2e-6.
- 60k frame time on SwiftShader (median ms, draw plus chain): lbs 298, dqs 295, delta mush 424, lbs+heat 530, dqs+heat 490, delta mush+heat 658; 16k: 148, 171, 259, 186, 154, 231.
- Stretch map at rest, max |heat| 4.9e-5 (lbs), 5.6e-5 (dqs), 7.8e-5 (delta mush) on Michelle; Xbot 3e-6 to 5e-6. The display reads the weld rep, so the 1,980 seam groups spread 0; the raw per-vertex texture differs inside 121 welded duplicates when posed, which is not shown. Posed against an independent stretch from engine positions: max diff 7.9e-5 (lbs), 1.6e-4 (dqs), 1.4e-4 (delta mush).
- No float path: `getExtension('EXT_color_buffer_float')` forced to null in a scratch script; the Skin tab shows the existing note and the stretch map button is off (`/home/claude/scratch/deform4/nofloat.png`).
- Kept: LBS patched against unpatched 0.00000 on three poses; 199 toggles with 0 links; Xbot parity within 1.5e-6 of the diagonal.
- The viewport delta mush render keeps the rest normal when morphs are active; engine delta mush normals use the morphed ones.

## v0.11.0 · WINDOW4
- Retarget panel: Animal contact, Ground speed (Default sends nothing, Auto, Value), Hands (Reach) with blend, Orient warp (yaw, blend, spine), Pelvis limit (vertical, speed, stretch, release). Every key is sent only when changed and listed in the catalogue; the option block scrolls inside a fixed panel (32 units, capped to the window). The status is seven reserved lines: per-leg slide for four legs, stances, ground speed, hand goal error (worst frame, FK to IK), pelvis drop with stretch percent and frames, released frames, orient warp applied and limited frames.
- Export pane: Pose applies to (Move the mesh, Keep the mesh) and Armpit repair (Automatic, Smooth weights, Delta mush, Helper joint, Off, dimmed with Keep the mesh); a four row reserved card shows the chosen method with passes, volume per side before to after, edge range, flipped faces, or the bind difference for Keep the mesh. Findings show the optional `detail` after the fix text.
- Controls limb pane: block with Drag (FABRIK), Cone, Twist limit (empty is Auto, single number only; a per joint list shows its first value), Up direction, Up vector, Up object, Up object end, Up axis. Choosing Object or Object rotation sends a default object with the mode because the engine refuses the mode alone. Drag is dimmed unless the limb is a spline tail, tentacle or neck. Fit coupling note shows all frames RMS, saturated and outlier frames (four reserved lines).
- Face shapes: Synthesise a tongue, Turn with the jaw (hybrid only, sent only when off), result card of ten slots (adds Neck, Turned, Seal, Plain). Cloth grids show the link count per row and the `vrm.state` grid warnings (engine text, four reserved lines).
- Weight tools: transfer file meshes come only from `weights.source_meshes` (First mesh removed); the select shows Choose a file first, Reading the file or No meshes read, marks not skinned meshes, preselects the first skinned one, and shows the engine refusal under it.
- Verified in Chromium (ports 8940 and 5940, 4x CPU throttle, zero console errors, no layout shift in any pane): retarget on Xbot, Michelle, Horse (Fox BVH as file source), Fox; export repose and reorient on Michelle, Xbot, Horse (Godot); all four axilla modes sent; limb pane on Horse tail, Fox, Xbot, Michelle; Fit coupling refusal on Horse then a fit on the walk clip; face hybrid with tongue and jaw rotation on Michelle (Turned 21, Seal 6.05 mm against Plain 10.22 mm, Neck 143) and Xbot with rotation off; manual mouth placement on Michelle (three landmark.set then landmarks with min_confidence 0); Move weights chip removal; Template reset (Quadruped to Humanoid after the next document); grid warning on Michelle skirt.
- Not verified: multi mesh AI candidate rows (the AI models cannot run here, no candidate with more_weights available). Engine notes: the grid warning text names a command (spring.grid.fit); Fox pelvis drop reads 3000 mm because Fox is in centimetres; `export.check` findings carry no `detail` yet.

## v0.11.0 · I18N

- Added 71 plain strings and 17 count groups (`tn`) to all 27 parent tables (`./formrig i18n check` reports 454/454 everywhere, placeholders match, typecheck clean, no U+2014 or emoji in the tables). es-MX and fr-CA untouched.
- Sources: the checker list (55 keys, its output shows only five per table, so the full list came from a read-only scratch script) plus strings the checker cannot see (`data-t`, option arrays, aria-labels, label records in limb-pane, export types, retarget types, face pane), found from `git diff 14ef519` and the WINDOW3 and WINDOW4 lists. First mesh is gone from the source and was skipped. Axis letters X, Y, Z and FABRIK stay as they are (no table entry); Up vector X, Y and Z are translated.
- Plural forms follow the v0.10.0 rules. Two keys for en-like and es, fr, it, pt languages; one text for both keys in ja, ko, zh-CN, zh-TW, id, th, vi, hi; `#few` and `#many` for ru, uk, pl; `#few` and `#other` for cs and sr-Latn; all six categories for ar. Skipped and waiting use an invariant label with the count in ru, uk, pl, cs and sr-Latn; ar uses an invariant label for rows copied, vertices changed, skin on meshes, frames released, limited, saturated and outlier as well.
- Known: the key Drag already existed (spring drag, translated as resistance in several tables) and is shared with the new limb Drag; native review is advised for that word, and for ar, hi, th.
- The limb pane label is now the key Tip drag (dragging the tip of a tail or tentacle chain with FABRIK), added to all 27 parent tables; the clash with spring Drag is gone.

## v0.12.0 · LAYERS (workspace/deform glsl.ts chain.ts mesh.ts pack.ts index.ts store.ts, viewport.ts)
- Method `blended` added to `DeformMethod`. Still one patched material: the mask is selected by the `uDqMask` uniform (0 or 1) and the per vertex `aDqMask` attribute; masked result `mix(linear, dq, aDqMask*(1 - dfScaled))`, mask off keeps the v0.11.0 expression. Chain pass A gets `uUseMask` and `tMask`. The mask comes from `dq.get` (`fetchMask`), `DeformPreview.refreshMasks()` and `setMask()`, `viewport.refreshBlendMask()`; store reports `maskPainted`. Toggles change uniforms or textures only.
- Measured: chain vs `deform.evaluate` blended at most 5.9e-7 of the bbox diagonal over 3 poses including the 179 and 181 flip, masks zeros, ones, partial, 0 vertices over 1e-4; chain blended equals chain lbs and dqs exactly at mask 0 and 1; material pixel maxdiff 0.00000 for those, patched lbs vs unpatched 0.00000; vs engine mesh at most 1 pixel over 2/255. 200 toggles with blended in the cycle link 0 programs (13 before and after, geometries 7, textures 61).
- Known: the window DQS has a scaled flag the engine lacks, so a gap for non rigid bones remains. The pane select in `deform-pane.ts` has no `blended` option yet (WINDOW5). Michelle was not run through the window parity script. Removed code: none.
- Follow up: the stale `dq.get` after a model swap came from `attach` refreshing masks while the old meshes were still listed. The refresh now runs from `viewport.swap` after the old model is released; `DeformPreview` keeps a generation counter bumped on attach and release, `refreshMasks` queries only the meshes live at its start and drops its report if the generation changed. Typecheck clean.

## v0.12.0 · WINDOW5 (workspace/skin layers weights files, gof received card, units, convert name table, lipsync, deform-pane)
- Received edits card in the Export tab under Send: built once, seven fixed rows, status badge, From select for several returns, Take changed shapes, Review again, Apply edits (Apply by transfer when not lined up), Ignore, 3 line note. Fed by `GET /api/gof` returns and a second SSE stream on `/api/events` (`gof.return` refreshes, toast with Review reveals the Export tab). `.frgreturn` paths from the shell go to `/api/gof/return/open`. Michelle 10 rows edited: inspect, apply, ignore at 4x throttle, no layout shift, no console errors.
- Layers panel in paint mode: channel control Weights, Layer mask, Blend mask; fixed height list with active dot and eye; add, rename, duplicate, delete, move, merge down, flatten, opacity, mask tools. The reply `layers` is absorbed inside the call so the list never shows stale state. Layer mask values cannot be read, so no mask overlay and no brush preview in that channel. Blend mask is shown by feeding `dq.get` values to the weight surface; the preview toggle drives `deformStore` method `blended` and restores the previous method.
- Weight files block: export formrig or glTF, import formrig, Maya XML, Maya JSON with match by index, position, UV, joint matching, unknown joint policy, target and layers; reserved result card. Browser mode takes a typed path because `/api/files/store` refuses json and xml. Xbot: 12,473 matched by auto, index, position and UV; new layer import brought 1 layer.
- Document units card in Check (`doc.units`, read after write), Find from the model size. Receives `unit_scale` and `units_source`. Armpit gains `fit`. Rig found card shows the name table status (dash until `rig.detect` returns `status`). Rhubarb shows installed and ready. AI install error text clamped to 3 lines with hover title. `cc5` added to convert labels and targets.
- Known: `deform/pack.ts` (not in scope) calls `dq.get` for a stale mesh index right after a model swap, one logged engine error. `cc5` is not yet in the `rig.convert` target enum. Removed code: none.
- Follow up: Layer mask channel now shows `layers.get` values through the weight surface (1 unmasked red, 0 masked blue), refreshed after layer changes and strokes. Browser mode weight import: Choose opens the file picker and posts to `/api/files/store?kind=weights` (`storeFile` kind `weights`), typed path kept. Name table reads `status` (Michelle: checked against the vendor). Rhubarb `ready` is derived from the add-on status message `ready` when no `ready` field exists. Michelle after Xbot swap: zero console errors. Michelle at 4x: layers, mask overlay, blend, Choose and import 16,340 matched, armpit Fit weights on Unreal with A pose (3 passes, flipped 0), no layout shift. Not run live: Rhubarb installed (not installed here, needs a download), AI install error clamp (CSS only). Removed code: none.

## v0.12.0 · I18N

- Added about 140 plain strings and 6 count pairs (`tn`) to all 27 parent tables; `./formrig i18n check` reports 506/506 everywhere, typecheck is clean, no U+2014 or emoji in the tables. es-MX and fr-CA untouched.
- Sources: the checker list (50 keys) plus strings it cannot see: `data-t` and label records in layers-panel, weight-files, received-card, units, the status labels passed to `status.working` and `layerCall`/`run` (translated through `t(label)` in the status bar), option arrays, `MATCH_LABEL`, `STATUS_LABEL`, `SOURCE`, `MODE_LABEL`, the name table and Rhubarb strings. Keys a table already had were skipped (Rename, Duplicate, Delete, Opacity, Layer, Blend, Position, Format, File, Metres and others).
- Plurals follow the v0.10.0 and v0.11.0 rules (ru, uk, pl `#few` and `#many`; cs, sr-Latn `#few` and `#other`; ar all categories with an invariant label and count; east Asian, id, th, vi, hi one text). Pairs: layer, vertex covered, row, row applied, row has more influences, row was also changed.
- Terms: Layers uses each table's own Layer word (de uses Ebene, since the table's Layer is Lage, a cloth term); Weights, Mask and Blend mask follow the tables' Weight and Blend. Phrases that precede a runtime value (Edits came back from, The model size suggests) end in a colon or a preposition so the app name or unit can follow in any word order; another app is the genitive form in ru, uk, pl, cs, sr-Latn.
- Known: native review advised for ar, hi, th and for the word Over (blend mode) in all tables.
- Follow up: added the QA key "No weights painted on this layer yet" to all 27 parent tables (507/507).

## v0.12.0 · QA (workspace/skin/layers-panel.ts)

- Layers status line: a layer that has a mask and no weights now reads "No weights painted on this layer yet" instead of "0 vertices covered" (new English key, needs a row in each table from I18N). Window sweep on ports 8960 and 5960: Xbot, Michelle, Horse, Fox, six tabs each, 4x CPU throttle, no layout shift, zero console errors; dark and light; Layers (add twice, mask stroke, blend stroke, preview, flatten), weight export, units set to cm, Received edits with a simulated Unity return (10 rows edited, Review, Apply, undo) all work. Cosmetic: the Received edits "Vertices matched" value is cut with an ellipsis at the panel width.

## v0.13.0 · WINDOW6

- Add-on dialog: one row per licence part (name, SPDX chip, scope, link) in a scroll area, built by `paintParts` in the new `face/licence-parts.ts`; the single Licence row hides when parts exist. Fed by `license_parts` (face and lipsync add-on readers, Rhubarb, MediaPipe, USD) and, for models, by `GET /api/models/{id}/consent` read inside `AiController.install` (parts and `source_builds`). The dialog is 520 wide. MediaPipe installed by v0.12.0 shows the server note in a reserved block at the end of the Face tab.
- Models: new Recipes block (list of five, detail with install line and Copy button, source builds, licence parts, notes) from `GET /api/models/recipes`; Make-It-Animatable appears there, not as built in. New `copy` icon.
- Layers: mode select Over, Add, Replace influences (Add and Replace need `layers.signed` in the catalogue). The three mode extras share one grid cell, so the panel height is the tallest of them and switching mode only toggles visibility. Add: signed amount -1..1, joint, readout of the signed values on the selection from `layers.get` with `joint` and `vertices`, Set and Add on selection through `layers.signed`. Replace: checkbox list of joints, count, Clear; `layers.set` with `influences`; an optimistic `pending` set stops the checkbox flipping back while the call runs. Merge down is disabled for a non Over pair and Apply mask for Replace, with the engine's reason as title. Layer row meta has a fixed width so a mode word does not move the row.
- Weight files: Maya XML and Maya JSON in Export (extensions .xml and .json, Decimals blank for exact, Skip weights below); Layers select disabled for Maya. `PathKind` gains `mayaxml` and `mayajson`. Import already offered both.
- Received edits: value cells are two line clamped with wrap anywhere and a reserved two line row height, full text in the title; fixes the cut `12,473 of 12,473 · by vertex number` and long joint names. New line for `rows.twins_following`.
- Strings are English keys through `t()`; `ui/i18n/en.ts` does not exist in this tree, so the new keys are listed in the report for the parent.
- Measured at 4x throttle on 8940 and 5940, Xbot and Michelle: zero console errors; zero layout shift after load except the inner row move when a layer is added above Base (0.0002); Maya XML and JSON export then auto import 12,473 vertices matched. Removed code: none.

## Home page at the family layout

- `shell/home.ts` follows the family home: resizable and hideable side panel (`formrig.homeNav`, `formrig.homeNavHidden`), Open rig group (replaces the foot Back to Workspace button, same action), Agents group, Local only (shown while the pref is on), Preferences, About and the version in the foot; head actions Open project and New rig; hero primary is Import character with Use your agent beside it. Agents runs `app.agents` when registered, else opens Preferences at Plugins.
- Drops on the home page import the file: the home sits outside `.cv-app`, so the app drop handler never saw them although the hero text promised it.
- `shell/home-files.ts`: a skeleton card holds the place until the engine answers, then an empty card; Delete or Backspace on a Recent card removes it and moves focus to its neighbour. Cards and tiles use the family card pattern (16:9 preview, lift on hover).
- 46 home strings added to the 27 full tables; the regional es-MX and fr-CA deltas are left as they are. Removed code: the foot Back to Workspace button.

## 2026-11-25 · the test harness

- refers-to: vitest.config.ts (new); tests/unit/version.test.ts (new); package.json :: scripts.test, devDependencies; ../setup/test, ../setup/test.bat (new); ../docs/TESTING.md (new)
- **Asked for by the owner.** Tests are run by `./formrig test`; `docs/TESTING.md` says what a test must do. The layout and config are the family's, taken from formmorpheus.
- **Runner.** vitest 5.0.5 with happy-dom 21.0.4, both MIT, development only, never shipped. `vitest.config.ts` stands alone (it does not load `vite.config.ts`, so no dev server and no proxy), and `npm test` is `vitest run`, which listens on nothing. Tests import through the `@src` alias; a test that reads a repository file builds the path with `node:path` from `fileURLToPath(import.meta.url)`, never `new URL(x, import.meta.url)`.
- **Version sites.** `tests/unit/version.test.ts` reads `src/version.ts` and holds equal to it: `package.json` and both lock fields, `backend/app/__init__.py`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and its lock entry `formrig`, `native/Cargo.toml` `[workspace.package]` and every `frg-*` entry of `native/Cargo.lock`, the `CHANGELOG.md` head and the README badge. The adapter manifests carry their own protocol versions, not the app's, and are left out.
- **The lock file** was written with `--legacy-peer-deps`, as in formmorpheus; `npm ci` from it was run in an empty folder and installs cleanly, and `npm audit` finds nothing.
- **Type check.** `tsconfig.json` still includes `src` only, so `tsc --noEmit` does not read the tests.

## v0.13.2 · the Tauri CLI is a dev dependency

- `@tauri-apps/cli` 2.12.5 (exact pin, Apache-2.0 OR MIT, build only, the same 2.12.5 as the `tauri` crate in `src-tauri/Cargo.lock`) is in `devDependencies`. `setup/desktop_build` and `desktop_build.bat` call `frontend/node_modules/.bin/tauri`, and `install_desktop` runs `npm install` expecting it, but the package was never listed, so `./formrig desktop build` stopped on a clean checkout ("the Tauri CLI did not install" on Windows, "No such file or directory" elsewhere). That is how formcompiler's first build of 0.13.2 failed on all four platforms (2026-11-23).

## v0.14.4 · the call to action fill

- `--cta` is the accent mixed 70% with black and `--cta-hover` 66%, made with `color-mix` in `styles/tokens.css`, and `--text-on-cta` is white. They are derived from the accent so a custom accent carries through, as the existing ramp does; the tokens had no darker accent step to reuse. The 28 profiles in `ui/themes.ts` do not set the accent, so that file is unchanged.
- History: `--text-on-cta` was undeclared before 0.14.2 (white at 2.80:1), black on the accent in 0.14.2 and 0.14.3 (7.49:1), and is white on the darker fill from 0.14.4 by the owner's choice.
- These buttons have no pressed state. `public/splash.html` uses the accent only for its loading bar and is unchanged. Only the rules that use `--text-on-cta` in `styles/workspace.css` point at the new fill; focus rings, links, sliders and selection keep the accent.
- Translations: a new English interface string needs an entry in every full table under `ui/i18n/` in the same change; `./formrig i18n check` is its own CI step.

## unreleased · third-party notices in Preferences

- `ui/notices.ts` (new) builds a closed `<details>` "Third-party notices" once; Preferences, General ends with an "About FormRig" group holding it. The first opening fetches `/api/notices` (about 1.1 MB, so not with the dialog) and sets the text in place; a failure says so in the same box and the next opening asks again. The box is 320 px high from the start and scrolls inside itself, so the text arriving moves nothing. Styles `.cv-notices` and `.cv-notices-text` in `styles/dialogs.css` use tokens.
- The two new strings are translated in every full table; "Loading..." reuses the existing "Loading" key. The About dialog in `app.ts` is unchanged.
- Removed code: none.

## v0.15.0 · menus under the bar (FORM-MENU-OVERLAP-FIX 1.2.0)

- refers-to: src/ui/menu.ts :: `MENU_SHARE`, `MENU_PAD`, `menuCap` (top of file), `PopupMenu.floor`, `PopupMenu.openUnder` (new), `PopupMenu.openBeside`, `MenuBar.open`
- kind: removed-code, rationale
- logged: v0.15.0 · 2026-11-30

Cause: `MenuBar.open` placed bar dropdowns with `openAt`, the routine meant for a point. When a menu did not fit below its point, `openAt` put it above the point and clamped it to 4 px from the window top, so a menu longer than the room under the bar covered the bar. The stylesheet cap `calc(100vh - 8px)` is taller than that room. `openBeside` clamped submenus to the window top in the same way.

Fix: `openUnder(x, y)` keeps the top at `y` (bar bottom plus 4), sets `floor = y`, and sets the inline `max-height` to `menuCap(y)` (the smaller of 75% of `innerHeight` and `innerHeight - y - 4`) while the panel is `visibility: hidden`, before it is measured. `openBeside` reads the floor of its root menu, takes the same cap before measuring and never places a submenu above the floor. The bar closes its menu on `resize`, so a stale cap is never seen.

```ts
    b.menu.openAt(r.left, r.bottom + 4);
```

```ts
    this.panel.scrollTop = 0;
    const w = this.panel.offsetWidth, h = this.panel.offsetHeight, pad = 4;
    const right = row.right - 2, left = row.left - w + 2;
    const x = right + w <= window.innerWidth - pad ? right : Math.max(pad, left);
    const y = Math.max(pad, Math.min(row.top - pad, window.innerHeight - h - pad));
```

## v0.15.0 · the more-below hint

- refers-to: src/ui/menu.ts :: `PopupMenu` constructor, `list`, `setItems`, `items`, `showSub`, `openUnder`, `openBeside`, `showMore` (new); src/styles/shell.css :: `.cv-menu-list`, `.cv-menu-more`, `@property --menu-more` (after `.cv-menu-sep`)
- kind: removed-code, rationale
- logged: v0.15.0 · 2026-11-30

The panel is now a card that does not scroll, holding `.cv-menu-list` (the rows, which scroll) and `.cv-menu-more` (the pill). The mask goes on the list, so the rows fade into the card's own glass; a gradient over the rows would show as a band on the glass, and a mask on the card would fade its border and shadow too. `max-height` stays on the panel. Rows, `items()`, `subTop` and every scroll reset use the list. Nothing outside `ui/menu.ts` reads the panel's children or `scrollTop` (searched `src` and `tests`).

`showMore(true)` runs while the panel is still `visibility: hidden`, with `no-fade` set across a style read, so a long menu paints its first frame with the hint already in place and never fades it in. The list's `scroll` calls `showMore()`: the transition of the state being entered runs, 160 ms out at the last row and 490 ms back in. `scroll-padding-block-end` keeps a row focused with the arrow keys out of the fade. Glass tokens `--glass-bg` and `--glass-border` are the ones the card uses.

```ts
    this.panel = el<HTMLElement>('<div class="cv-menu" role="menu" hidden></div>');
    this.panel.addEventListener('scroll', () => { if (this.panel.scrollTop !== this.subTop) this.closeSub(); }, { passive: true });
    this.panel.replaceChildren();
    this.panel.appendChild(sep);
    this.panel.appendChild(node);
  items(): HTMLButtonElement[] { return Array.from(this.panel.children).filter((n): n is HTMLButtonElement => n instanceof HTMLButtonElement && !n.disabled); }
    this.subTop = this.panel.scrollTop;
    this.panel.scrollTop = 0;
```

## v0.15.0 · menus opened at a point

- refers-to: src/ui/menu.ts :: `barFloor` (top of file), `PopupMenu.openAt`
- kind: removed-code, rationale
- logged: v0.15.0 · 2026-11-30

`openAt` is the point-anchored routine (right-click and other menus made with `new PopupMenu(commands, null, true)`). It still opens at the pointer, below and right of it or flipped above or left, and gains three things: its floor is `barFloor()` (the bottom of `.cv-menubar` plus 4, or 4 when the bar is not drawn, as with the macOS system menu, where `r.height` is 0), the cap `menuCap(floor)` is set before measuring, and the hint is in place before it paints. Its submenus take the floor and the cap through `root().floor` in `openBeside`. A search of `src` for `openAt(`, `contextmenu`, `ContextMenu`, `place(` and `popover` found no caller of `openAt` after the bar moved to `openUnder`, and no other right-click menu: the `contextmenu` listener in `ui/settings.ts` toggles a favourite theme and opens nothing; `ui/dropdown.ts`, the retarget popover and the dock menu are anchored to a button, not a point, and are left as they are.

```ts
    this.panel.scrollTop = 0;
    const top = Math.max(4, Math.min(fitsBelow ? y : y - h, window.innerHeight - h - 4));
```

## v0.16.0 · shared dock 2.3.0

- refers-to: src/dock/ (whole folder), backend/app/routers/terminal.py :: `CONTRACT`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

`src/dock/` is the family's module 2.3.0, copied whole with its `MANIFEST.json` (`./formrig agents sync --check` holds every file to its hash). New in it: Grok in `agents.ts`, the adapter's optional `install(kind, { cols, rows })` with an Install button in More agents and in Claude Code's not-installed note, and Claude Code as the tab the dock opens on when it is installed. The engine's `GET /api/dock` reports contract 2.3.0. The module's sentences stay English in FormRig, as before: the adapter's `t()` looks the English up in the app's tables, which hold only the few that the rest of the window also uses.

## v0.16.0 · Install buttons and Install commands

- refers-to: src/dock-adapter.ts :: `install`, src/app.ts :: `view.install_*`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

The adapter's `install(kind, { cols, rows })` posts to `/api/agents/install` and returns the tab record, so the dock module shows its Install buttons (More agents rows and Claude Code's not-installed note) and opens the program when the install tab ends. The command palette has "Install Claude Code", "Install Codex", "Install Cursor", "Install Antigravity" and "Install Grok" (`view.install_*`, window commands like `view.claude_code`), each calling `dock.install(kind)`, which opens the dock when it is closed. They stay out of the View menu, which already lists the dock's three entries. The five labels are in every full language table.

## v0.16.0 · the AppImage's menu entry notice and switch

- refers-to: src/shell/desktop-entry.ts, src/ui/settings.ts (General > Startup), src/app.ts :: `startDesktopEntry`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

After the window is revealed, `startDesktopEntry()` asks the shell for `desktop_entry_status`; when the outcome is `added` (the first start of an AppImage, or the first after the entry was turned back on) it shows one notice through the app's own `toast` with a Remove button that calls `desktop_entry_set(false)`. The notice names Preferences, FormRig's word for its settings. Preferences > General > Startup has the switch "Add to the applications menu (AppImage)", hidden unless the shell says the app is an AppImage; the switch and the notice share the last status, so Remove also turns the switch off. Outside Tauri none of this runs.

## v0.16.0 · 26 themes, FORM-DARK and the FormRig accent

- refers-to: src/ui/themes.ts :: `THEMES`, `MENU_THEMES`, `menuThemes`, `DEFAULT_THEME`, `DEFAULT_ACCENT`, `accentInk`, `applyTheme`; src/ui/settings.ts (Interface > Theme); index.html (the pre-paint script); src/styles/tokens.css :: `--accent-contrast`, `:root.theme-oled`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

The family set adds FORM-DARK (FormPortal's AMOLED theme under that name) and AMOLED Black to `THEMES`, both marked `oled`. The picker (swatch grid and the light and dark theme lists) offers exactly the 26 in `MENU_THEMES`: FormRig's 13 own themes (90s, Duck, the four Pro themes, Classic, Solarized Dark, Adwaita Light and Dark, Breeze Dark, Soft Light and Dark) and 13 of the family set, FORM-DARK and AMOLED Black included; 9 of the 26 are light. Deep Ocean, Rose Noir, Terminal Green and High Contrast, family dark themes at the end of the old list, leave the picker but stay in `THEMES`, so a saved one still applies and still shows in the picker for that person (`menuThemes` keeps the saved theme and the saved light and dark choices). `themeSwatchesHtml` still lists every theme; nothing in the window uses it.

New people get FORM-DARK and FormRig's catalogue hue `#de72ba` (`design/app-hues.json` in formportal). A saved choice is read exactly as before: `APPEARANCE` stays 3 and nothing is migrated, so only people with nothing saved see the new defaults. The Light and Dark choices used by Match system appearance keep their defaults (Light, Studio Dark).

AMOLED Black is true black: its `--bg-tertiary` is `#000000` too, and `:root.theme-oled` (set by `applyTheme` and before first paint) makes every derived surface black (`--surface-0` to `--surface-2`, `--surface-raised`, `--group-head`, `--line-0`, `--glass-bg`); borders give the edges. FORM-DARK shares the class and keeps its own `#141414` fields.

Text on the accent: `accentInk()` picks black or white by contrast and `applyTheme` writes it to `--accent-contrast` (the app already uses `--accent-ink` for accent-coloured text), used by primary buttons and the active Preferences tab, the dock's Install buttons included. `--text-on-cta` is set the same way for the darkened accent of the workspace call-to-action buttons. The pre-paint script in `index.html` knows the two new themes, sets both variables and the `theme-oled` class before the first frame, and uses the new defaults.

## v0.16.0 · the interface size, engine

- refers-to: src/ui/ui-scale.ts (the family file), src/main.ts :: `bootScale()`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

`ui/ui-scale.ts` is the family's file, unchanged. `bootScale()` is the first statement `main.ts` runs, before the language and the app start, while `#app` is still hidden. In the desktop window it does nothing (the shell zooms the page as it loads); in a browser tab it sets CSS `zoom` on the root from `formai.uiScale`.

## v0.16.0 · the interface size, Preferences and View

- refers-to: src/ui/settings.ts (Interface > Interface size, Reset All Preferences), src/shell/window-commands.ts :: `view.zoom_in`, `view.zoom_out`, `view.zoom_reset`, src/shell/menus.ts (View)
- kind: rationale
- logged: v0.16.0 · 2026-12-11

Preferences > Interface > Interface size has the presets 75, 90, 100, 110, 125 and 150% and a custom value from 50 to 200% side by side, both always shown so nothing moves when Custom is picked; they follow `UI_SCALE_EVENT`, so a change from the keys shows there too, and ask the shell for the kept value when Preferences is built. Reset All Preferences sets the size back to 100% before it reloads. View has Zoom In, Zoom Out and Actual Size as window commands (palette, menus, native menu and shortcut list) on Ctrl or Cmd with `=` (and Shift `=` for `+`), `-` and `0`; no FormRig command used these keys, and the viewport zooms with the wheel only, so none were taken. The five new labels are in every full language table.

## v0.16.0 · Home side panel header and About

- refers-to: src/shell/home.ts (`cv-home-brand`), src/app.ts :: `AboutDialog`
- kind: rationale
- logged: v0.16.0 · 2026-12-11

The Home side panel already had FormDeck's header layout (`fd-home-brand`: the mark at 26 px, the app name, a muted byline); its byline now reads "by nodemode.ai" like FormDeck's, beside FormRig's own mark from `ui/brand.ts`. About already showed "Version" with `VERSION` from `src/version.ts`, so it is unchanged.

## v0.17.0 · Send to and FormPortal's apps folder

- refers-to: src/workspace/gof/types.ts :: `readState` (`installed`), src/workspace/gof/send-pane.ts :: `paint`
- kind: rationale
- logged: v0.17.0 · 2026-12-15

`GET /api/gof` now says whether FormCraft, FormFabric and FormSurface are installed through FormPortal (read with the engine's `formportal_paths.py`, so a custom apps folder counts). When a target is neither running nor installed, the second line of the send pane names that instead of only "not running". The new line goes through `t()` like the others; see the note on translations below.

## v0.17.0 · Providers and the Assistant

- refers-to: src/engine/providers.ts, src/ui/providers-prefs.ts :: `providersSection`, src/ui/assistant.ts :: `mountAssistant`, src/ui/settings.ts (Providers), src/app.ts :: `assistantTab`, `app.assistant`, src/dock-adapter.ts :: `DockHost.ownTabs`, src/shell/menus.ts (Window), src/styles/assistant.css
- kind: rationale
- logged: v0.17.0 · 2026-12-15

Preferences gains a Providers section: the Assistant switch (off by default), the active provider, its name (own providers only), address (editable for Ollama, LM Studio and your own; fixed for the hosted presets), model with List models, key (password field, Save key and Clear; the note shows only the last four characters and where it is sent) and Add or Remove your own provider. Every change is a `PUT /api/providers`; the rows are patched in place (`setValue`, `setText`, `setHidden`), the provider list is rebuilt only when its ids or names change. Preferences reloads the view each time it opens.

The Assistant is an app tab of the shared dock (`own` tabs, so the hash-locked dock module is unchanged) and Window, Assistant (`app.assistant`) opens it. Its tools are the window's own commands: every command in the menus (flattened, submenus named "Menu, Submenu") plus the engine's catalogue commands without required inputs, minus Exit, the palette, Preferences, the terminal and the Assistant itself; a tool name is the command id with `.` written as `_`. The window runs each call through `commands.run`, so a blocked command answers "is not possible now" and nothing else happens; at most 12 rounds per question.

New text from this sprint (Providers, the Assistant, the Termux and Ollama tabs, the Android notes and the save-to-device notice, the titlebar setting, the new Install commands and the Send to line) goes through `t()`, with `{name}`-style placeholders filled after translation. All 27 parent tables gained 79 keys plus the plural forms of the Ollama model count, appended before the closing brace; es-MX and fr-CA inherit. Keys that reach `t()` through variables and are not seen by `i18n check`: the command labels (Assistant, Install Grok Build, Install OpenCode, Install Ollama, the desktop titlebar command), the Android blocked reason, the Providers section and group names, the titlebar note, and the setup steps and notes that the shared `Termux.kt` returns (the Termux tab passes each through `t()`). The model list count in Preferences is phrased count-neutral in the Slavic tables and Arabic; the Ollama count uses `tn()`. `./formrig i18n check` reports 594/594 for every parent table.

## v0.17.0 · the titlebar and menus by platform

- refers-to: index.html (the second boot script), src/ui/caption-buttons.ts, src/shell/titlebar.ts, src/shell/titlebar-mode.ts, src/shell/window-commands.ts :: `app.desktop_titlebar`, src/shell/menus.ts (View), src/ui/native-menu.ts :: `wantsNativeMenus`, src/ui/settings.ts (Workspace, Window), src/styles/shell.css
- kind: rationale
- logged: v0.17.0 · 2026-12-15

The window's mode is decided before the first paint by a boot script in `index.html` from `window.__FORMRIG_TITLEBAR` (set by the shell) and the platform: Android (`data-platform`, `data-form`), macOS (`has-native-menus has-overlay-titlebar`: the in-window menu row is hidden, the traffic lights get their inset), Linux and Windows (`has-own-titlebar`, or `has-desktop-titlebar` when the Linux setting is on). In a plain browser none is set and the page is as before.

With `has-own-titlebar` the title row is FormRig's mark, the menu bar, the document title, the centred app name, the Preferences, theme and search buttons, then minimise, maximise or restore and close at the far right; empty title space drags the window and a double-click maximises or restores it, and eight edge strips (`.cv-edges`, hidden while maximised) start `startResizeDragging`. With `has-desktop-titlebar` the same row sits under the desktop's titlebar without the window buttons.

Removed: the "Custom title bar" and "Menus in window" settings and their commands `app.custom_title_bar` and `app.menus_in_window` (their `formrig.customTitleBar` and `formrig.menusInWindow` keys are no longer read), and the run-time `setDecorations` calls. On macOS the menus can no longer be moved into the window. In their place `app.desktop_titlebar`, "Use the Desktop's Titlebar (next start)", in View on Linux only and in Preferences, Workspace, Window everywhere (disabled off Linux), reads and writes the shell's setting through `titlebar_get` and `titlebar_set`.

## v0.17.0 · the window on Android

- refers-to: src/ui/android.ts, src/ui/termux.ts, src/ui/ollama-tab.ts, src/styles/android.css, src/app.ts (`ownTabs`, `ANDROID_LATER`, `mountAndroid`), src/shell/file-commands.ts :: `offerDevice`
- kind: rationale
- logged: v0.17.0 · 2026-12-15

The Android shell injects `window.__FORM_PLATFORM__ = {os: "android", form, keyboard}` before the page's scripts and again (with a `form-platform` event) when the window or its input devices change; the boot script and `mountAndroid` write `data-platform` and `data-form` on the root. Desktop mode (a window at least 1024 dp wide with a mouse or touchpad) is the desktop layout unchanged. Tablet is the same layout with a 48 px title row and touch-sized menu buttons, menu items, buttons and rail tools. Phone is one column: the tool rail becomes a row, the viewport sits above the inspector, and the document title, app name and Preferences button leave the title row. The whole menu row (File, Edit, View, Rig, Window, Help) shows on every form factor and scrolls sideways when it does not fit; nothing collapses into one button.

The Android dock has no terminal or program tabs (the engine lists none there): it has the Assistant (any provider, Ollama by any address), a Termux tab and an Ollama tab. The Termux tab asks the shell's shared `Termux.probe` which of Claude Code, Codex, OpenCode and Grok Build Termux has, shows a Start button for each one found and nothing that was not found, and shows the two setup steps (the "Run commands in Termux environment" permission, with a button that asks for it, and `allow-external-apps=true`) until both are in place; the list and the steps are patched in place. The Ollama tab checks the Ollama address from Providers, says how many models answer there, and can make Ollama the Assistant's provider. New Terminal, Claude Code and the Install commands say "Not available on Android" through the command list's blocked reason, so menus, the palette and the Assistant all see it. The dock's first-run tour does not open on Android.

Files: a file opened or shared from another app arrives as a full path in the data folder's Inbox (`window.__formrigOpen`) and goes through `files.openPath` like a file opened on a computer. Save As and every export land in FormRig's own storage (the Exports folder by default) and a notice offers "Save to device...", which hands the path to the shell's save sheet; the file in FormRig's storage is kept.

## v0.18.0 · the version test and the form3d crates

`native/Cargo.lock` now also lists the 11 crates FormRig takes from the form3d pack (`native/form3d.json`), and they keep the pack's crate version (0.17.1) while FormRig's own version moves. `tests/unit/version.test.ts` reads the record's `crates` and leaves those names out of the "every `frg-*` entry" rule; FormRig's own crates are still held equal to the app version. The pack's versions are pinned by the record's SHA-256, not by this test.

## v0.19.0 · the Motion library panel (workspace/motionlib)

- The panel is a popover opened by a toolbar button placed after the Retarget button (`[data-act="retarget"]`) by `mountMotionLib`, the same way the other workspace add-ons mount; the popover stacks on `--z-context` and colours come from tokens (`--bg-hover` for rows; `--hover-bg` does not exist). Icons are inline `currentColor` SVG in `icons.ts`.
- No flash: the panel's DOM is built once and `paint` only writes what changed (`setText`, `setClass`, `setDisabled`, and `patchList` keyed by clip name for the rows, so paging and filtering add and remove rows without rebuilding the rest). The popover has a fixed height from tokens, the add-on strip, filter row and status line have fixed heights, and the list scrolls inside its own box, so nothing moves when a page loads or a result text arrives. The category select's options are only rebuilt when the category list or the language changes. Retarget, idle, loop and the rows disable themselves while a command runs.
- Install goes through the existing add-on client (`lipsync/api`) and `askAddonLicence`, so the licence dialog, Local only handling and progress are the ones the other add-ons use; the panel shows the 82 MB size and the Rocketbox MIT licence before anything downloads.
- Clip names are shown as the pack gives them (they are data, not strings to translate). The 21 new interface strings were added by hand to all 27 parent tables. The category label for `run` is `Run cycles` because `Running` already exists in every table with another meaning (TS1117 on a duplicate key). The count reads `${t('Clips')} N` and not a plural form: plural forms would need the extra plural keys for ru, uk, pl, cs, sr and ar, and a label with a number beside it does not need them. The regional tables (es-MX, fr-CA) inherit from their parents.
- Checked: `tsc --noEmit` clean; `setup/i18n.py check` covers 603 of 603 keys in all 27 parent tables. The panel was not opened in a browser in this round; see TEST_PLAN.md.

## v0.20.0 · Face controls and Eye motion (workspace/face/rig)

- A section of the Face tab, mounted in its own host (`data-host="face-rig"`) between Face shapes and Lip sync, not a popover: it is a short list of settings that belongs with the other Face sections. It reads `face.rig.state` and `face.eyes.target` when a mesh appears and after every engine change, and is disabled with a one-line note ("No face controls on this character", "No eyes or lids to drive") when the character lacks them.
- No sliders for the 72 controls: Face shapes already lists every morph with a weight slider, and a slider drag would be one undo step per movement here because `face.rig.set` writes the document. The section applies a pose with Amount, Mirror and Replace as one step and resets, which is what the command does best.
- No flash: the DOM is built once, `paint` only writes changed values (`setText`, `setValue`, `setDisabled`, `setClass`), the two note lines and the status area have fixed heights, and the pose select's options are static (the 18 built-in poses). Values the person is typing are not overwritten (`setValue` skips the focused field).
- Strings: 27 new keys in all 27 parent tables (the 18 pose names, Face controls, Eye motion, Seed, Length (s), Blink every (s), Look away chance, Generate and the two notes); the pose names are looked up through `POSE_LABEL` so they are not `t('...')` literals and were added by hand. "Face rig" already names the joint setup pane, so this section is "Face controls". Seed keeps its English word in Czech, Danish, German, Greek, Hungarian, Indonesian, Norwegian, Dutch and Swedish, where it is the usual term in graphics tools.
- Blink every is the average time between blinks (default 4.2 s) and is turned into the generator's three blink times in proportion (1.8, 2.4 and 7.5 s at the default), because the generator's `blink_gap` is only the shortest gap.
- Checked: `tsc --noEmit` clean; `setup/i18n.py check` 607 of 607 in all 27 parent tables; the engine side was driven from Python (see the native log). The section was not opened in a browser in this round; see TEST_PLAN.md.

## v0.21.0 · Game export (workspace/export/game)

- A section at the end of the Export tab, mounted in its own host (`data-host="game-export"` added after the Send host in `export-pane.ts`), and not a new target in the profile list: the profile list drives `export.check` and `export.run` with an options model (axis, unit, pose bake) that does not apply to the game GLB, which has one fixed skeleton, one palette and a bind pose. It reads `anim.list` for the clip count and enables itself when `export.game.plan` and `export.game.run` are in the catalogue and a mesh is loaded.
- Options are Clips (none or all; choosing clips by name or index stays an agent argument), Frame rate (1 to 240, 30 by default, enabled only when clips are on), Morph targets, Keep pose and Textures. They are stored in `formrig.gameexport.options` and read back through `readOptions`, which clamps and falls back to defaults.
- Check runs `export.game.plan` (the build with the bytes dropped) and fills a four row readout: joints written of the character's joints, influences per vertex before and after as the file holds them, morph targets with the share of dense deltas stored, and size. The warnings of the report (missing humanoid joints, left out meshes, textures that are not PNG or JPEG) go in a note with a fixed height. Export goes through the new shell command `file.export_game` (`Files.exportGame`: the same save dialog, replace prompt, output list and device offer as `exportProfile`) and then shows the report of the written file.
- No flash: the DOM is built once, `paint` writes only changed values, the readout cells exist from the start with `-` as the empty value, the note and status areas have fixed heights, and the clip select keeps both options.
- Strings: 5 new keys in all 27 parent tables (Game export, Morph targets, Keep pose, All clips, and the command label Export for Games...); Joints, Influences, Size, Clips, Textures, Frame rate, None, Check, Export and `to` already existed. The command label and the `data-t` labels are not `t('...')` literals, so `setup/i18n.py check` does not cover them; they were checked by counting the keys in each table.
- Checked: `tsc --noEmit` clean; `setup/i18n.py check` 607 of 607 in all 27 parent tables; vitest 853 tests pass (no test was written). The section was not opened in a browser in this round; see TEST_PLAN.md.

## v0.22.0 · Panel layer and the Motion library panel (styles/tokens.css, workspace/motionlib, retarget.css)

- Cause of S-formrig-001 and S-formrig-002: the three anchored workspace panels (Motion library `.frg-ml`, Retarget `.frg-rt`, the pose Library `.frg-ws-lib`) sat on `--z-context` (2000), the layer of menus and dropdown lists, inside `#overlay-root`. A modal scrim is `--z-modal` (1000) in the same stacking context, so the add-on licence dialog opened under the panel, and a dropdown list (`.cv-dd-pop`, also 2000, created before the panel was appended) painted under it by DOM order. A new token `--z-panel: 700` (between `--z-temp` and `--z-companion`) is the layer of anchored panels: dialogs and their scrim cover them, lists and menus open above them. No raw number; the scale stays one list in `tokens.css`.
- S-formrig-006: the panel had a fixed height of up to 960 px with its top clamped at 4 px, so it covered the titlebar, the toolbar and its own anchor, and before install it showed an empty 530 px list. It now sizes to its content with `max-height` set to the room between the titlebar and the anchor (`--ml-room`), is positioned by `bottom` above the anchor (it grows upwards as rows arrive, never over the anchor), the list takes up to 12 rows and shrinks first, and the search, the count and the list are hidden only once the add-on is known to be absent (unknown state keeps them, so the first open does not jump).
- S-formrig-007: the category column had a fixed width but the seconds column after it did not, so the categories started at different x. The seconds column is now fixed and right aligned, the category left aligned.
- S-formrig-004: the status line showed `status || reason`; it now shows the status and, when not busy, the reason the Retarget button is disabled on the next line (duplicates dropped).
- S-formrig-005: Idle and Loop now pass the Name field as `name` (the engine already took it for both; only Retarget sent it).
- S-formrig-016: with Plant feet off the result read "Plants 2"; the contacts are detected on the source either way, so the line now says "Plant feet: Off" and keeps the foot slide measurement. Existing strings only.
- Checked in Chrome on Xvfb against the debug engine and the form3d 0.14.0 pack: the licence dialog's Accept button is the element at its own centre (elementFromPoint) and the panel is dimmed under the scrim; the Category list's top-left point is inside the list; screenshots in /home/claude/shots5/formrig.

## v0.22.0 · Motion commands in the palette (ui/command-palette.ts, workspace/motionlib/index.ts)

- Cause of S-formrig-018: the palette lists engine commands without required arguments (`app.ts` filters them), so `motion.library.retarget` and `motion.loop` (both need `clip`) were never there, and `motion.idle` is labelled "Procedural Idle", which the word "motion" did not match because the palette matched only the label and the menu path.
- The palette's wider match now also reads the command's `group` (the engine's `Motion`, `Face` and the rest), ranked below a label match as before, so "motion" finds Procedural Idle. Two window commands are added by the Motion library: `motion.library.open` ("Retarget from Motion Library...", opens the panel, where the clip is chosen) and `motion.loop.current` ("Loop Clip", loops the clip playing in the strip, enabled only when one is). New ids, no engine command renamed; the engine registry is unchanged and MCP sees the same 191 tools.
- Checked: "motion" lists Eye Motion, Motion Library, Motion Target, Eye Motion Target, Motion Library Record, Range of Motion Clip, Retarget from Motion Library, Loop Clip and Procedural Idle among the first 12.

## v0.22.0 · Export and Face sections follow the open character (workspace/motion/export-pane.ts, workspace/export/game, workspace/face/rig)

- Cause of S-formrig-008, S-formrig-011 and a stale Game export readout found while checking them: these controllers noticed a new document only when "has a mesh" flipped, so opening a second character over the first kept the VRM meta Name, the face control and eye motion fields, the face status line and the Game export readout of the first. Each now keys on the document's name from `doc.summary`: the VRM Name is set to the new document's name (a name typed for this document stays until another document opens), the face control and eye motion options return to their defaults with the status cleared, and the Game export readout is cleared.
- S-formrig-009: the Game export host moved from before VRM meta to the end of the Export tab, where the 0.21.0 changelog and the wiki put it.
- S-formrig-010: toggle rows read "Mirror [Mirror]"; the toggle (`.frg-ws-onoff`) now says On or Off (existing keys, label in `aria-label`) next to the row label. The face notes are one line with an ellipsis and no note padding, the eye motion status two lines (was two plus three), the Game export warnings two lines (was four); these are still fixed heights, so nothing jumps when a message arrives.

## v0.22.0 · Preferences sections translated, inspector tabs whole (ui/i18n, styles/workspace.css)

- Cause of S-formrig-015 (rail): `settings.ts` translates the section names through `t(name)` with a variable, so `setup/i18n.py check` never saw "Rigging Defaults", "File Handling" and "AI Models", and no table had them. Added to all 27 parent tables by hand (es-MX and fr-CA inherit).
- Tabs: the six inspector tabs shared 288 px with ellipsis, so long translations were cut ("Prü...", "Ske..."). The strip now wraps (`flex-wrap`, each tab one row high): English stays one row, German and other long languages get a second row with every name whole. The wrap depends only on the language and the inspector width, not on content arriving, so it is not a layout jump.

## v0.22.0 · Lip sync lane note (workspace/lipsync/lipsync.css)

- S-formrig-017: `.frg-lip-note` was a flex box, so a note wider than the lane (the lane is as wide as the scrubber) wrapped into a second line inside a 24 px box and was cut. It is now one line with an ellipsis, vertically centred by line height.
- S-formrig-014 (clip strip after an engine-side import) was not reproduced: with the window open, `file.import` of a GLB with two clips through `/api/engine/dispatch` refreshed the viewport and the clip list showed both clips (screenshot S-formrig-014.png). The strip shows "Rest pose" until a clip is chosen, which is how it behaves after a window import too.

## v0.23.0 · the family's window

- `ui/themes.ts`: the picker shows the family's 26 themes first, in the family's order, then FormRig's own under "More looks". `MENU_THEMES` and `menuThemes`, which hid themes from the picker, are gone. Added where missing, in the bundle and in the first-paint table of `index.html`. No saved id changes meaning.
- `app.ts` `firstRun`, `dock-tour.ts`, `dock-adapter.ts`: the dock's tour counts as seen when it starts, not when it ends. The shared module (`dock/`) is untouched. Home, a dialog or Android holds the tour back and leaves the flag unset. The closing button says Skip. Preferences, Workspace, Agents has "Show agent dock tour again".
- `shell/titlebar.ts`: the gear is the last button of the title row. `.cv-zoom`, which held only the gear, is gone with its grid column, and the phone layout hides the gear by `[data-prefs-open]`. Every opener of Preferences carries that attribute and `aria-expanded` follows the window.
- `shell/home.ts`: a double click on the seam goes back to 232 px; the seam takes focus and the arrow keys (8 px, with Shift 32), Home, End and Enter. The maker's name stands under the app's. About comes before Preferences at the foot.
- `ui/dropdown.ts`: every list in the window is the app's own. This replaces the v0.3.0 rule that rows use native selects (`data-native`) so that dropdown popups are not leaked: the popup is now in the page only while it is open, and so is its `pointerdown` listener, so a removed row leaves nothing behind. The attribute is still in the row templates and is ignored. The button follows the select's `hidden`; a list with nothing in it does not open; without a chosen entry the first one takes focus, so Escape and the arrows work.
- Window storage: the engine takes a new port at every start, so everything in localStorage was lost with it. `src-tauri/src/window_store.rs` keeps a copy; see that log.
- `public/splash.html`: FormVis's style block. The ground is #0a0a0a, the same as `reveal::BACKGROUND`, so the main window no longer opens on a slightly darker one; the bar was one flat orange (`#f97316`) and now runs through the mark's colours, blue, violet, pink and orange. The time stays 2.6 s.

## v0.23.1 · right-click and the browser's menu (ui/browser-menu.ts, main.ts, public/splash.html)

- `ui/browser-menu.ts` is the family's file, unchanged. The window is a web page, so a right-click anywhere opened the web view's own menu (Back, Refresh, Save as, Print). `hideBrowserMenu()` is the first statement `main.ts` runs. It listens on `document` in the bubble phase, so the app's own handlers (the theme cards in `ui/settings.ts`, the panel in `ui/menu.ts`) run first and are unchanged.
- The menu stays only where text is typed. The input types are listed because `closest("input")` alone would also keep it on sliders, checkboxes and colour swatches.
- The terminal keeps it: xterm moves its text box under the pointer, so the menu there is Cut, Copy, Paste.
- Android is skipped: a long press selects text there and no browser menu exists.
- `public/splash.html` runs none of the bundle, so it has its own line that cancels the event.

## v0.23.2 · the unsaved changes question waits for the save (shell/file-commands.ts, app.ts)

- `save`, `saveAs` and `saveTo` answer true only after `file.save` was accepted. A cancelled Save As dialog, a declined "Replace file" and a failed write answer false, and then nothing that would drop the document runs: New, Open, Import and closing the window all stop there. The toast of a failed save is unchanged.

## v0.23.2 · clip dialogs offer what the engine reads (pose/clipstrip.ts, retarget/controller.ts)

- The engine reads motion from FBX, BVH and AMC with its ASF (`MOTION_EXTENSIONS` in `frg-io`). The Import clip dialog, the Retarget file dialogs and `POST /api/files/store?kind=motion` also took GLB and glTF, which always ended in an error. They are off the lists; reading clips from glTF would be a feature.

## v0.23.2 · the window follows a file someone else opened (shell/file-commands.ts, app.ts)

- The session's path was set only by the window's own New, Open, Import and Save, so after another app opened a file in this window (`load_rig`, a second browser tab) Save still wrote to the project before it. `Files.changed` now takes every `engine.changed` event. For `file.new`, `file.open`, `file.import` and `file.save` it waits for the window's own running call, reads `doc.summary` and gives the session its path, dirty flag and name.
- An import the window made itself counts as saved, one from outside does not. The two are told apart by the summary the window's own call returned (`taken`): the same summary at the same path is the window's own.
- An event that arrives while the summary is read starts the reading again, so an edit made in that moment is never marked saved.

## v0.23.2 · the VRM form belongs to the open character (motion/export-pane.ts, export/controller.ts; native frg-io vrm.rs)

- The form was one set of values in localStorage for every document, read from the document only on the very first use, and Export sent all of it, so an imported VRM went out with the last person's author and licence. `take()` now fills the form from `vrm.state` whenever the document's own terms change (another file, undo, an agent). `vrm.state` gained `meta_stored`, because its `meta` always carries defaults and cannot say whether the document holds any.
- With own terms, `held` keeps what the form was filled with and Export sends only the fields that differ, null for an emptied one; nothing changed means no `vrm.meta.set` and no undo step. This also keeps an author with a comma in the name in one piece. Without own terms the form starts from `formrig.motion.vrmmeta` as before and is sent whole.
- A VRM 0.x import drops its terms (the engine says so), so its form starts from the strict defaults, not from the last used ones. What is typed over someone else's terms is not remembered for other documents; every other edit is, field by field. The key and its shape are unchanged.

## v0.23.2 · clips are chosen by their place in the list (pose/player.ts, controls, motionlib, lipsync; native anim_cmds.rs, file_cmds.rs)

- The player looked its clip up by name, so with two clips of one name (two "Take 001" from one file) the second could not stay chosen, and posing, looping and keying went to the first. `Player.index` is now the chosen place; after a reload it stays when the clip there still has that name, tries the place before it (a clip above was removed), and only then goes by name. The Key pose list holds places instead of names.
- The engine no longer makes new doubles: `file.import` numbers a repeated clip name ("Take 001 2") and `anim.rename` to a taken name does the same. A project that already holds doubles opens unchanged.

## v0.23.2 · what an import leaves out is said in the window (shell/file-commands.ts)

- `doc.summary.warnings` (material settings that are not kept, a second skin, the terms and spring bones of a VRM 0.x) reached agents only. `landed` now shows them in one notice after an import or an open: the first three and how many more there are, for ten seconds or as long as Preferences says when that is longer. The sentences are the engine's, in English like its other messages.

## v0.23.2 · undo and redo carry the project file over (shell/file-commands.ts)

- The engine keeps the open project's path across undo and redo, except over an import, where it goes back to the project before it (`history_cmds.rs`). `Files.changed` follows `history.undo` and `history.redo` the same way as the file commands, so after an undone import the window's Save goes to that project and not to the file the import was saved as. The document is marked changed at once, before the summary is read.
