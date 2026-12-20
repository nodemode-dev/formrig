# Testing FormRig

Three layers, each run where its code lives.

| Layer | Where | Runner | What it tests |
| --- | --- | --- | --- |
| Interface | `frontend/tests/unit` | vitest with happy-dom | The TypeScript logic under `frontend/src`: engine client, workspace, shell, interface logic and translations |
| Engine | `backend/tests` | pytest | The FastAPI service in process: guards, routes, services, add-ons, models, adapters and the repository's own scripts |
| Native | `native/crates/*`, `native/form3d-tests` | cargo test | The Rust engine workspace: document, formats, commands and the rigging crates, including the crates taken from the form3d pack |

## Running

```bash
./formrig test              # all three layers
./formrig test interface    # vitest only
./formrig test engine       # pytest only
./formrig test native       # cargo test only
```

By hand, inside each side:

```bash
cd frontend && npm test                                  # every interface test
cd frontend && npx vitest run tests/unit/engine          # one folder
cd backend && python -m pip install -r requirements-test.txt
cd backend && python -m pytest                           # every engine test
cd backend && python -m pytest tests/routers             # one folder
python3 setup/form3d.py                                  # the form3d pack into vendor/, before cargo
cd native && cargo test --workspace --locked             # every native test
cd native && cargo test -p frg-io                        # one crate
cd native && cargo test -p form3d-tests --test edit      # one form3d crate's tests (frg-rig)
```

The form3d pack's crates (`frg-core`, `frg-drive`, `frg-skin`, `frg-weights`, `frg-control`, `frg-face`, `frg-facefit`, `frg-morph`, `frg-anim`, `frg-analyze`, `frg-rig`) are unpacked to `vendor/` and carry no tests of their own. FormRig's tests of them live in the package `native/form3d-tests`, one test target per crate's former test file: `document` (frg-core), `skinning` (frg-drive), `bind` (frg-skin), `ops` (frg-weights), `build` (frg-control), `landmarks` (frg-face), `geometry` (frg-facefit), `manage` (frg-morph), `motion` (frg-anim), `fixes` (frg-analyze), `edit` (frg-rig). The shared test model is `native/form3d-tests/frg-core/tests/support/humanoid.rs`, which FormRig's other crates include by `#[path]`.

CI runs all three in the `tests` job of `.github/workflows/ci.yml` on every push and pull request. The same job first runs `python setup/notices.py --check`, which fails when `THIRD-PARTY-NOTICES.txt` misses a package, crate or add-on that ships; regenerate it with `python3 setup/notices.py` after any dependency change.

## Layout

- An interface test mirrors its source: `frontend/src/engine/sse.ts` is tested in `frontend/tests/unit/engine/sse.test.ts`. Tests import the code through the `@src` alias set in `frontend/vitest.config.ts`. Shared stand-ins live in `frontend/tests/unit/_support`.
- Engine tests are grouped by area under `backend/tests`, one folder per area of `backend/app` (`core`, `routers`, `services`, `addons`, `models`, `usd`, `mcp`), plus `adapters` and `scripts`.
- `backend/tests/conftest.py` gives every test a fresh data folder (`data_dir`, through `FORMRIG_DATA_DIR`), the window key header (`window_headers`), a client that carries it on the loopback host `127.0.0.1:8370` (`client`), and one without it (`anon_client`), which the window routes refuse with 403. It sets `FRG_WINDOW_TOKEN` before the service is imported, points `FORMRIG_DIST` and `FORMSCULPT_GOF` at temporary folders, sets `PYTHON_KEYRING_BACKEND` to the null store so keys go to a file in the data folder, and clears the port, origin, desktop, clips, cloud, agent program and sibling service variables. The real home folder and password store are never touched.
- The engine tests run without the native module `frg_engine` unless it has been built into the venv (`./formrig engine build`); a test that needs it starts with `pytest.importorskip("frg_engine")`.
- A native test is a `#[cfg(test)]` module beside the code or a file under the crate's `tests/`. `frg-py` is a Python extension and is not linked against Python, so its tests cannot call into Python; test the crates it wraps instead.

## What a test must do

- Assert behaviour a person or a caller can observe: results for inputs, refusals, edge cases, round trips, limits.
- Be able to fail. A test that cannot go red when the behaviour breaks is removed.
- Be hermetic: no network, no real sleeping, no real child programs, no dependence on order or on today's date, nothing written outside a temporary folder.
- Never hardcode the app version. `frontend/tests/unit/version.test.ts` is the one test that reads every version site and holds them equal.
- Follow the house rules: no emoji, no em dash, near-zero comments, test names as plain sentences.
- Respect the clean-room rule: test models and files come from this repository's own scripts, never from another product.
- When a test finds a real fault, the fault is reported and fixed in the source; a test never blesses wrong behaviour.

## Not covered

- The desktop shell under `src-tauri` has no tests yet.
- Code that needs a real GPU, WebGL, real AI models or a real browser. Building and running the app stays the check for that.
- `tsc` checks `frontend/src` only; the test files are run, not type checked.
