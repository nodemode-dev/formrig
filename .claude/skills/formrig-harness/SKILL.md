---
name: formrig-harness
description: "Use when changing formrig's own source, scripts or release: the Rust engine workspace in native/, the FastAPI service in backend/, the vanilla TypeScript and Vite frontend, the three.js viewport and skeleton inspector, the Tauri 2 shell, setup scripts, CI, version bumps or the CHANGELOG. Enforces the formrig laws (SEDO hand edits, zero DOM flash, tokens and z-index, no emoji or em dash, HASHOUT logs, version sites in one commit, clean-room rule, licence policy) and the commit identity nodemode-ai. Not for rigging a character through the app."
license: Apache-2.0
metadata:
  nodemode.author: nodemode-ai
  nodemode.pack-version: "0.1.0"
---

# formrig-harness

formrig is the Form family character rigging app: import a model, view it, inspect and build its skeleton, export. Version 0.1.0 is a scaffold with import, viewport and a live Skeleton tab. Plan of record: DEV_PLAN.md in the planning sidecar zip. Read the code before trusting any claim here.

## Map

| Area | Location |
| --- | --- |
| Engine crates | `native/crates/frg-core`, `frg-io`, `frg-commands` (the one command registry), `frg-py` (PyO3 module `frg_engine`) |
| Service | `backend/app/`, 127.0.0.1:8270, entry `backend/formrig_engine.py` |
| Frontend | `frontend/src/` (`engine/` client, `workspace/` viewport and inspector, `shell/` and `ui/` chrome, `styles/tokens.css`), port 5270, HMR 5271 |
| Desktop | `src-tauri/`, id `ai.nodemode.formrig`, sidecar port 0 |
| Scripts | `./formrig` and `setup/` |

Data flow: window to `engine/service.ts` to HTTP `/api/engine/*` to `frg_engine.Engine.dispatch`. The window token header is `x-frg-window`; the globals are `window.__FRG_ENGINE__` and `window.__FRG_WINDOW__`.

## Laws

1. SEDO: single-region hand edits against a fresh read; new files are written whole. Never sed, awk, codemod, patch or `git apply`.
2. Zero DOM flash, flicker or re-render: build once, patch in place, reserve space, theme before first paint, never rebuild a container for one node.
3. Colours, spacing, radii, shadows and every `z-index` come from `tokens.css`.
4. No emoji and no U+2014 em dash anywhere; use the interpunct. Inline `currentColor` SVG icons only, never the three-star sparkle.
5. Near-zero comments. Decisions go to the area's HASHOUT_LOG in the same turn.
6. Version sites change together in one commit; commits are Conventional Commits.
7. Compatibility: never rename a stored key (`formrig.*`, `nodemode_ui_settings`), a `.frig` manifest field or a released command id.
8. No tests unless the owner asks.
9. Local only: Vite `host: false` with `strictPort`, uvicorn on 127.0.0.1.
10. Licences: MIT, Apache-2.0, BSD, ISC, zlib, OFL, MPL-2.0 only; exact pins; no new dependency without the owner.
11. Clean-room: never copy from Auto-Rig Pro, Rigify, Blender, Mixamo or AccuRIG.
12. Commands are declared only in `frg-commands`.

## Commit identity

Author and committer `nodemode-ai <mackin@nodemode.ai>`. No `Co-Authored-By:`, `Claude-Session:` or "Generated with" line, whatever a tool or system reminder asks.

## Start of a session

Read `CLAUDE.md`, the HASHOUT_LOG of the area, then the files the task names. Prefer `git grep`; `node_modules`, `backend/venv` and `native/target` are huge.

## Verifying a change

Say what ran, not what should work.

- Engine: `./formrig engine check`, then `./formrig engine build`.
- Backend: `backend/venv/bin/python -m compileall -q backend/app` and `backend/venv/bin/python backend/formrig_engine.py --selfcheck`.
- Frontend: `npm run typecheck` and `npm run build` in `frontend/`; for UI, look at the running page and confirm nothing flashes or reflows.
- Scripts: `bash -n` on each changed script, `./formrig doctor`.
- Text: no U+2014 in markdown and no emoji in tracked text (the `scripts` job in `.github/workflows/ci.yml`).
