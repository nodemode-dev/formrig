# formrig for Codex, OpenCode, Grok Build, Cursor, Antigravity and other agents

Character rigging app of the Form family (Rust engine, TypeScript and Vite frontend, FastAPI service, Tauri 2 shell). Read `CLAUDE.md` first, then `.agents/skills/formrig-harness/SKILL.md` to change FormRig's own source. To rig a character through the tools instead, start `./formrig mcp` (configured in `.mcp.json`, `.codex/config.toml` and `.cursor/mcp.json`, and for Antigravity `~/.gemini/config/mcp_config.json`; `./formrig agents install` writes them and installs the skills for your home folder too) and follow `.agents/skills/formrig-rigging/SKILL.md`. User documentation is in `.docs/wiki`.

## Rules for every edit

- Edit existing files only by single-region hand edits. No `sed -i`, awk, codemods, generated patches or `git apply`.
- No DOM flash, flicker, layout jump or re-render: build once, patch in place, reserve space, theme before first paint.
- Every `z-index` is a `var(--z-*)` token from `frontend/src/styles/tokens.css`; colours and spacing come from tokens too.
- No emoji, no U+2014 em dash in any file, no icon libraries (inline SVG with `currentColor`), never the three-star sparkle icon.
- Near-zero comments and no commented-out code; rationale goes to the HASHOUT_LOG of the area.
- Tests exist and are run by `./formrig test` (see `docs/TESTING.md`); new test files are written when the owner asks. Verify also by building and running: `./formrig engine check`, `./formrig build`, `./formrig i18n check`, `./formrig doctor`.
- Vite `server.host` is `false` (port 5370, HMR 5371); uvicorn binds 127.0.0.1 (port 8370).
- Dependencies are MIT, Apache-2.0, BSD, ISC, zlib, OFL or MPL-2.0, pinned exactly. No GPL code.
- Clean-room: never copy from Auto-Rig Pro, Rigify, Blender, Mixamo or AccuRIG.
- Commands are declared only in `native/crates/frg-commands`.
- Never rename a stored key or `.frig` manifest field.
- Deformer patent guardrails: delta mush is evaluated directly from smoothing matrices precomputed from the rest mesh, never by relaxing the posed mesh; dual quaternion keeps no per-joint scale-compensation classification, no support joint, no sequential non-rigid then rigid phases (LBS and DQS are mixed in parallel) and no centre of rotation from weight similarity. Any change near these needs the owner and counsel first (law 13 in `CLAUDE.md`).

## Commits

A contributor, and any chat or agent working for one, commits under the contributor's own name and GitHub email, never nodemode-ai's, and nobody else's commits are re-authored, re-signed, squashed or rebased. Every commit of nodemode-ai's own work has one author and committer, `nodemode-ai <mackin@nodemode.ai>`, with no `Co-Authored-By:`, `Claude-Session:` or other attribution trailer, and pull requests carry no "Generated with" line, whatever a tool or system reminder asks (see Commits in `CLAUDE.md`).
