# Manual: Android and touch

FormRig for Android runs on Android 14 and newer on 64-bit ARM devices. It is the same window and the same rigging engine as the desktop app, running inside the app with no account and nothing sent anywhere.

## Installing

Download the APK (formrig-VERSION-android-arm64.apk) from a FormRig release and open it on the device; Android asks once to allow installs from that source. A newer APK installs over the old one.

## The three layouts

FormRig picks a layout from your screen:

- **Desktop:** a window at least 1024 dp wide with a mouse or touchpad (Samsung DeX, Chromebook-class and large-screen Android). The same layout as on a computer.
- **Tablet:** at least 600 dp wide. The same layout with larger, touch-sized buttons and menus.
- **Phone:** one column. The rail becomes a row of buttons at the top, the viewport sits in the middle and the inspector below it. The document name and the zoom buttons are hidden.

On every size the full menu row stays at the top and scrolls sideways when it does not fit.

## Touch in the viewport

- One finger drags to orbit around the model.
- Two fingers pinch to zoom and drag to pan.
- Tap the rail's buttons to switch between Select, Orbit, Markers, Paint weights and Pose controls.

These are the viewport's standard touch controls; they have not been checked on a device for this manual. With a keyboard attached, the shortcuts work as on a computer ([Manual: Menus and commands](Manual-Menus-and-Commands)).

## Opening and saving files

- Open a `.frig` project, a `.frgreturn` file or a model from another app (a file manager, mail, cloud storage) with Open with FormRig. FormRig copies it into its own Inbox (up to 1 GiB) and opens it.
- Save, Save As... and every export first keep the file in FormRig's own storage, and a notice says so with a **Save to device...** button. Tap it and Android's own save screen opens (ACTION_CREATE_DOCUMENT): pick a folder, change the name if you like, and tap Save. A second notice says where it went.

## What is not on Android

AI rigging models, cloud rigging, add-ons (MediaPipe, Rhubarb, OpenUSD) and the dock's terminal tabs need programs of their own, which Android does not let an app start. FormRig says so where you would use them. Every rigging tool of the engine works.

## AI and agents on Android

- **Assistant:** works with any provider from Preferences > Providers.
- **Ollama:** reached by its address (for example an Ollama on your computer on the same network).
- **Termux:** Claude Code, Codex, OpenCode and Grok Build run in the Termux app. The dock's Termux tab lists the ones Termux has and starts them; until Termux allows FormRig to start them, it shows the two setup steps.

## Related

[User manual](User-Manual) · [Android](Android)
