---
name: android-providers-menus
description: "Use when changing FormRig's Android app (android/, setup/build_android, backend/formrig_android.py), its language model providers and the Assistant (services/providers.py, routers/assistant.py, ui/providers-prefs.ts, ui/assistant.ts), the keys it stores (services/keys.py over the shared form_secrets.py), the agent dock's OpenCode, Grok Build, Ollama and Termux entries, or the titlebar and menus by platform (src-tauri/src/titlebar.rs, ui/caption-buttons.ts, ui/native-menu.ts)."
license: Apache-2.0
metadata:
  nodemode.author: nodemode-ai
  nodemode.pack-version: "0.17.0"
---

# Android, providers and menus

## Android

- The APK is FormPDF's shell as FormCel carries it: Kotlin in `android/app/src/main/java/ai/nodemode/formrig/`, Chaquopy runs `backend/formrig_android.py` (`start(home, secret_key)`), an Android WebView shows the window. minSdk 34, `arm64-v8a`, `applicationId` `ai.nodemode.formrig`.
- `setup/build_android [VERSION]` builds the window, the Android wheels (`setup/android_wheels.py`: pydantic-core and `frg-py`, the Rust engine module, built with the NDK), stages the engine, window and `assets/clips`, writes the notices and runs Gradle into `release-dist/formrig-[version]-android-arm64.apk`. It stops when `backend/requirements_android.txt` does not pin `frg-py` at the version in `native/Cargo.toml`: bump both together.
- `Termux.kt`, `EngineProvider.kt` and `SecretKey.kt` are the family's shared files; change only their package line. No custom permission in the manifest. `EngineProvider.clear()` runs on stop, a failed start and when the engine thread ends.
- Files come in only as `content:` URIs, copied into `[data]/Inbox` with a 1 GiB cap; saved files go out through `FormrigAndroid.save` and Android's save sheet.
- What cannot run there answers HTTP 501 with a plain sentence from `backend/app/core/android.py`: AI models and cloud rigging, add-ons, the terminal. Agents run in Termux; the dock's Termux tab lists only the ones Termux has.
- The window reads `window.__FORM_PLATFORM__` (`ui/android.ts`): `desktop`, `tablet` (touch-sized) or `phone` (one column). The full menu row stays on every form factor and scrolls sideways.

## Providers and the Assistant

- Stored in the engine's `preferences.json` as `providers` and `assistant`; nine presets (OpenCode at `https://opencode.ai/inference/openai/v1`, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama, LM Studio) and any number of your own. A stored `https://opencode.ai/zen/v1` keeps working.
- Keys go only through `services/keys.py` (names `provider:[id]`; the cloud rigging keys keep their provider id). Never put a key in an environment variable, a log line, a project file or a child process; cloud adapters get theirs as the first line on stdin.
- The Assistant is off by default. Its tools are the window's own commands, run through `commands.run`, so a blocked command stays blocked.
- Local only applies: any provider address but this device's loopback needs it off.

## Titlebar and menus

- Linux and Windows: no decorations, FormRig's own title row (mark, menus, title, window buttons, resize edges). Linux: "Use the desktop's titlebar" is read by `titlebar.rs` before the window is built and takes effect at the next start.
- macOS: the global menu bar only, built from the same command list; no menu row is drawn in any window. The choice is made in `index.html`'s boot script before the first paint.
- One command list (`ui/commands.ts`) feeds menus, shortcuts, the palette, the macOS menu, the Assistant and the Android menu row. Add a command there, never a menu item by itself.

## Checks

- `npx tsc --noEmit` and `npm run build` in `frontend/`; `cargo check --locked` in `src-tauri/`; `backend/venv/bin/python -m pytest` in `backend/`.
- `python3 setup/agents.py sync --check`, then validate `agents/manifest.json` with formadaptor's `scripts/manifest.py` (`problems_of`).
- On this computer the Android engine can be started with a staged copy of `backend/` and `formrig_android.start(home, os.urandom(32))`; the APK itself is built by formcompiler.
