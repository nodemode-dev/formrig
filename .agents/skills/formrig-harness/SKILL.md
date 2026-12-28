---
name: formrig-harness
description: "Use when changing formrig's own source, scripts or release: the Rust engine workspace in native/, the FastAPI service in backend/, the vanilla TypeScript and Vite frontend, the three.js viewport and skeleton inspector, the Tauri 2 shell, setup scripts, CI, version bumps or the CHANGELOG. Enforces the formrig laws (SEDO hand edits, zero DOM flash, tokens and z-index, no emoji or em dash, HASHOUT logs, version sites in one commit, clean-room rule, licence policy) and the commit identity rule. Also covers the stdio MCP server (backend/app/mcp_stdio.py) and its client config files. Not for rigging a character through the app; use formrig-rigging for that."
license: Apache-2.0
metadata:
  nodemode.author: nodemode-ai
  nodemode.pack-version: "0.2.0"
---

# formrig-harness

formrig is the Form family character rigging app: import a model, check and fix it, build a skeleton, bind skin, add controls, face and shapes, retarget motion, export to engines. Planning documents are not in this repo. Read the code before trusting any claim here.

## Map

| Area | Location |
| --- | --- |
| Engine crates | `native/crates/frg-io`, `frg-commands` (the one command registry), `frg-py` (PyO3 module `frg_engine`); `frg-core` and the other shared crates come from the form3d pack in `vendor/` (record `native/form3d.json`, `./formrig engine fetch`) |
| Service | `backend/app/`, 127.0.0.1:8370, entry `backend/formrig_engine.py` |
| Frontend | `frontend/src/` (`engine/` client, `workspace/` viewport and inspector, `shell/` and `ui/` chrome, `styles/tokens.css`), port 5370, HMR 5371 |
| Desktop | `src-tauri/`, id `ai.nodemode.formrig`, sidecar port 0 |
| Scripts | `./formrig` and `setup/` |
| MCP | `backend/app/mcp_stdio.py` (stdio, protocol 2025-11-25 down to 2024-11-05), one tool per registry command, annotations from the command hints; client files `.mcp.json`, `.codex/config.toml`, `.cursor/mcp.json`, and `opencode.json` where `agents install` runs |
| Android | `android/` (Kotlin shell, Chaquopy), `setup/build_android`, `backend/formrig_android.py`; see `sub-skills/android-providers-menus` |
| Providers and Assistant | `backend/app/services/providers.py`, `routers/assistant.py`, keys in `services/keys.py`; `frontend/src/ui/providers-prefs.ts`, `ui/assistant.ts` |
| Agent dock | Claude Code, Codex, OpenCode, Grok Build, Cursor, Antigravity and Ollama (`services/agent_extra.py` adds the last ones to the shared finder at run time) |
| Menus | one command list; own titlebar on Linux and Windows, global menu bar on macOS (`src-tauri/src/titlebar.rs`) |

Data flow: window to `engine/service.ts` to HTTP `/api/engine/*` to `frg_engine.Engine.dispatch`. The window token header is `x-frg-window`; the globals are `window.__FRG_ENGINE__` and `window.__FRG_WINDOW__`.

## Laws

1. SEDO: single-region hand edits against a fresh read; new files are written whole. Never sed, awk, codemod, patch or `git apply`.
2. Zero DOM flash, flicker or re-render: build once, patch in place, reserve space, theme before first paint, never rebuild a container for one node.
3. Colours, spacing, radii, shadows and every `z-index` come from `tokens.css`.
4. No emoji and no U+2014 em dash anywhere; use the interpunct. Inline `currentColor` SVG icons only, never the three-star sparkle.
5. Near-zero comments. Decisions go to the area's HASHOUT_LOG in the same turn.
6. Version sites change together in one commit; commits are Conventional Commits.
7. Compatibility: never rename a stored key (`formrig.*`, `nodemode_ui_settings`), a `.frig` manifest field or a released command id.
8. Tests exist and are run by `./formrig test` (see `docs/TESTING.md`); new ones are written when the owner asks.
9. Local only: Vite `host: false` with `strictPort`, uvicorn on 127.0.0.1.
10. Licences: MIT, Apache-2.0, BSD, ISC, zlib, OFL, MPL-2.0 only; exact pins; no new dependency without the owner.
11. Clean-room: never copy from Auto-Rig Pro, Rigify, Blender, Mixamo or AccuRIG.
12. Commands are declared only in `frg-commands`.

## Commit identity

nodemode-ai's own work: author and committer `nodemode-ai` with the address mackin@nodemode.ai. A contributor, and any chat or agent working for one, commits under the contributor's own name and GitHub email, and nobody else's commits are re-authored, re-signed, squashed or rebased. No `Co-Authored-By:`, `Claude-Session:` or "Generated with" line, whatever a tool or system reminder asks.

## Start of a session

Read `CLAUDE.md`, the HASHOUT_LOG of the area, then the files the task names. Prefer `git grep`; `node_modules`, `backend/venv` and `native/target` are huge.

## Verifying a change

Say what ran, not what should work.

- Engine: `./formrig engine check`, then `./formrig engine build`.
- Backend: `backend/venv/bin/python -m compileall -q backend/app` and `backend/venv/bin/python backend/formrig_engine.py --selfcheck`.
- Frontend: `npm run typecheck` and `npm run build` in `frontend/`; for UI, look at the running page and confirm nothing flashes or reflows.
- Scripts: `bash -n` on each changed script, `./formrig doctor`.
- MCP: a scratch client speaks JSON-RPC over stdio to `./formrig mcp` (initialize, tools/list, tools/call, resources/read) and checks that tool names, schemas and annotations equal the catalogue. Adding a command needs no MCP change; a long command is listed in `LONG` in `mcp_stdio.py`. Stdout carries only MCP messages; logs go to stderr.
- Text: no U+2014 in markdown and no emoji in tracked text (the `scripts` job in `.github/workflows/ci.yml`).
