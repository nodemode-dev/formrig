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
