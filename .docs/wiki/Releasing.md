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

From the 0.17.1 release commit (`git show --stat a39d642`):

| Site | What changes |
| --- | --- |
| `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` | The desktop shell; `src-tauri/tauri.conf.json` is formcompiler's version source |
| `native/Cargo.toml` (`[workspace.package] version`), `native/Cargo.lock` | Every engine crate |
| `frontend/package.json`, `frontend/package-lock.json`, `frontend/src/version.ts` | The window |
| `backend/app/__init__.py` | The service |
| `backend/requirements_android.txt` | The `frg-py` pin |
| `README.md` | The version badge, status badge and status line |
| `CHANGELOG.md` | The new section |

## Checks before the release commit

Run what CI runs (see [Development workflow](Development-Workflow)): `./formrig engine check`, `./formrig test`, `./formrig i18n check`, `python setup/notices.py --check` and a window build.

## Related

[Development workflow](Development-Workflow) · `.docs/BRANCHING.md`
