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
