# Releasing

FormRig builds no published release in this repository. formcompiler (nodemode-dev/formcompiler) builds, signs and drafts every release from its registry entry apps/formrig.json: contract mode with the `formrig` launcher, for macOS (arm64 and x64), Linux x64 and Windows x64, with the version read from `src-tauri/tauri.conf.json` and this repository's `.github/workflows/ci.yml` as the gate. FormPortal and formai.tools install and update it; the app has no updater of its own.

## The steps

1. **The release commit.** The last commit of the branch bumps every version site together, titled `chore(release): X.Y.Z, <what the release brings>`, with a new `CHANGELOG.md` section headed `## X.Y.Z · date`.
2. **The pull request.** `fpush` signs the commits, opens the pull request and merges it with a merge commit once the checks pass. Never squash.
3. **The build.** `formai-build` offers FormRig when the version on `main` is new, creates or moves `compile_vX.Y.Z` to main's head after the owner confirms, and starts formcompiler's release run. Do not push a `compile_v*` branch by hand. The version in the branch name must equal the version file; CI runs on the branch and formcompiler waits for it.
4. **The desktop builds.** formcompiler builds the bundles, signs macOS with the Apple identity and Windows with the certificate, and drafts `vX.Y.Z` with the CHANGELOG section.
5. **The Android extra.** The experimental `android` extra runs `setup/build_android "$FORMCOMPILER_VERSION"` (Ubuntu 24.04, Java 17, Python 3.13) and attaches the arm64 APK, signed with the family key from formcompiler's `FORMAI_ANDROID_*` secrets. An experimental extra may fail without failing the release. See [Android](Android).
6. **Publish.** The owner reviews the draft and publishes it.

`.github/workflows/release-build.yml` in this repository builds the same desktop bundles on GitHub's runners by hand, for a check; see [Install](Install).

## Version sites

From the 0.17.1 release commit (`git show --stat a39d642`), and the same in 0.18.0, 0.18.1, 0.19.0, 0.20.0, 0.21.0, 0.22.0, 0.23.0, 0.23.1, 0.23.2 and 0.23.3:

| Site | What changes |
| --- | --- |
| `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` | The desktop shell; `src-tauri/tauri.conf.json` is formcompiler's version source |
| `native/Cargo.toml` (`[workspace.package] version`), `native/Cargo.lock` | Every FormRig engine crate in `native/crates` and `form3d-tests`; the 11 crates from the form3d pack keep the pack's crate version. `frg-io` turns the workspace version into the version FormRig writes into saved projects and exported glTF, VRM and FBX files and reports from the engine, so this site is what those say |
| `frontend/package.json`, `frontend/package-lock.json`, `frontend/src/version.ts` | The window |
| `backend/app/__init__.py` | The service |
| `backend/requirements_android.txt` | The `frg-py` pin |
| `README.md` | The version badge, status badge and status line |
| `CHANGELOG.md` | The new section |

## The form3d engine pack

formcompiler's build runs this repository's own scripts, and `setup/engine_build` (and `engine_build.bat` on Windows) downloads the form3d pack named in `native/form3d.json` and checks its SHA-256 before cargo runs; the Android build does the same. The pack version in the record must therefore be published on formai-binaries (tag `form3d-<version>`) before a FormRig release that pins it is built. Taking a new pack version is its own pull request: copy the new record from formai-binaries `form3d/records/` into `native/form3d.json` and change the paths in `native/Cargo.toml`.

## Checks before the release commit

Run what CI runs (see [Development workflow](Development-Workflow)): `./formrig engine check`, `./formrig test`, `./formrig i18n check`, `python setup/notices.py --check` and a window build.

## Related

[Development workflow](Development-Workflow) · `.docs/BRANCHING.md`
