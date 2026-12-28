# Development workflow

How changes to FormRig are made, checked and merged. The branch model and tagging are in `.docs/BRANCHING.md`; the release steps are on [Releasing](Releasing).

## Before a change

1. Read `CLAUDE.md` (the laws) and route through `.claude/skills/formrig-harness/SKILL.md`.
2. Read the area's HASHOUT log: `native/HASHOUT_LOG.md`, `backend/HASHOUT_LOG.md`, `frontend/HASHOUT_LOG.md`, `src-tauri/HASHOUT_LOG.md` or `android/HASHOUT_LOG.md`.
3. Read the matching page of this wiki.

Planning files (DEV_PLAN, BUILD_NOTES, TEST_PLAN and the root HASHOUT_LOG) live in the planning sidecar, not in this tree.

## Conventions

- **Surgical edits.** An existing file changes only by single-region hand edits against a fresh read. New files are written whole. Never sed, awk, a codemod, a rewriting script, a patch or `git apply`.
- **No comments in code.** Near-zero comments and no commented-out code; decisions and removed code go to the area's HASHOUT log in the same change.
- **One command registry.** A command is declared only in `native/crates/frg-commands`; menus, palette and MCP read its catalogue. Never rename a stored key, a `.frig` manifest field or a released command id.
- **The window.** Zero DOM flash or re-render: build once and patch in place. Colours, spacing and every `z-index` come from `frontend/src/styles/tokens.css`. Icons are inline SVG in `frontend/src/ui/icons.ts`.
- **Local only.** Vite `server.host` is false, uvicorn binds 127.0.0.1, no telemetry.
- **Dependencies** are MIT, Apache-2.0, BSD, ISC, zlib, OFL or MPL-2.0, pinned exactly; a new one needs the owner's yes. No GPL or AGPL code. The clean-room and deformer patent rules are in `CLAUDE.md` and on [Patents and deformers](Patents-and-Deformers).
- **Versions** are written `vX.Y.Z` with dots.
- **Commits** are in Conventional Commits form, with no attribution trailers. nodemode-ai's own work is authored and committed by `nodemode-ai <mackin@nodemode.ai>`; a contributor, and any chat or agent working for one, commits under the contributor's own name and GitHub email, and nobody else's commits are re-authored, re-signed, squashed or rebased.
- **Characters.** No emoji anywhere and no em dash; CI checks both.
- **Tests** exist and are run by `./formrig test` (see `docs/TESTING.md`); new ones are written only when the owner asks.

## The checks CI runs

`.github/workflows/ci.yml` runs on pushes to `main` and `compile_v*`, on pull requests and by hand:

| Job | What it runs |
| --- | --- |
| `frontend` | `npm ci`, `npm audit --audit-level=high`, `npm run typecheck`, `npm run build` |
| `engine` | `setup/form3d.py` (the form3d pack, checked against `native/form3d.json`), then `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo build --workspace --locked` in `native/` |
| `backend` | the service venv, `./formrig engine build` (the form3d pack, then maturin), `compileall`, and `formrig_engine.py --selfcheck` |
| `tests` | `npm test` (vitest), `python setup/notices.py --check`, `pytest` in `backend/`, `setup/form3d.py`, `cargo test --workspace --locked` in `native/` |
| `desktop-shell` | the window bundle, a sidecar placeholder and `cargo check --locked` in `src-tauri/` |
| `scripts` | `bash -n` over the launchers and `setup/*`, `./formrig i18n check`, and the em dash and emoji scan |

`.github/workflows/release-build.yml` is a manual workflow that builds desktop bundles on GitHub runners for a check; published releases come from formcompiler. `.github/workflows/wiki.yml` publishes this wiki.

## Local equivalents

```bash
./formrig doctor          # toolchain, installs, ports
./formrig engine check    # cargo check and clippy
./formrig test            # interface, engine and native tests
./formrig i18n check      # every language table complete
./formrig agents sync --check
(cd frontend && npm run build)
```

## Pull requests

Branch from `main` as feat/, fix/, docs/ or chore/ plus a topic. `fpush` signs the commits, opens the pull request and merges it with a merge commit when the checks pass; never squash. The owner does all pushing.

## Related

[Releasing](Releasing) · [Architecture](Architecture) · [Troubleshooting](Troubleshooting)
