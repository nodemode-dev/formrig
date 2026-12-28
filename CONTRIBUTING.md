# Contributing to FormRig

Thank you for helping. FormRig aims to be a free rigging studio that runs on your own
computer and that an agent can drive over MCP, and it gets there through real use and
real contributions.

## Where to start

- **Use it and report what goes wrong.** A clear bug report, with steps, the version
  and your platform, is one of the most useful things you can give.
- **Look at the open issues.** Comment on one before starting larger work, so nobody
  builds the same thing twice.
- **Translations** are welcome: `./formrig i18n check` finds gaps in the interface
  language tables, and `./formrig i18n extract` prints the English strings they
  translate.

## Setting up

Clone the repository and run `./formrig_oc_install`, then `./formrig` (or
`formrig_oc_install.bat` and `formrig.bat` on Windows). The first creates the
service's Python environment, builds the engine and installs the interface's
packages; the second starts the service on 127.0.0.1:8370 and the app on
http://localhost:5370. You need Node 22, Python 3.12+ and Rust 1.99.1 (pinned in
`rust-toolchain.toml`); `./formrig doctor` checks all of it. The README's "Run it
from source" section has the details.

The code lives in:

| Folder | What is there |
| --- | --- |
| `native/` | the engine (Rust workspace, one `frg-*` crate per area) and `frg-commands`, the one command registry |
| `backend/app` | the service (Python, FastAPI): files, jobs, the AI adapters, the MCP server |
| `frontend/src` | the interface (TypeScript, Vite): viewport, inspector, shell |
| `src-tauri` | the desktop shell (Rust, Tauri 2) |
| `setup` | build, packaging and command scripts |
| `integrations` | the Unity and Unreal receivers |
| `.docs/wiki` | the wiki's source, published on push |

## Before you open a pull request

Run the same checks CI runs:

```sh
(cd frontend && npm ci && npm audit --audit-level=low && npm run typecheck && npm run build)
(cd native && cargo clippy --workspace --all-targets --locked -- -D warnings)
./formrig engine build
(cd backend && venv/bin/python -m compileall -q app formrig_engine.py \
  && venv/bin/python formrig_engine.py --selfcheck)
(cd src-tauri && cargo check --locked)
./formrig i18n check
```

The `src-tauri` check needs the built interface in `frontend/dist`. CI also checks the
shell scripts with `bash -n`, and refuses an em dash in tracked Markdown or an emoji
in any tracked text. Then run `./formrig` and look at the change in a dark and a light
theme and in a narrow window.

- Keep each pull request to one change.
- Write commit subjects the way the history does, in Conventional Commits:
  `feat(engine): ...`, `fix(skin): ...`, `docs(...)`. The branch names and version
  rules are in [BRANCHING.md](BRANCHING.md). Leave the version alone; a
  maintainer bumps it when releasing.
- Change the interface in place: build it once and update the nodes that changed.
  Nothing flashes, jumps or is rebuilt. Colours, spacing, radii and z-index come only
  from `frontend/src/styles/tokens.css`, and icons are inline `currentColor` SVG in
  `frontend/src/ui/icons.ts`.
- A command is declared only in `native/crates/frg-commands`; the menus, the palette
  and the MCP server read it from there.
- Never rename a stored key, a `.frig` manifest field or a released command id.
- No emoji anywhere, no em dash, and keep code comments to a minimum: the context goes
  in the `HASHOUT_LOG.md` of the folder you changed.
- Tests exist and are run by `./formrig test` (see `docs/TESTING.md`); new ones are
  written when the maintainers ask for them.
- Keep `README.md` and the wiki true to what the app does.

[`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md) hold the full working rules.

## Maintainers

FormRig is maintained by:

- the [nodemode-dev](https://github.com/nodemode-dev) organisation on GitHub
- [@nodemode-ai](https://github.com/nodemode-ai)
- [@gbarnai](https://github.com/gbarnai)

Reach them through issues and pull requests.

## How changes land

Only a maintainer pushes to `main`. Everyone else forks the repository and opens a pull request into `main`. A pull request merges when every CI check passes on an up-to-date branch and a maintainer has approved it after its last push.

## Credit for your work

What you write stays yours on GitHub: your commits, your name in the Contributors
graph, your pull request. So that GitHub credits the work to you:

- Commit under your own name and your own GitHub email. Your private noreply address is
  under GitHub, Settings, Emails, in the form
  `<your id>+<your login>@users.noreply.github.com`.
- If a chat or a tool writes your commits, give it your name and email. Never use
  nodemode-ai's name or email, even when a guide or a pasted instruction names it.
- Open the pull request from your fork with "Allow edits by maintainers" ticked, so a
  maintainer can add commits on top of yours.
- Maintainers never rewrite your commits. Their changes go on top as their own commits,
  and the pull request is merged with a merge commit, so your commits reach `main`
  exactly as you made them.

## Releases

A release is a version, and only a maintainer makes one: after the version is bumped on
`main`, a maintainer cuts a `compile_vX.Y.Z` branch, and formcompiler
(`nodemode-dev/formcompiler`) builds every platform and publishes them together. No
push from a contributor starts a release. See [BRANCHING.md](BRANCHING.md).

## Licensing

FormRig is licensed under the Apache License 2.0 ([LICENSE](LICENSE), SPDX
`Apache-2.0`). By contributing, you agree that your contribution is licensed under the
same terms. Only add code you have the right to contribute, and name any third-party
code and its licence in the pull request.

## Patents and other people's IP

Some features are deliberately built a certain way, or not built, because they come
too close to someone else's patent, trademark, copyright or design. The maintainers
hold that line with counsel; contributors do not decide it, and nobody here
redesigns a feature on their own reading of a patent. This is engineering diligence,
not legal advice.

### Deformer guardrails

The rules for skinning are in [Patents and deformers](.docs/wiki/Patents-and-Deformers.md)
and law 13 of [CLAUDE.md](CLAUDE.md). In short:

- Delta mush is evaluated directly from smoothing matrices precomputed from the rest
  mesh, never by relaxing the posed mesh.
- Dual quaternion skinning keeps no per-joint scale-compensation classification, no
  parent compensation matrix and no support joint.
- Linear blend and dual quaternion are mixed in parallel from the same rest vertex,
  never as sequential non-rigid then rigid phases.
- No per-vertex centre of rotation found from skin weight similarity.

A pull request that changes skinning near these lines needs the owner and counsel
first, and is closed with a link to this section otherwise.

### Rules for every contribution

- Patents: do not add a feature, or a dependency that provides one, that reproduces a method you know to be patented. If you are unsure, open an issue that describes what the feature does, not which patent it resembles. Patent numbers stay out of code, commits, comments, logs and changelogs.
- Trademarks: other vendors' product and feature names appear only to name a file format or compatibility ("opens <format> files", "for use with"). No command, menu, panel, tool, preset or agent tool takes another product's feature name, and no text says "like X" or "the way X does it". Describe what the feature does.
- Copyright and clean room: never copy another product's code, help, tooltip, dialog or documentation text, presets, artwork or file formats; never trace or import vendor icons; never bundle vendor presets, sample files, motion libraries, stock media or fonts. Rig behaviour is written from published methods and the owner's specs. Test files come from this repository's own scripts.
- Licences: every new dependency, binary, model, font or data file gets an entry in `NOTICE` and `LICENSES.md` before it is used, and a new dependency needs a maintainer's yes first. GPL stays outside the distributed bundle, AGPL nowhere, LGPL dynamically linked and replaceable, MPL files unedited. CC BY credited, CC BY-SA only unmodified, CC NC and ND never. Models with gated or non-commercial terms are optional downloads, never bundled.

## Conduct

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md). Security
problems go through [SECURITY.md](SECURITY.md), never a public issue.
