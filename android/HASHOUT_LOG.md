# HASHOUT_LOG · android

Decisions and removed code for the Android shell, newest last.

## v0.17.0 · FormRig for Android (CONTRACTS.md C5, C9)

- The shell is FormPDF's layout as FormCel 0.51.0 carries it (the closest app: a Rust engine built as a Python module under Chaquopy), with FormRig's names, its engine entry `formrig_android.start` and its file types. `applicationId` is `ai.nodemode.formrig`, formcompiler's `catalog.identifier`; minSdk 34, targetSdk and compileSdk 35, `arm64-v8a` only.
- `Termux.kt`, `EngineProvider.kt` and `SecretKey.kt` are `/home/claude/sprint/shared/` byte for byte except the package line. The manifest declares no custom permission: the provider `${applicationId}.engine` is exported and answers only callers signed with the same key; `<queries>` names Termux and launcher apps.
- `Engine.kt`: `FormSecretKey.load(context, "formrig-secrets")` first; a `SecretKeyError` stops the start and `MainActivity` shows its message as it is (nothing makes a new key or deletes the wrapped one). The key is handed to Python in the process and zeroed after. On success the provider publishes the address and the window key (no MCP path: FormRig's MCP server is stdio, on a computer); a failed start, `stop()` (the activity finishing) and an engine thread that ends (a watch every 2 s through `formrig_android.alive`) all call `EngineProvider.clear()`.
- The window key reaches the page the way the desktop shell gives it: a document-start script for the engine's origin only sets `window.__FRG_ENGINE__` and `window.__FRG_WINDOW__`, which `engine/service.ts` already sends as `x-frg-window`.
- VIEW and SEND take only `content:` URIs (`.frig`, `.frgreturn`, GLB, glTF, OBJ, VRM, FBX by type, and `application/octet-stream` when the name ends in a type FormRig opens). `Files.bringIn` copies into `<data>/Inbox` with a 1 GiB cap and refuses anything else; the page gets the copied file's full path through `window.__formrigOpen`. Any other scheme is refused before the copy.
- Saving out: the page asks `FormrigAndroid.save(token, path, name, mime)` for a file inside FormRig's data folder; Android's save sheet picks the place and the file is copied there. Unlike FormCel's outbox copy, the source is kept: it is the person's own project or export.
- No program is run from the APK and none is bundled (FormSlot is not bundled in FormRig), so `useLegacyPackaging` stays false.
- `setup/build_android` (five steps: the window, the wheels, the staged engine with the window and `assets/clips`, the notices, Gradle) stops when `backend/requirements_android.txt` does not pin `frg-py` at the version in `native/Cargo.toml`, so the APK never carries an engine of another release. `setup/android_wheels.py` is FormCel's with `frg-py` from `native/crates/frg-py` (abi3, built by maturin with the NDK's clang, which also compiles `ufbx`'s C) beside pydantic-core. `setup/notices_android.py` lists the runtime, the shell's libraries and every Python package installed for Android with their texts, then appends the desktop `THIRD-PARTY-NOTICES.txt` for the window's npm packages and the engine's crates.
- Removed code: none (new folder).

## v0.17.1 · The Chaquopy runtime has a second source and a pinned hash (setup/android_wheels.py TARGET_URLS, target, runtime)

- In the first suite release run, 37 Android builds fetched the same Chaquopy runtime zip from Maven Central at once, and Maven Central answered 429 Too Many Requests, so FormRig's APK was not built. `target()` now tries Maven Central and then Google's mirror of it, which serves the identical file, and refuses either copy unless its SHA-256 matches the one pinned for Chaquopy's Python 3.13.16-0.
- Removed code: the single `TARGET_URL` constant, replaced by `TARGET_URLS` with the same Maven Central address first.
