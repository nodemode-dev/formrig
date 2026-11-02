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
