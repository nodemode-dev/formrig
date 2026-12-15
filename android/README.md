# FormRig for Android

The Android app is the same window and the same engine as the desktop app. Chaquopy runs the engine's Python, with FormRig's Rust rigging engine (`native/crates/frg-py`, the `frg_engine` module) built for `aarch64-linux-android`, inside the app on 127.0.0.1; an Android WebView shows the window. It installs on Android 14 (API 34) and newer, `arm64-v8a`.

## Build

From the repository root:

```bash
setup/build_android [VERSION]    # release-dist/formrig-VERSION-android-arm64.apk
```

It needs Java 17, the Android SDK (`ANDROID_SDK_ROOT`), Node 22, Python 3.13 as `python3.13` and Rust with the `aarch64-linux-android` target; the NDK 28.2.13676358 is installed unless `NDK_HOME` names one. Versions: AGP 8.13.2, Kotlin 2.2.21, Chaquopy 17.2.0, Gradle 8.14.3, Python 3.13 in the app.

The APK is signed with the family's release key when `FORMAI_ANDROID_KEYSTORE`, `FORMAI_ANDROID_KEYSTORE_PASSWORD`, `FORMAI_ANDROID_KEY_ALIAS` and `FORMAI_ANDROID_KEY_PASSWORD` are set (`FORMRIG_ANDROID_*` and `FORMPDF_ANDROID_*` work as fallbacks), with Android's debug key otherwise.

## What is here

| File | Role |
| --- | --- |
| `app/src/main/java/ai/nodemode/formrig/MainActivity.kt` | the WebView, the window key and `window.__FORM_PLATFORM__` before the page's scripts, files in and out, the Termux bridge for the page |
| `Engine.kt` | unwraps the secrets key, starts `formrig_android.start` once, publishes the engine to `EngineProvider`, clears it when the engine stops |
| `Files.kt` | `content:` files copied into the data folder's `Inbox` with a 1 GiB cap; saving a file out through Android's save sheet |
| `Termux.kt`, `EngineProvider.kt`, `SecretKey.kt` | the family's shared files, unchanged except the package line |

## Form factors

The window reads `window.__FORM_PLATFORM__ = {os: "android", form}`: `desktop` on a window at least 1024 dp wide with a mouse or touchpad (DeX, Chromebook-class and large-screen Android), `tablet` at least 600 dp wide, `phone` otherwise. Desktop mode is the desktop layout; tablet is the same layout touch-sized; phone is one column. The full menu row shows on every form factor and scrolls sideways when narrow.

## Not on Android

AI rigging models and cloud rigging, add-ons and the dock's terminal tabs run programs of their own, which Android does not let an app start; each says so in the app. Claude Code, Codex, OpenCode and Grok Build run in Termux, started from the dock's Termux tab. FormRig's MCP server runs over stdio on a computer only.
