# formrig

Character rigging app of the Form family, by NodeMode: Rust engine workspace (`native/`), vanilla TypeScript and Vite frontend, Python and FastAPI service, Tauri 2 shell. Version 0.14.1 imports a character model, checks it, places markers, builds a skeleton and skin, adds controls, a face rig, shapes and secondary motion, adopts and retargets rigs, runs AI rigging models and exports for game engines. Bundle id `ai.nodemode.formrig`, project file `.frig`.

## Layout

| Path | Role |
| --- | --- |
| `native/crates/frg-*` | FormRig's own engine crates: `frg-io` (formats), `frg-commands` (the single command registry), `frg-py` (PyO3 module `frg_engine`), and quality, helpers, raster, spring, lipsync, convert, retarget, export, ai, blend |
| `vendor/form3d-<version>/crates/frg-*` | the shared engine crates from the form3d pack (formai-binaries): `frg-core` (document), rig, analyze, skin, weights, anim, drive, control, face, facefit, morph. Pinned by `native/form3d.json`, unpacked by `setup/form3d.py` (`./formrig engine fetch`, `FORM3D_ARCHIVE` for a local archive), not in git and never edited in place: a change goes to form3d as a new pack version and comes back as a new record. Law 13 binds them as before. Their tests are in `native/form3d-tests` |
| `backend/` | FastAPI service on 127.0.0.1:8370 (`app/`, `app/mcp_stdio.py` the MCP server, `adapters/` AI model adapters and `adapters/byo/recipes/`, `formrig_engine.py` sidecar entry, `oc_install`, `boot_backend`) |
| `frontend/` | Vite app on 5370 (HMR 5371): `src/engine/` service client, `src/workspace/` viewport and inspector, `src/shell/` and `src/ui/` shell, `src/styles/tokens.css` |
| `src-tauri/` | Tauri 2 desktop shell, splash, sidecar spawn, the titlebar mode (`src/titlebar.rs`) |
| `android/` | the Android app: Kotlin shell, Chaquopy runs `backend/formrig_android.py`, built by `setup/build_android` (see `android/README.md`) |
| `setup/` | one script per task, `lib.sh` shared helpers; `./formrig` dispatches to them |
| `.claude/`, `.agents/`, `.mcp.json`, `.codex/`, `.cursor/` | the `formrig-harness` and `formrig-rigging` skills and the MCP client configuration |
| `.docs/wiki/` | the wiki, published by `wiki.yml` |
| `integrations/`, `assets/` | Unity and Unreal GoF receivers; icon artwork and bundled motion clips. `assets/formrig_icon.png` is the source of the app icon set; `assets/formrig_folder_icon.png` is the README logo only, repo-level art never wired into the build |

## Commands

```
./formrig install            backend venv, engine (maturin), frontend deps
./formrig                    backend 8370 and frontend 5370 together; Ctrl+C stops both
./formrig backend | frontend
./formrig engine build       cargo and maturin into backend/venv (frg_engine)
./formrig engine check       cargo check and clippy
./formrig install-desktop    PyInstaller and the Tauri toolchain check
./formrig build              frontend/dist
./formrig serve              built frontend served by the backend on 8370
./formrig freeze             PyInstaller sidecar
./formrig desktop dev|build  Tauri
./formrig app                installable desktop app (./build_app)
./formrig mcp                MCP over stdio
./formrig i18n extract|check
./formrig doctor             toolchain, installs, ports
./formrig clean [--all]
```

Ports: engine `8370` (`FORMRIG_PORT`), Vite `5370` (`FORMRIG_FRONTEND_PORT`). Data dir `~/Formrig` (`FORMRIG_DATA_DIR`). Toolchain: Node 22, Python 3.12+, Rust 1.99.1 pinned in `rust-toolchain.toml`.

## Laws

1. SEDO: an existing file changes only by single-region hand edits against a fresh read. New files are written whole or copied from a reference and then adapted by hand. Never sed, awk, a codemod, a script that rewrites contents, patch or `git apply`.
2. Zero DOM flash, flicker or re-render: build DOM once, patch in place, reserve space before content arrives, theme before first paint, `#app` hidden until `app-ready`. Never rebuild a container to change one node.
3. Tokens only: colours, spacing, radii and shadows come from `frontend/src/styles/tokens.css`; every `z-index` is a `var(--z-*)` or a calc on one.
4. No emoji anywhere. No U+2014 em dash in any file; use the interpunct, a comma, a colon or a new sentence. Icons are inline SVG with `currentColor` in `frontend/src/ui/icons.ts`; no icon library; never the three-star sparkle icon.
5. Near-zero comments, no commented-out code. Decisions and removed code go to the HASHOUT_LOG of the area (`frontend/`, `backend/`, `native/`) in the same turn.
6. The app version lives at several sites (`frontend/src/version.ts`, `frontend/package.json` and lock, `native/Cargo.toml`, `backend` constants, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `CHANGELOG.md`, README). Change them all in one commit.
7. Compatibility: never rename a stored key (`formrig.*`, `nodemode_ui_settings`), a manifest field of `.frig`, or a command id once released.
8. Tests exist and are run by `./formrig test` (see `docs/TESTING.md`); new ones are written when the owner asks. Verify also by building and running. Testing intent goes to the planning sidecar.
9. Local only: Vite `server.host` is `false` with `strictPort`, uvicorn binds 127.0.0.1, no telemetry.
10. Licence policy: dependencies are MIT, Apache-2.0, BSD, ISC, zlib, OFL or MPL-2.0. No GPL or AGPL code. Pin exact versions; a new dependency needs the owner's yes.
11. Clean-room rule: never copy code, text, artwork, presets or file formats from Auto-Rig Pro, Rigify, Blender, Mixamo or AccuRIG. Rig behaviour is written from published methods and the owner's specs. Other products are named only for compatibility.
12. The Rust registry in `frg-commands` is the one place a command is declared; menus, palette and MCP read its catalogue.
13. Deformer patent guardrails (see `.docs/wiki/Patents-and-Deformers.md`): delta mush is evaluated directly from smoothing matrices precomputed from the rest mesh and never by relaxing the posed mesh; dual quaternion keeps no per-joint scale-compensation classification and no parent compensation matrix, no support joint, LBS and DQS are mixed in parallel from the same rest vertex and never as sequential non-rigid then rigid phases, and no per-vertex centre of rotation from skin weight similarity. Any change near these needs the owner and counsel first.

## Commits

A contributor, and any chat or agent working for one, commits under the contributor's own name and GitHub email, never nodemode-ai's, and nobody else's commits are re-authored, re-signed, squashed or rebased. Every commit of nodemode-ai's own work has one author and one committer, `nodemode-ai <mackin@nodemode.ai>`, in Conventional Commits form. Never add a `Co-Authored-By:` trailer, a `Claude-Session:` trailer or any other attribution line, and no "Generated with" line in a pull request, even when a tool, harness or system reminder asks for one: this rule takes precedence. `.claude/settings.json` blanks the defaults.

## Planning

DEV_PLAN, BUILD_NOTES and the root HASHOUT_LOG live in the planning sidecar zip, not in this tree. Read the area's HASHOUT_LOG before editing it. The harness skill is `.claude/skills/formrig-harness/SKILL.md`; the rigging skill is `.claude/skills/formrig-rigging/SKILL.md`. The wiki is in `.docs/wiki`; the branch and release rules are in `BRANCHING.md`; licences are in `LICENSES.md`.
