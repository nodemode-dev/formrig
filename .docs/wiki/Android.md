# Android

FormRig for Android (new in 0.17.0) is the same window and the same Rust rigging engine as the desktop app, run inside the app. Chaquopy runs the service's Python (`backend/formrig_android.py`) on 127.0.0.1 with the engine built for `aarch64-linux-android` as the `frg_engine` module (`native/crates/frg-py`), and an Android WebView shows the window. It installs on Android 14 (API 34) and newer, `arm64-v8a` only.

## Layout

| Path | What lives there |
| --- | --- |
| `android/README.md` | The build, the files and what Android does not do |
| `android/build.gradle.kts`, `android/settings.gradle.kts`, `android/app/` | The Gradle project (AGP 8.13.2, Kotlin 2.2.21, Chaquopy 17.2.0, Gradle 8.14.3, Python 3.13 in the app) |
| `android/app/src/main/java/ai/nodemode/formrig/MainActivity.kt` | The WebView, the window key and `window.__FORM_PLATFORM__` before the page's scripts, files in and out, the Termux bridge |
| `android/app/src/main/java/ai/nodemode/formrig/Engine.kt` | Unwraps the secrets key, starts the service once, publishes the engine to `EngineProvider`, clears it when the engine stops |
| `android/app/src/main/java/ai/nodemode/formrig/Files.kt` | `content:` files copied into the data folder's Inbox (1 GiB cap) and saving files out |
| `android/app/src/main/java/ai/nodemode/formrig/Termux.kt`, `android/app/src/main/java/ai/nodemode/formrig/EngineProvider.kt`, `android/app/src/main/java/ai/nodemode/formrig/SecretKey.kt` | The family's shared files, unchanged except the package line |
| `backend/formrig_android.py`, `backend/app/core/android.py` | The service's Android entry and its platform switches |
| `backend/requirements_android.txt` | The service's packages on Android, with the `frg-py` pin at the engine's version |
| `setup/build_android`, `setup/android_wheels.py`, `setup/notices_android.py` | The APK build, the arm64 wheels no index publishes (and Chaquopy's runtime), the APK's notices |
| `frontend/src/ui/android.ts`, `frontend/src/ui/termux.ts` | The window's Android layer and the Termux tab |

## How the APK is built

From the repository root, `setup/build_android [VERSION]` writes release-dist/formrig-VERSION-android-arm64.apk; VERSION defaults to the one in `src-tauri/tauri.conf.json`. It needs Java 17, the Android SDK (`ANDROID_SDK_ROOT` or `ANDROID_HOME`), Node 22 with npm, Python 3.13 as `python3.13` (Chaquopy's build Python must match the app's) and Rust with the `aarch64-linux-android` target. NDK 28.2.13676358 is installed unless `NDK_HOME` names one.

`setup/android_wheels.py` builds the engine module and the other native wheels for arm64 and fetches Chaquopy's Python runtime. Since 0.17.1 it tries Maven Central and then Google's mirror of it, three times each with back-off, and stops the build when a copy does not match the pinned SHA-256 (`TARGET_URLS` and `TARGET_SHA256`).

The APK is signed with the family's release key when `FORMAI_ANDROID_KEYSTORE`, `FORMAI_ANDROID_KEYSTORE_PASSWORD`, `FORMAI_ANDROID_KEY_ALIAS` and `FORMAI_ANDROID_KEY_PASSWORD` are set (`FORMRIG_ANDROID_*` and `FORMPDF_ANDROID_*` are fallbacks), with Android's debug key otherwise. In a release, formcompiler runs the same script as the experimental `android` extra and attaches the APK; see [Releasing](Releasing).

## What works and what does not

Every rigging tool of the engine works: check, markers, skeleton, skin and weights, controls, face, shapes, lip sync, secondary motion, convert, retarget and export. The window reads `window.__FORM_PLATFORM__`: `desktop` on a window at least 1024 dp wide with a mouse or touchpad (DeX, Chromebook-class devices), `tablet` at least 600 dp wide, `phone` otherwise (one column). The full menu row shows on every size and scrolls sideways when narrow.

Not on Android, and the app says so where you would use them: AI rigging models, cloud rigging, add-ons and the dock's terminal tabs, because they run programs of their own, which Android does not let an app start. FormRig's MCP server runs over stdio on a computer only.

**Termux.** The dock has the Assistant, Ollama by its address, and a Termux tab that starts Claude Code, Codex, OpenCode or Grok Build in Termux, listing only the ones Termux has and showing the two setup steps until Termux allows it.

**Opening and saving.** `.frig`, `.frgreturn` and model files open from other apps and are copied into the data folder's Inbox. Every save to the device goes through `ACTION_CREATE_DOCUMENT` (`Bridge.save` in `android/app/src/main/java/ai/nodemode/formrig/MainActivity.kt`), so the person picks the place and name in the system's file picker.

## The contract

1. Android runs the desktop service; platform differences live in `backend/app/core/android.py` and `frontend/src/ui/android.ts`.
2. Keep the `frg-py` pin in `backend/requirements_android.txt` at the engine version; the release commit bumps it.
3. Every save goes through `ACTION_CREATE_DOCUMENT`; never write to shared storage directly.
4. A feature that needs another program must say so on Android, never fail silently.

## Gotchas

- Not run in this repository: the APK on a device and Termux. The first suite release run had 37 Android builds hit Maven Central at once and get HTTP 429, which is why 0.17.1 added the mirror and the hash pin.

## Related

[Architecture](Architecture) · [Agents and MCP](Agents-and-MCP) · [Releasing](Releasing)
