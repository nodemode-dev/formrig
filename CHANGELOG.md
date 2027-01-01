# Changelog

Versions follow `v*.*.*` with dots. Dates are UTC.

## 0.23.3 · 2027-01-01

A fix release: hair, cloth and joint ranges survive the way through FormRig in GLB and glTF files.

Fixed

- Opening a GLB or glTF file brings its spring bones in: chains, colliders and collider groups. Before, they were read from VRM files only, and any other file lost them without a notice.
- GLB and glTF files carry the spring bones in the form other apps read. Before, they sat in a part of the file that only FormRig knows, so hair and cloth hung still everywhere else.
- Custom properties on joints and other nodes stay in GLB, glTF and VRM files and in projects, and follow a renamed joint. FormCharacter keeps its joint ranges there, and they were lost.
- An FBX names its texture files from its own folder. Before, it also held the full path on the computer that wrote it, with the name of the home folder.

## 0.23.2 · 2026-12-25

A fix release: your work survives a cancelled save, joint edits, imports and exports.

Changed

- Import clip and Retarget list only the motion files FormRig reads: FBX, BVH and AMC. GLB and glTF were offered and always ended in an error.
- Two joints can no longer be given the same name.
- An import says in a notice what the file holds that FormRig does not keep, such as a second skin.
- New clips with a name that is taken get a number.
- Engine: the form3d pack moves from 0.14.0 to 0.17.3. Skeletons with the joint names of the Momentum Human Rig are recognised for VRM and the range of motion clip.

Fixed

- Choosing Save when FormRig asks about unsaved changes keeps the character open when the save dialog is cancelled or the save fails. Before, it was closed unsaved.
- Renaming a joint keeps its animation, springs, controls and retarget chains. Before, the joint stopped moving in every clip and the next save dropped its keys.
- Paint layers stay as they were when a project is saved and opened again. Before, the next edit could put every layer on twice and lose the weights under them.
- Removing a joint keeps paint layers and joint locks on the right joints. Before, paint could move to another joint and the project could refuse to save.
- Materials of GLB, glTF and VRM files keep cut-out and blended transparency, two-sided faces, metallic and roughness in projects and in GLB, glTF, VRM and game exports. Before, hair cards came out solid and metal looked like plastic.
- Roll, Move, Mirror, Reparent, Remove and building the skeleton again no longer bend the clips that were already there. A skeleton built again starts without the old paint layers and locks.
- Fix Scale, Facing, Up and Origin take the clips, the placed markers and the face landmarks along. Before, playing a clip threw the character back to its old size, place or direction.
- Two shoes, eyes or gloves that share one mesh both stay in place when a skeleton is built or bound, and a mirrored one is no longer inside out. Before, one jumped onto the other.
- glTF animations keep their hip movement when position and rotation have different keys, and stepped keys hold until the next one.
- An FBX saved in the middle of a pose comes in with its mesh on the skeleton.
- BVH clips written by Blender stand on the ground. Before, the character hung in the air by the height of its hips.
- Clips from the Motion library hold the head, eyes and jaw as the clip does, whatever joints lie under the head. Before, some characters looked up.
- FBX exports of clips with few keys move as they do in FormRig.
- An imported VRM keeps its own author, permissions and licence on export. Before, it was written with the ones used last on this computer.
- Convert, Rename also renames scale animation, pistons, eye aim, limb up objects and edited retarget chains, and exports for Unity, Unreal and Mixamo hold the scale animation again.
- Every return from Unity or Unreal is announced and read afresh, not only the first. One return with an odd date no longer stops the panel from loading.
- Two characters whose names look alike or use another alphabet no longer replace each other's file when sent to another app.
- Save goes to the file that is open, also after another app opened it, after Save As and undo, and after an undone import.
- When two clips have the same name, the one you choose stays chosen and is the one that is posed. Renaming a clip keeps its lip sync.
- glTF files that name other files with accents or special characters open.
- Installing an add-on or an AI model on a computer without Python says what to install, and on Linux they run with the system's own libraries.
- The manual says that an import can be undone.

## 0.23.1 · 2026-12-23

A small fix release.

Fixed

- Right-clicking the window no longer opens the browser's menu (Back, Refresh, Save as, Print). Text fields and the terminal keep Cut, Copy and Paste, and a right-click on a theme in Preferences still adds it to the favorites or removes it.

## 0.23.0 · 2026-12-23

The window lines up with the rest of the Form family, a start that goes wrong says why, and one command runs the MCP server.

Added

- Agents: `formrig run mcp` starts the MCP server from the launcher, the installed app and its engine, with no window open. `run mcp --check` prints the app, its version and the number of tools, then ends. `formrig mcp` and `--mcp` do the same.
- Preferences: all 26 themes of the Form family, in the same order in every app; FormRig's own are under More looks.
- Preferences: Workspace has "Show agent dock tour again". The tour now shows once, the first time the agent dock opens, and has a Skip button. It does not come back after a restart or an update.
- Home: the side panel can be sized with the keyboard, and a double click on its edge puts the width back.
- The engine writes a log, `formrig-engine.log`, in the Logs folder of FormRig's data folder.

Changed

- Every list in the window is FormRig's own, in the colours of the theme, instead of the one the system draws.
- The Preferences button is the family's gear and is the last button of the title row.
- Windows: the engine is installed as a folder of files instead of one file that unpacked itself at every start.
- The start window has the family's dark ground, and its bar runs through the colours of FormRig's mark.
- Preferences: the section tabs answer to the arrow keys, Home and End.

Fixed

- The window no longer waits for ever for an engine that does not start, and no longer closes without a word when the engine is missing. After 90 seconds at most it says what went wrong, with the engine's last lines and where its log is.
- The theme, the panel sizes and other window choices are kept when FormRig is closed and opened again.
- Windows: two ways a start could hang are closed. The engine no longer asks a Windows service (WMI) that may never answer, and nothing it loads or starts can wait on the pipe to its window, which stopped FormWav on one PC. A rigging model you install yourself is protected the same way while it works. None of this was reported for FormRig.
- Keys: opening FormRig or its Preferences no longer opens the system's password store. It is asked only when a key is saved, removed or used.

## 0.22.0 · 2026-12-21

Fixes from the round 4 review of the motion library, face controls and game export: characters on the Momentum Human Rig skeleton work with the motion library, and the panels, dialogs and sections behave.

Fixed

- Motion library on MHR characters: the convention detector knows the Momentum Human Rig names (`root`, `c_spine0` to `c_spine3`, `c_neck`, `c_head`, `l_upleg`, `l_uparm`, `l_wrist` and the rest), so the characters FormFabric and FormCharacter make are found in the Check tab, fill the Retarget chains and can take library clips, idles and loops. Game export maps them through the same table.
- The Motion library, Retarget and pose Library panels sit on their own layer under dialogs and lists: the add-on licence dialog shows above the panel with its Accept button, and the Category list opens above it.
- The Motion library panel is as tall as its content and never covers the button that opened it; before the add-on is installed it shows no empty list. The category column is aligned, the reason a greyed Retarget cannot run is shown under the options, Idle and Loop use the Name field, and with Plant feet off the result says so instead of counting plants.
- The command palette finds commands by their group, and lists Retarget from Motion Library (opens the panel) and Loop Clip; searching "motion" finds Procedural Idle.
- Opening another character resets the VRM meta Name, the Face controls and Eye motion fields and status, and the Game export readout to the new character. Game export is the last section of the Export tab, and toggles in the Face controls and Game export sections say On or Off.
- Preferences section names (Rigging Defaults, File Handling, AI Models) are translated in every language, and inspector tabs wrap onto a second row instead of cutting long names.
- The lip sync lane note stays on one line.

## 0.21.0 · 2026-12-21

The Export tab gets Game export: one GLB on a reduced humanoid skeleton with at most 4 joints per vertex, sparse morph targets and the clips you choose.

Added

- Game export: a section at the end of the Export tab. Options are Clips (none or all), Frame rate, Morph targets, Keep pose and Textures. Check builds the file in memory and shows the joints written of the character's joints, the influences per vertex before and after, the morph targets with the share of data stored, the size and any warnings; Export writes it. The command Export for Games... in the palette does the same.
- What the file holds: up to 55 joints in the humanoid naming that Unity and Unreal map by themselves (Hips, Spine, Chest, Neck, Head, arms, hands, fingers, legs, feet, toes, jaw and eyes); the skin weights of merged joints added to the joint they merge into and every vertex reduced to 4 joints that sum to 1; morph targets with deltas under a micrometre dropped; the bind pose or the pose the document holds; clips as animations; materials with their PNG and JPEG images. Units are metres.
- Commands and tools: `export.game.plan` (read only) and `export.game.run` (MCP tools `export_game_plan`, `export_game_run`); 191 commands in all. Both take `clips` (names, indices or `all`), `fps`, `morphs`, `morph_epsilon`, `keep_pose` and `textures`. The report is read back from the written file, so the influence counts, weight sums and morph counts are what the file holds.
- Characters whose joints the chain map does not cover but that carry the names of the Momentum Human Rig or MPFB2 skeletons are mapped by those names; anything still missing of the 15 joints the humanoid avatars need is a warning that names `anim.retarget.chain.set`.
- Languages: the new section and command are translated into every language FormRig ships.

Changed

- Engine: the form3d pack moves from 0.13.0 to 0.14.0 for the new `form3d-export` crate (which brings `frg-groom`, `frg-look`, `frg-measure` and `frg-mouth` into the build without FormRig calling them) and the new `frg-gameexport` crate converts the open document for it. `NOTICE`, `THIRD-PARTY-NOTICES.txt` and `LICENSES.md` carry the pack's new Alembic and game skeleton statements and the new package counts (99 packages, 37 of them the owner's own).

## 0.20.0 · 2026-12-21

The Face tab gets face controls and eye motion: set an expression on the 72 controls of the face rig, and make a clip of looking, blinking eyes.

Added

- Face controls: a section of the Face tab with 18 built-in expressions (smile, grin, frown, surprise, fear, anger, disgust, sadness, contempt, kiss, blow, wide open, squint, blink, wink left, wink right, pout, sneer left), Amount, Mirror and Replace, and Reset. It works on characters that carry the face rig's controls as morph targets, such as characters made in FormFabric or FormCharacter, and says so when a character does not.
- Eye motion: a section of the Face tab that makes a clip of eyes that look around and blink, from a seed, a length, how often to blink and how often to look away. The same seed gives the same clip. Each eye turns its joint and drives the lid, look, cheek and squint shapes the character has, either the face rig's controls or ARKit shapes (for example the ones Generate shapes makes).
- Commands and tools: `face.rig.state`, `face.rig.set`, `face.eyes.target` and `face.eyes.motion` (MCP tools `face_rig_state`, `face_rig_set`, `face_eyes_target`, `face_eyes_motion`); 189 commands in all. `face_rig_set` also takes values from a face tracker in ARKit or FACS names, and `face_eyes_motion` takes every setting of the generator and a point for the eyes to follow. The rigging skill tells agents how to use them.
- Languages: the new sections are translated into every language FormRig ships.

Changed

- Engine: the form3d crate `frg-facesolve` joins the build for the face rig's control table, poses and tracker naming, and the new `frg-facerig` crate joins it and the eye motion generator of `frg-face` to FormRig's document. The form3d pack stays at 0.13.0.

## 0.19.0 · 2026-12-21

FormRig gets a motion library: 471 walk, run, idle, sit, talk, gesture and other clips that retarget onto your character in one click, with the feet kept on the floor.

Added

- Motion library: a button after Retarget in the workspace opens a panel that lists the clips by name and category, retargets the chosen one onto the open character as a new clip, makes a looping idle from a stance, and makes a looping copy of a clip. Options: keep or remove the root's travel (in place), body IK and plant feet; the command also takes a point for the head to look at.
- Add-on: the clips come from the form3d-motion pack (Microsoft Rocketbox, MIT, 82 MB). It is downloaded after you accept its licence, never while Local only is on, checked against its SHA-256 and kept in the data folder. `./formrig motion fetch` installs it from the command line, and `FORM3D_MOTION_ARCHIVE` points it at a local copy.
- Commands and tools: `motion.library`, `motion.library.record`, `motion.target`, `motion.library.retarget`, `motion.idle` and `motion.loop` (MCP tools `motion_library`, `motion_library_record`, `motion_target`, `motion_library_retarget`, `motion_idle`, `motion_loop`); 185 commands in all. The rigging skill tells agents how to use them.
- Characters whose joints are not named like a standard skeleton work through the retarget chains: give the legs, spine, neck and head to `anim.retarget.chain.set` and the library uses them.
- Languages: the panel is translated into every language FormRig ships.

Changed

- Engine: form3d moves from 0.1.0 to 0.13.0, which adds the `frg-body`, `frg-pose` and `frg-motion` crates; the new `frg-motionlib` crate joins them to FormRig's document.
- Notices: `NOTICE`, `LICENSES.md` and `THIRD-PARTY-NOTICES.txt` add the Momentum Human Rig joint limits (Apache-2.0, Meta) that `frg-pose` carries, and the Rocketbox licence for the add-on.

## 0.18.1 · 2026-12-20

Files saved and exported by FormRig name FormRig's own version again. In 0.18.0 they named 0.17.1, the version of the shared engine crates.

Fixed

- Saved `.frig` projects record the FormRig version that saved them in `app_version`, and exported glTF (`asset.generator`), VRM (`exporterVersion`) and FBX (`Creator`) files say `FormRig 0.18.1` (`FormRig-0.18.1` in VRM).
- The engine reports FormRig's version from `system.version`, the tool catalogue and `frg_engine.version()`, and so does the service's health check.

Added

- The form3d engine pack version is recorded beside it: the new `engine` field of a `.frig` manifest (`{"name": "form3d", "version": "0.1.0"}`), `engine` in `system.version`, `form3d` in the catalogue, `frg_engine.form3d_version()`, and `engine.form3d` in `/api/health`. It is read from `native/form3d.json` when the engine is built.
- Every older project opens exactly as before: opening still reads only the project format `version`, and older FormRig versions ignore the new field.

FormRig's shared engine crates now come from form3d, the Form family's 3D engine pack, so every Form app with characters builds on the same rig, skin and face code. Nothing changes in how FormRig works.

Changed

- Engine: the document, skinning, weights, controls, face and morph crates (`frg-core`, `frg-drive`, `frg-skin`, `frg-weights`, `frg-control`, `frg-face`, `frg-facefit`, `frg-morph`, `frg-anim`, `frg-analyze`, `frg-rig`) are no longer kept in this repository. The engine build downloads form3d 0.1.0 from formai-binaries, checks it against the SHA-256 in `native/form3d.json`, refuses it on any difference, and unpacks it to `vendor/`. `FORM3D_ARCHIVE` points at a local copy instead; `./formrig engine fetch` runs that step alone. CI and the Android build fetch it the same way.
- Tests: FormRig's tests of those crates run unchanged from `native/form3d-tests`.
- Engine version: the crates keep their own version, 0.17.1, so the engine version FormRig reports, saves in `.frig` projects and writes into exported glTF, VRM and FBX files stays 0.17.1 while the app is 0.18.0.
- Notices: `NOTICE`, `LICENSES.md` and `THIRD-PARTY-NOTICES.txt` name the pack, and the face template's credits are read from it.

## 0.17.1 · 2026-12-16

A small fix release.

### Fixed

- The Android app builds again: the build fetches Android's Python runtime from a second source when the first is busy, and checks that both serve the same file.

## 0.17.0 · 2026-12-15

FormRig comes to Android, gains language model providers and an Assistant that runs its own commands, adds OpenCode and Ollama to the agent dock, and draws its own titlebar on Linux and Windows.

Added

- Android: FormRig for Android 14 and newer (64-bit ARM), the same window and the same Rust rigging engine running inside the app. On a large screen with a mouse it is the desktop layout, on a tablet it is touch-sized, on a phone it is one column, and the full menu row stays on every size. `.frig`, `.frgreturn` and model files open from other apps, and anything you save or export can be saved to the device. AI rigging models, cloud rigging, add-ons and the terminal say plainly that they are not available on Android; every rigging tool of the engine works.
- Android: the agent dock has the Assistant, Ollama by its address, and a Termux tab that starts Claude Code, Codex, OpenCode or Grok Build in Termux, listing only the ones Termux has and showing the two setup steps until Termux allows it.
- Providers: Preferences, Providers with OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama and LM Studio ready to use, and any OpenAI-compatible provider of your own with its key and model, typed or picked from its model list. OpenCode uses its current address and picks the right endpoint for each model; a saved older OpenCode address keeps working.
- Assistant: a tab of the agent dock (Window, Assistant) that runs FormRig's own commands, the ones in the menus, with the provider you chose. You see each change in the window and can undo it. It is off until you turn it on in Preferences, Providers.
- Agents: OpenCode and Ollama join the dock, its More agents list and the Install commands. OpenCode tabs reach FormRig's tools; Ollama tabs run the model chosen for Ollama in Providers. `./formrig agents install` also sets up OpenCode.
- Linux and Windows: FormRig's own titlebar with its mark, the menus, the title, and minimise, maximise or restore and close, with edges to resize the window. On Linux, "Use the desktop's titlebar" in Preferences, Workspace puts the desktop's titlebar back with the menus in a row under it, from the next start.
- Send to: FormCraft, FormFabric and FormSurface are found where FormPortal installed them, its custom apps folder included, and the send pane says when one is not installed.

Changed

- Grok is shown as Grok Build everywhere.
- Languages: Providers, the Assistant, the Termux and Ollama tabs, the Android notes, the titlebar setting and the new Install commands are translated into every language FormRig ships.
- macOS: the menus are only in the menu bar at the top of the screen; the setting to move them into the window is gone.
- Keys: your cloud rigging keys and provider keys are kept in the system password store first; only where there is none, in an encrypted file readable only by you whose key is kept in your config folder, never beside it. A key an earlier FormRig kept in a plain file is moved into the store and the plain file removed. Cloud rigging models get their key directly, never through their environment.
- Agents: `agents/manifest.json` follows the family's manifest format, listing every MCP tool, so FormPortal, FormMCP and FormSkills read FormRig's tools correctly.

Removed

- The "Custom title bar" and "Menus in window" settings, replaced by the titlebar described above.

## 0.16.1 · 2026-12-11

0.16.0 was never published: its desktop builds stopped before bundling. 0.16.1 carries everything below.

Fixed

- Desktop builds: the desktop shell moves to Tauri 2.13 to match the window's Tauri packages, which had moved to 2.13 on their own. Tauri's build refuses a shell and a window on different Tauri releases, so the macOS, Linux and Windows builds of 0.16.0 all stopped. On Linux the shell's WebKitGTK binding moves with it.

## 0.16.0 · 2026-12-11

The FormAI suite release: Grok joins the agents, every agent program installs from the dock, Windows starts no longer trip over the command interpreter, and the interface gains a size setting, the family's themes and a Linux menu entry.

Added

- Agents: Grok (xAI's `grok`, Grok Build) is the fifth agent program beside Claude Code, Codex, Cursor and Antigravity. The dock opens it in a tab of its own folder whose `.mcp.json` carries FormRig's tools (private to you, other entries kept, taken out when the tab closes). `FORMRIG_GROK_BIN` points at a copy the finder does not see.
- Agents: Install buttons. A program that is not on the computer has an Install button in the dock's More agents list (and in Claude Code's not-installed note) that runs its maker's official installer in a new terminal tab, with the command shown; when it finishes, the dock looks again and opens the program. The command palette has Install Claude Code, Install Codex, Install Cursor, Install Antigravity and Install Grok.
- Dock: the shared dock module 2.3.0, which opens on Claude Code when it is installed.
- Interface size: Preferences > Interface > Interface size with 75, 90, 100, 110, 125 and 150% and a custom value from 50 to 200%. View has Zoom In, Zoom Out and Actual Size on Ctrl or Cmd with `=`, `-` and `0`. In the desktop app it is the window's own page zoom, so text stays sharp, and it is applied before the window paints.
- Themes: FORM-DARK and AMOLED Black join the theme list, which now offers 26 themes (nine light). New users start with FORM-DARK and FormRig's pink accent `#de72ba`. Existing users keep their saved theme and accent and can switch at any time; Deep Ocean, Rose Noir, Terminal Green and High Contrast leave the list but still apply, and still show, for anyone who chose one.
- Themes: text on the accent colour (primary buttons, the selected Preferences tab, Install buttons) turns black or white by contrast, so it stays readable on any accent.
- Linux: the AppImage adds itself to your applications menu, with its icon, the first time it starts, says so once with a Remove button, and Preferences > General > Startup has a switch to turn this off at any time.
- Home: the side panel reads FormRig by nodemode.ai.

Changed

- The engine now listens on 8370, was 8270, and the development window on 5370 (HMR 5371), was 5270 (5271), so FormRig and FormEncoder can run at the same time. `FORMRIG_PORT` and `FORMRIG_FRONTEND_PORT` still override. The installed app picks a free port as before, and FormRig's MCP entries use stdio, so no saved setting needs to change.
- The shared agent finder is 1.2.0: Grok, Cursor's Windows installer, and short names for program and file paths with spaces on Windows.

Fixed

- Windows: Claude Code starts when the command interpreter would refuse its words (a spaced install path, a first prompt with `&`, `%`, quotes or several lines): its instructions go in a private file, paths take their short names, and a first prompt that still cannot pass is typed into the tab once it is ready.
- Windows: the terminal tab starts your shell when COMSPEC is quoted or missing, and the installer ends a running FormRig engine before it replaces or removes its files.
- Linux AppImage no longer crashes at start on Wayland desktops; it uses the system's Wayland libraries when present; FORMRIG_BUNDLED_WAYLAND=1 keeps the AppImage's own copies; deb, rpm and Flatpak are not affected.
- Agents: a prompt sent to a running Claude Code tab arrives as one paste instead of one line at a time.
- Licences: THIRD-PARTY-NOTICES.txt and LICENSES.md cover the uvicorn 0.55.0, @tauri-apps/api 2.13.0 and zip 9.9.0 updates, so the notices check passes again.

## 0.15.2 · 2026-12-03

Dependency updates, with the licence notices that ship in every package brought up to date.

- Engine: fastapi 0.163.1 to 0.165.0, and on Windows pywinpty 3.0.5 to 3.1.2 (the dock's terminals). The test-only packaging pin moved from 26.3 to 26.4.
- Engine module: the zip crate 9.6.1 to 9.8.2.
- Interface build tools (not shipped): @tauri-apps/cli 2.12.5 to 2.12.6 and vitest 5.0.5 to 5.1.1.
- Licences: THIRD-PARTY-NOTICES.txt was regenerated with `python3 setup/notices.py` and carries the upstream licence texts of the new fastapi, pywinpty and zip versions, plus the versions a fresh install now resolves for opentelemetry-api (1.45.3) and, on Linux, cryptography (51.0.0). LICENSES.md lists the same versions.
- Checked: the notices check, the type check, 853 interface tests, the production build, npm audit, clippy, 145 native tests, the engine module built with maturin and its self check, 955 engine tests, the translation check, the shell syntax check, the text check and the desktop shell cargo check pass on macOS. Not run: the desktop build and the apps on Windows and Linux.

## 0.15.1 · 2026-11-30

A small fix release for Windows. 0.15.0 was never published, so this release also carries everything listed under 0.15.0 below.

- Windows: the app builds again. The step that packs the engine stopped with "unrecognized arguments" because the licence notices file and the option after it ran together into one argument.

## 0.15.0 · 2026-11-30

- Menus: a menu from the menu bar always opens just under its name and is at most three quarters of the window tall; the rest scrolls. Before, a menu taller than the room under the bar, such as View in a short window, opened at the top of the window and covered the menu bar.
- Menus: submenus such as Send to stay under the menu bar and take the same height limit, and still open beside their row.
- Menus: a menu that is cut off fades out at its bottom and shows a small pill with a down arrow while more rows are below. At the last row the hint fades away, and it comes back when you scroll up. A menu that fits shows nothing.
- Menus: a menu opened at the pointer keeps opening there, also stays under the menu bar and takes the same height limit and hint.
- Preferences, General, About FormRig shows the full third-party licence texts, and every package carries them in THIRD-PARTY-NOTICES.txt beside LICENSES.md.
- Agents on Windows: pnpm and bun shims start their program directly, and script names are read the way Windows opens them.
- Checked: the type check, 853 interface tests and the production build pass on Linux; the bar menus and a submenu were measured in headless Chrome with the CPU slowed 4 times at 1280x800, 1000x480 and 800x320. Not run: the desktop build, the macOS window with Menus in Window, and the engine and native tests (no engine code changed).

## 0.14.5 · 2026-11-29

- Agents on Windows: Claude Code, Codex and the other agent tabs that npm installs as `.cmd` or `.bat` files now start their program directly, so prompt text reaches it unchanged. A script that still has to run through the command interpreter refuses words holding characters the interpreter would treat as part of the command, and says to pass long text through standard input or a file instead.
- Agents on Windows: the node program used for such a tab is only taken from a `node.exe` in a full folder path, never from a relative or current folder entry.
- Agent link: another app opening a `.frig` project without the window token is refused while the open project has unsaved changes, so that work is not lost. Imports are unchanged and can still be undone.
- Agents: the MCP server of the installed app lists the bundled motion clips, the same list the window shows.
- Engine: when the app closes, the engine tidies up before it exits, removing its engine file and closing terminals.
- Unreal and Unity: a left-over engine file from a closed FormRig no longer stops them from starting the app.
- Checked: clippy and 145 native tests, the type check, 853 interface tests, the production build, 927 engine tests, the translation check, the agents sync check, the shell syntax check and the text check pass on macOS. Not run: the desktop build, the Unity and Unreal plug-ins in their editors, and the agent tabs on Windows.

## 0.14.4 · 2026-11-28

- Workspace: primary buttons, the Import call to action and finished-step badges show white text on a darker orange, 5.31:1 at rest and 5.80:1 on hover. The accent colour and the theme profiles are unchanged. With a very light custom accent chosen in Preferences the text can fall below 4.5:1.
- Licence notices: LICENSES.md and NOTICE say why the OpenTelemetry API package is installed (the web framework requires it), that FormRig never imports or configures it, and that with no SDK or exporter installed it records and sends nothing.
- Checked: type check, 853 interface tests, the production build, 878 engine tests, the translation check and the text check pass on Linux; the buttons were looked at in the built app in four themes. Not run: the desktop build and the window with a model loaded.

## 0.14.3 · 2026-11-28

- Translations: the two interface strings added in 0.14.2 and the three added here are in every language table, so the translation check passes again.
- VRM: opening a VRM 1.0 file keeps its humanoid bone map, expressions, spring bones and colliders, and its meta, look at and first person settings, so exporting it again writes them back. Opening a VRM 0.x file keeps its humanoid bone map and blend shape groups. Anything that cannot be kept is listed as a warning when the file opens.
- Springs: Bake Springs writes spring chain, grid and jiggle motion into a new clip, over a clip or a still hold, with an optional warm-up. FBX, glTF and the Unity, Unreal and Godot profiles carry that clip. The bake does not make a loop, and colliders and spring settings are not exported.
- Agents: Save Project, Export Model, Export With Profile and Export Weights no longer replace an existing file unless the call sends `overwrite: true`. Saving a project back to its own file still works.
- In the browser, Save As, Export and Export Weights ask before replacing a file. The desktop file dialog already asks.
- Export: the Unity, Unreal, Godot, Mixamo, VRChat, Blender, Maya and USD profiles show "Not yet verified in" their target, and a clean check on one of them reads "Passes FormRig's own checks".
- Every package carries the LGPL 2.1 text as `licenses/LGPL-2.1.txt`, for the WebKitGTK, GTK and libsoup libraries the AppImage includes. NOTICE and LICENSES.md say which package carries them.
- The "engine not built" message says to run `./formrig install`.
- Checked: clippy and the native tests, the engine rebuilt, the engine tests, the type check, the interface tests, the production build, the translation check, the shell syntax check and the text check pass on Linux. Not run: the desktop build, an export or a baked clip opened in Unity, Unreal, Godot or Blender, a grid bake, and the window in a browser.

## 0.14.2 · 2026-11-28

- FormRig is released. The README says so, carries the current description, and ends with a note that it is still being developed and tested.
- Export: BVH is in the File menu, the command palette and the Export tab, beside GLB, glTF and VRM. Opening a `.bvh` adds it as a motion in Retarget and says so.
- Export: where USD is listed, it says it needs the OpenUSD add-on while that add-on is not installed.
- AI models: the "Stub rigger" test adapter is no longer listed. Developers get it back with `FORMRIG_DEV_ADAPTERS=1`.
- Lip sync: Audio2Face-3D is no longer offered, because it cannot run yet. A project saved with it falls back to Basic.
- Workspace: primary buttons and finished-step badges show black text on the accent, 7.49:1 where white was 2.80:1.
- The desktop splash uses FormRig's own colours. The scrollbar styles load last.
- Agents: Export Weights, Save Project, Export Model and Export With Profile are marked as tools that can replace a file. Export Model refuses a path whose extension does not match the format.
- Agents: before the engine is built, the server lists one setup tool that says to run `./formrig install` and that the first run takes several minutes. Before, listing tools failed with an internal error.
- Install: `./formrig install`, `build_app` and the desktop scripts install the frontend from the lockfile, so the working tree stays clean.
- CI: `npm audit` stops the check on high and critical advisories only.
- Docs: BVH, USD, springs, the engine export profiles and the 11 bundled motion clips are described as they are. LICENSES.md is recounted from the lock files.
- Checked: clippy and 145 native tests, the engine rebuilt, 878 engine tests, type check, 853 frontend tests and the production build pass on Linux. Not run: the desktop build, an export opened in Unity, Unreal, Godot or Blender, and the window in a browser after these changes.

## 0.14.1 · 2026-11-25

- Home: an open terminal dock is no longer covered by Home; Home ends above it.
- Home: file names in the lists are no longer translated when a language other than English is chosen.
- Adapters: a bundled recipe whose manifest is not an object, or whose licence notes are malformed, is left out instead of stopping the recipe list.
- Native tests: two tests build their document in one expression, so `cargo clippy --all-targets -D warnings` passes again.
- Checked: the dock and Home were run in Chrome against the live engine, also with the CPU and network throttled: nothing shifts when the dock opens, and Alt, Alt with a letter and F10 typed in a terminal open no menus.

## 0.14.0 · 2026-11-25

- Terminal dock: the Form family dock (2.2.1) arrives, with terminals and Claude Code, Codex, Cursor and Antigravity tabs under View, its place reserved before first paint. The engine gains the terminal routes behind the window guard; a terminal size out of range is clamped.
- Agents: `./formrig agents install` writes the MCP entries for Claude Code, Codex, Cursor and Antigravity and installs the skills; `agents sync` keeps the mirror and manifest in step.
- Home: the family layout, with Open rig and Agents groups, Local only, a side panel you can resize and hide, and placeholder cards while lists load. Files dropped on Home are now imported, and its strings are translated in all 27 languages.
- Tests: 849 interface tests (vitest), 874 engine, adapter and script tests (pytest) and integration tests in 23 native crates (cargo), run by `./formrig test` and in CI. `docs/TESTING.md` says how.
- Repository: a code of conduct, a contributing guide and a security policy.
- Menus: Alt, Alt with a letter and F10 typed in a terminal no longer open the app menus.
- Fixed: a malformed model manifest is skipped instead of stopping discovery; a malformed joint or weights file is reported as a bad outcome; a bring-your-own recipe with bad licence notes is reported; repeated joint names stay unique; an unknown limb kind falls back to humanoid; a collapsed bone axis no longer carries the previous bone's rotation into the skinning texture.
- New requirements: `@xterm/xterm` 6.0.0 and `@xterm/addon-fit` 0.11.0; `ptyprocess` and, on Windows, `pywinpty`. Recorded in `LICENSES.md` and `NOTICE`.

## 0.13.2 · 2026-11-04

- Repository: the README follows the Form family template, with fresh screenshots in `docs/images`.

## 0.13.1 · 2026-11-03

- Icons: the unified v3 app icon for the desktop icon set, the web favicon and the startup splash.
- Repository: gbarnai co-owns the repo through CODEOWNERS.

## 0.13.0 · 2026-11-03

- Add-ons: every add-on and model consent dialog lists each licence part (name, licence, what it covers, link) instead of one licence. MediaPipe installs in two steps with `opencv-contrib-python-headless` and exact pins: 371.5 MB against 408.0 MB, no Qt, and identical landmarks (478 points on the same 6 of 8 Michelle views, largest difference 0.0). FFmpeg (LGPL-2.1), OpenBLAS, libgfortran and OpenSSL are still in that environment and are listed. An install from 0.12.0 keeps working and says how to get the smaller set. Rhubarb lists its MIT, BSD, Boost and WTFPL parts.
- Make-It-Animatable is now a recipe you set up yourself, like UniRig, SkinTokens, MagicArticulate and Puppeteer, so FormRig's own installer never fetches Blender's `bpy`. Its recipe builds exactly `fvcore` and `iopath` from source (both pure Python, published only as source), which was the 32 percent failure; the rest stays binary only. The Models panel lists all five recipes with their install line.
- Layers: Add (signed correction values from -1 to 1) and Replace influences (the layer owns a set of joints) join Over. 72 random mixed stacks of 2 to 5 layers sum to 1 within 1.28e-7; Over stacks equal 0.12.0 exactly; merge down stays exact for two Over layers and refuses other pairs with a note to flatten. Modes and joint sets are kept in `.frig` and FormRig weight files; older files open as Over.
- Weight files: export writes Maya JSON beside Maya XML, with Decimals and Skip weights below; XML to JSON to XML differs by 0.0.
- Round trip: an FBX from Unity or another tool that splits hard edges no longer reports the unedited half of an edge pair (4 false positives to 0 on Xbot and Michelle; 40 pairs: 86 reported to 46, all real); Apply writes the row to both halves. The Received edits card wraps long values instead of cutting them off.
- Secondary motion: a cloth grid snapping from rest stays under the 5 percent spread limit (sneak pose 7.93 to 3.50 percent); clips that never spiked are bit identical.
- Desktop: the hop was proved in a Linux build: a return file reaches the running app in 0.55 to 0.68 s through the file association or a second launch; a relative path on the first launch now works.
- Agents: new `layers.signed`; `layers.create` and `layers.set` take `mode` and `influences`; `layers.get` takes `joint`; `weights.export` formats `maya_xml` and `maya_json`; `roundtrip.inspect` reports `rows.twins_following`; `GET /api/models/recipes`; add-on listings carry `license_parts`.

## 0.12.0 · 2026-11-03

- Round trip: Unity (Tools > FormRig > Send Edits Back) and Unreal (`formrig_gof.send_back()`) write a GLB, a `.frgreturn` manifest and a `gof.json` entry that carry the id of the FormRig send. FormRig matches the file to its document, fits scale and axes, and the Export tab's Received edits card lists what changed (weight rows by joint with a size histogram, joints added or renamed, shapes) with Review again, Apply edits (one undo step) and Ignore; a re-meshed return applies by transfer. Measured on Xbot and Michelle: 8 of 8 simulated editor exports reported exactly the 10 edited rows, 0 false positives, 0 missed; no edit reports 0 rows. A `.frgreturn` opens the running desktop app (single instance, open event) and `engine.json` lets the editor scripts find a running FormRig; a dropped file raised the card in 0.60 s. Neither editor was available; the C# was compiled with `mcs` and run on stand-in data.
- Paint layers: a Layers panel stacks weight layers with opacity, masks, merge down and flatten, stored losslessly in `.frig` and flattened in every export. An empty layer changes nothing (0.0), a random five layer stack matches an independent computation to 5.9e-8, flatten and reopen keep the composite. Only the Over mode ships.
- Weight files: export `.frweights.json` or a glTF with weights; import FormRig files, Maya deformerWeights XML and Maya JSON, matching vertices by number, position or UV and joints by name, path, namespace or order, with a policy for missing joints. Export then import on Xbot differs by 0.0, also by position on a shuffled copy. The Maya XML layout is unpublished and was reconstructed; try it on your own export.
- Blend mask: a painted per vertex mask mixes dual quaternion and linear blend in parallel from the same rest vertex (mask 0 equals linear blend and 1 equals dual quaternion exactly), used by bakes, correctives and the live preview (Blend mask mix, 200 toggles link no program), carried in GLB and glTF extras. It is built inside the deformer patent rules; the wiki says why, and it is not legal advice.
- Export: Armpit repair gains Fit weights, which chooses the armpit weights so the dual quaternion result keeps volume and edges; Automatic now meets volume 0.90 to 1.10, shortest edge 0.6 and longest 1.6 with no flips on all eight sides (Michelle and Soldier at 45 and 30 degrees, plain: Michelle 45 shortest edge 0.49, Soldier 45 0.40). The Horse reference pose has no hip edge above 1.6 (2 at up to 2.38 before).
- Retarget: the Fox stance duty reaches 0.55 on the Walk (0.27) and 0.33 to 0.36 on the Run (0.06 to 0.14) with slide 0.0 after planting. Document units are stored in `.frig` (set on import from the file or the skeleton's size, editable in the Check tab) and every retarget and export report reads them instead of a leg length guess.
- Convert: name tables corrected to the vendors' lists; a status of Verified, Verified core, Recalled or Read from file; new Character Creator 5 convention; VRM 0.x thumbs map in full (52 of 52, was 50); HumanIK, Rigify and Auto-Rig Pro extras are known extras, not unknown (HumanIK 9 unknown to 0).
- Advanced limbs: FABRIK drag applies the twist ramp, so the twist limit engages on a chain built to twist (52.5 degrees at limit 180, 45.0 at 45, 20.0 at 20). Face: the mouth of a head without a lip slit is placed from face proportions (Soldier mouth height error 2.00 to 0.24 cm, chin 4.34 to 0.04 cm; CesiumMan mouth height 2.61 to 1.21 cm).
- Owner checks: Rhubarb v1.14.0 ran for real (72 cues from a 14.4 s speech file, 16 shapes on Michelle, 22 s); MediaPipe landmarks found the face in 2 of 3 views, with its LGPL libraries listed in `LICENSES.md`; an AppImage (123.44 MiB) started and showed the Start page under Xvfb; a manual `release-build.yml` workflow builds macOS, Windows and Linux bundles on GitHub runners (not run yet). Make-It-Animatable install ends at 32 percent on `fvcore`, which has no binary wheel, on any machine, so it is open.
- Agents: new commands `roundtrip.stamp`, `roundtrip.inspect`, `roundtrip.apply`, `layers.*`, `dq.*`, `weights.export`, `weights.import` and `doc.units`; `deform.evaluate` and `corrective.generate` method `blended`; `export.run` `axilla` `fit` and `axilla_iterations`; `POST /api/gof/return/*`, `POST /api/agent` `apply_return`, `POST /api/files/store?kind=weights`; `rig.detect` returns `status`.

## 0.11.0 · 2026-11-03

- Retarget: Hands (Reach) solve each arm so the hand lands where the source hand was; Orient warp turns the pelvis and legs by a yaw while planted feet stay fixed, within each leg's reach; Pelvis limit clamps the pelvis offset and speed and spreads the rest as a leg stretch up to 3 percent, then releases the foot. Four-legged rigs get an animal contact detector (Foot contact Animal), a Ground speed (Default, Auto or Value) that adds travel to in place clips, slide per leg, and structural matching of legs, spine and tail when names disagree. A BVH written from a quadruped retargets onto another (Fox to Horse). The CMU upper neck now reaches the head (neck to head direction error from 7.2, 12.2 and 14.6 to 3.1, 2.6 and 3.2 degrees).
- Export: Pose applies to (Move the mesh or Keep the mesh, which leaves every vertex and rewrites the inverse bind matrices) and Armpit repair (Automatic, Smooth weights, Delta mush, Helper joint or Off; Automatic tries them and keeps the best). The T pose now turns shoulders, and fox and horse legs get a level reference pose. The pose bake no longer stretches rigs with a scaled parent such as Soldier. Soldier at 30 degrees meets every armpit limit; Michelle at 30 and 45 and Soldier at 45 still miss one.
- Advanced limbs: the three bone leg at bias 1 and 0 equals a two bone leg (hock difference 9e-7 of the leg length); Fit coupling leaves out frames at a limit and outliers and reports the all frames error, saturated and outlier frames; spline chains get Drag (FABRIK) with Cone and Twist limit, and Up direction modes (Scene up, Vector, Object, Object rotation); clips carry a scale channel, so a Stretch piston bakes into GLB, glTF and FBX.
- Face and shapes: a head with a real mouth slit (Michelle) gets its mouth from it, within 1.5 mm of a hand reference; the chin search stops at the neck; jawOpen now reaches the chin on Michelle, so Hybrid is accepted there; lower face shapes and mouthClose turn with the jaw in Hybrid (seal gap 6.05 mm against 10.22 mm); Synthesise a tongue adds a tongue mesh with a tongueOut shape; the stylized mouth depth on Soldier is fixed; manual mouth placement with Mouth left, Mouth right and Lower lip.
- Secondary motion: grids report the same link count everywhere (96 for 12 by 8), the simulation adds passes until the sideways spread is under 3.5 percent, and VRM export shows a warning per grid. Ten written VRM files load in three-vrm.
- Live deform preview: data travels as a binary pack (Michelle 33.9 MB in 0.95 s, was 45.2 MB in 1.72 s); blend shapes now show in the preview; the dual quaternion pivot rule is the same in the engine and the shader (worst pose 5e-4 to 2.25e-4 of the model size); the stretch map is neutral at rest and at seams.
- Weight tools: transfer fills gaps by a harmonic solve per piece (lowest weight before clamp 0 on nine runs, was down to -0.64); UV space pairs UV islands first; the source mesh of a file is chosen from a list by name; the copy buffer belongs to the document; weights across several selected meshes; gradient in screen space; correctives work on 0.01 scaled skins such as Xbot; `.frig` keeps every image (Michelle 4 of 4).
- Agents: new `weights.source_meshes`, `GET /api/engine/preview_pack`, `deform.evaluate` `morph_weights`, `weights.transfer` `inpaint_mode` and `uv_islands`, `control.limb` `drag`, `cone`, `twist_limit` and the `up_*` keys, `anim.retarget` `contact` `animal`, `ground_speed`, `hands`, `orient_warp` and `pelvis`, `export.run` `bake_mode` and `axilla`, and `face.shapes.generate` `tongue` `synth` and `jaw.rotate_coupled`.
- Fix: the face fit ignored the chin and neck on Michelle; the corrective guard refused scaled skins; a copied set of weights could outlive its document.

## 0.10.0 · 2026-11-02

- New app icon: a bone chain with IK rings on the dark tile, in every desktop size.
- Retarget: Foot contact (Basic or Steady, which stops a foot flickering between planted and free), Twist joints (unmapped joints along a limb share the limb's twist after the solve), Four-legged (front and hind legs of a fox or horse are planted, hind legs with the three bone solver; a fox import now goes through the chain retargeter) and Stride (Length, Spread, Side, Blend and Move hips). The status line reports foot slide per leg, plants, twist error and the stride factor. Agents can add `ground_speed` to plant an in place clip.
- Export: Pose choice with T pose, A pose (Arm angle 10 to 80 degrees) or As it is, and Posing skin, where the new Volume keeping default blends dual quaternions to cut the armpit collapse; the status shows arm angles, vertices moved, Armpit volume and a pinch warning. FBX now writes base colour, normal and emissive textures beside the file or embedded, and textures survive save, reopen and GLB, VRM round trips.
- Face: a Hybrid profile opens the jaw by a fitted bone angle and keeps only a small `corr_jawOpen` shape, so one motion is never driven twice; `tongueOut` is left out of a head with no tongue (Tongue: Empty shape restores it); mouth placement for stylized heads with a confidence and a place-by-hand prompt; Look shapes and the VRM look-at type for heads whose eyes are shapes; face QA reports double driving.
- Secondary motion: cloth grids link neighbouring chains sideways (Add from part, Check and Apply fit; VRM exports each column as its own chain and says so), jiggle bones with Chest, Belly, Cheek and Custom presets, and a VRChat limits check.
- Delta mush is now evaluated by Direct Delta Mush in the engine, the correctives and the live preview: smoothing matrices are computed from the rest mesh and blended with the joints each frame, and the posed mesh is never smoothed. It approximates the old result closely (mean difference under 1e-4 of the model size). Smoothing passes and step now re-read the preview data when changed. Dual quaternion keeps its fallback to linear blend on scaled joints. Wiki page Patents and deformers explains the patent check and the rules contributors keep.
- Agents: `formrig-engine mcp` runs the MCP server from the installed app with no port; new commands `spring.grid.add`, `spring.grid.from_part`, `spring.grid.remove`, `spring.grid.fit`, `spring.jiggle.add` and `spring.jiggle.remove`; options added to `anim.retarget`, `anim.retarget.batch`, `anim.import`, `export.run`, `file.export`, `face.shapes.generate`, `face.landmarks`, `face.build`, `face.lookat` and `helpers.add`.
- Helpers never lower range of motion: a volume or twist helper that would is left out, with a note saying which (`protect_rom` turns it off). Multi-mesh AI candidates carry weights for every mesh. Mesh names are kept when a project is reopened. Counts read correctly in every language, such as 1 warning against 2 warnings, through CLDR plural forms.
- Fix: Michelle's knees moved a little (0.0104) with controls built on a fully straight leg, because the bend direction was lost below a 2 percent offset; the threshold is now 0.1 percent.
- Fix: the eye aim target is relative to the clip, so a Mixamo clip with zero eye offset no longer turns the eyes in by about 1.8 degrees.
- Fix: the window asked for limbs and shapes before a skeleton or mesh existed, which produced a failing call on a new document.

## 0.9.0 · 2026-11-02

- Advanced limbs: legs with a hock (horse, bird, dog, cat) get a three bone solver that bends the hock with the stifle, with coupling, bias, hock limits, soft reach and stretch, and a Fit coupling from clip button. Tails, tentacles and necks of four or more joints follow a spline with curve points, fixed, stretch or blend length, Bezier, Catmull-Rom or B-spline curves and eased twist. Eye aim looks both eyes at a target inside the VRM limits, and the limits are written to the VRM look at ranges. Pistons turn a cylinder and a rod toward each other with a stroke and aim limit. Every limb control bakes to plain joint keys on export. The Controls tab gains Limb solver, Eyes and Pistons sections.
- Live deform preview: the Deform section on the Skin tab previews linear blend, dual quaternion and delta mush in the viewport, with smoothing passes and step, and a stretch map that tints stretched and squashed edges. Linear blend is identical to the plain mesh, switching never flashes or recompiles, scaled bones blend linearly with a note, and a computer without float render targets keeps the two simple methods and says so.
- Weight tools: the paint panel gains Hammer, Move weights, Copy and paste (one row to all, by vertex number, by position), Transfer from mesh (to a re-meshed copy or another character, with a result card showing the matched share and the joint map), Gradient, Invert, Levels and Quantize. Locked joints never change, each vertex keeps summing to one, and each tool is one undo step.
- Fix: painting on a character whose skeleton carries a 0.01 unit scale hit nothing, because the pick boxes were 100 times too small; they are now built from the skinned vertex positions.
- Agents: new commands `control.limb`, `control.eyes`, `control.piston`, `control.piston_remove`, `control.fit_coupling`, `deform.preview_pack`, `deform.evaluate` and nine `weights.*` tools; `control.build` takes `eyes`, `spline_chains` and `digitigrade` options.
- Documentation: new wiki pages Advanced limbs, Live deform preview and Weight tools.

## 0.8.0 · 2026-11-02

- Agents: `./formrig mcp` serves all 129 engine commands over MCP (protocol 2025-11-25, older versions negotiated) with read-only and destructive hints, plain errors, progress every two seconds on long commands such as face fitting and skin binding, and resources for the command catalogue, the open document, the clip library and a rigging guide. Ready configurations for Claude Code, Codex and Cursor ship in the repository, with a `formrig-rigging` skill that rigs a character end to end. The engine no longer holds Python's lock while a command runs, so the server stays responsive during long work.
- AI models: UniRig, SkinTokens, MagicArticulate and Puppeteer are now bring-your-own recipes. FormRig ships no adapter code for them; `backend/adapters/byo/loader.py` installs one into your data folder after you accept its licence and its conflicts, and the panel asks again before the weights download. Cloud keys are kept in the system password store (macOS Keychain, Windows Credential Manager, Secret Service on Linux) through keyring.
- Retarget: Import clip now plants the feet too (the library walk onto Lola went from 42.6 mm of foot slide to none) and falls back to a plain joint transfer for skeletons it cannot chain. In the browser, File and Batch sources and the lip sync audio button upload the chosen file instead of asking for a typed path. The source ghost is drawn with its hips on the character's hips.
- Export: profiles that expect a T pose (Unity, Godot, Mixamo, VRChat, VRM) bake one into the exported copy, keeping weights and shapes and leaving the open character as it was; a T pose option turns it off. VRM messages and every check hint now speak in plain words instead of command names.
- Release: `build_app` installs the Tauri command line tool when it is missing, the shell and its web API are on the same Tauri 2.12 release, and CI checks the translations. Drafts for the formcompiler registry, the formportal catalogue and formsculpt's GoF target are in the planning sidecar.
- Documentation: 21 new wiki pages cover every tab, the AI models, Local only, GoF and MCP; LICENSES.md lists every shipped dependency with its licence, and BRANCHING.md sets the branch and release rules.

## 0.7.0 · 2026-11-02

- AI rigging: a new AI rigging section in the Skeleton tab lists rigging models with their status. Local models (UniRig, SkinTokens, MagicArticulate, Puppeteer, Make-It-Animatable, or your own) download only when you accept their licence, into their own folder and environment; FormRig never ships their code or weights. Models built on the Michelangelo shape encoder carry a licence conflict (GPL-3.0 code, LGPL-3.0 weights) that you must acknowledge separately, and the full review is in backend/adapters/LICENCES.md. A model that cannot run on this computer says why (for example no NVIDIA GPU) and offers a cloud model or FormRig's own bind instead. Runs show progress and can be cancelled.
- Cloud rigging with Tripo, Meshy and Anything World uses your own keys, kept on this computer and never in a project. Local only, on by default, stops every network call FormRig could make: cloud rigging, model downloads and add-on installs.
- Results land as candidates you can compare with the live rig (per-limb differences, agreeing joints, quality scores), blend into chosen limbs with a soft border, or apply as an editable skeleton and skin. Keep the current weights as a candidate before a rebind to blend them back later.
- GoF: send a rig to formcraft, formfabric, formsurface, Blender, Unity, Unreal or any app (FormRig shows which Form apps are running), and receive models from formsculpt in a new Received section on Home. Other apps can push a file into an open FormRig when Agent link is on. Unity and Unreal receiver scripts are in integrations/.
- FBX export can number blend shapes instead of naming them, for tools that need it.
- Every new interface string is translated in all 29 languages.

## 0.6.0 · 2026-11-02

- Existing rigs: FormRig recognises a skeleton made elsewhere (Mixamo, Unreal Engine 5, Unity, VRM and VRoid, HumanIK, Character Creator and AccuRIG, Rigify, Auto-Rig Pro, CMU, MPFB2) and shows a Rig found card in the Check tab. Keep names stores a map so controls, retargeting and the face rig work on it as is; Rename to switches the joints to another convention. Skin weights stay byte for byte the same either way. A joint map in the Skeleton tab lets you fix any joint.
- Retarget: a new Retarget panel on the clip strip moves any clip (library, imported or a file, singly or in a batch) onto your character: chains are matched automatically, the hips scale with leg length, and planted feet stay put with leg IK, even on rigs with legs half or one and a half times as long as the source. Root motion can be kept, removed or extracted, and a line skeleton of the source can be drawn for comparison.
- Export: FormRig writes FBX 7.4 (its own writer), VRM 0.x beside 1.0, BVH, and USD through an optional OpenUSD add-on. The Export pane gains profiles for Unity, Unreal, Godot, Mixamo, VRChat, VRM, Blender, Maya and USD that set names, axes, units and influence limits on a copy, and a check that lists problems with fixes before anything is written.
- One add-on licence dialog is shared by MediaPipe, Rhubarb and OpenUSD.
- Every new interface string is translated in all 29 languages.

## 0.5.0 · 2026-11-02

- Face: the new Face tab finds the face parts (skin, eyeballs, teeth, tongue, hair), places 41 face landmarks geometrically or with the optional MediaPipe add-on (downloaded only when you accept its licence), lets you drag them in the viewport, and builds a face rig in three tiers (jaw and eyes; plus lids, tongue and teeth; plus lip, brow, cheek and nostril joints) with a look-at target.
- Face shapes: Generate fits a bundled face template (ICT-FaceKit Light, MIT) to the head and writes the 52 ARKit blendshapes, extension and viseme shapes, the 18 VRM expression presets and the 15 visemes, in about 23 seconds on an MPFB2 head. Blinks close the lids and the lips seal. Every shape has a live slider and can be scaled, mirrored, smoothed, reset, renamed, duplicated or sculpted in the viewport, and custom expressions can be built and baked.
- Secondary motion: spring chains from joints or straight from a hair part, colliders placed on the body automatically, live preview while posing or playing, and a VRChat PhysBones parameter map.
- Lip sync: import a WAV and FormRig makes a viseme track on the face, with the audio kept in step with the clip strip. Basic needs nothing extra; Rhubarb Lip Sync is an optional add-on; Audio2Face-3D has a slot.
- VRM 1.0 export with humanoid bones, expressions, look-at, spring bones and the licence fields from the new Export pane.
- CMU motion capture: FormRig reads ASF/AMC files, and five CMU clips (walk, run, jump, chicken dance, wave) join the library with the site's terms and acknowledgement.
- Every new interface string is translated in all 29 languages.

## 0.4.0 · 2026-11-02

- Controls: Build controls adds an animator's control rig to a bound character without touching its skeleton: IK and FK arms and legs with snapping between them (the hand stays put to well under a millimetre), soft IK and stretch, foot roll, bank and toe controls, finger curl, spread and fist, a spline spine, spaces and pinning. Pose mode shows the control shapes in the viewport with move and rotate handles, a click-to-select body picker, and Key pose writes the pose into a clip. A pose solves in about a millisecond.
- Helper joints: Add helpers inserts twist joints along the upper arms, forearms, thighs and shins and volume joints at the hips and knees, and moves part of the skin onto them. On the owner's Lola character the range of motion score rises from 70 to 89, and forearms twisted 180 degrees keep their thickness instead of collapsing.
- Correctives and drivers: the new Deform section on the Skin tab generates a corrective shape for a bent joint (dual quaternion, delta mush or volume method) that fades in with the bend, and adds parameters and drivers between joints, parameters and shapes. Bake writes the drivers into a clip. Correctives, drivers and helpers survive saving, GLB export and re-import.
- Creatures: Quadruped (digitigrade or plantigrade, ears, jaw), Bird, Multi-leg (up to eight pairs), Tentacle, Mechanical (parts, pistons, wheels) and Prop (sockets) templates now guess their markers and build skeletons. Any marker can be skipped to leave its limb out, Snap to centre puts a marker on the centre line, and FormRig recognises arms, legs, front and hind legs, tails and necks on skeletons it did not build.
- Every new interface string is translated in all 29 languages.

## 0.3.0 · 2026-11-02

- Bind: the Skin tab lists every separate part of the model with a suggested treatment (body, rigid for eyes, teeth and props, cloth, hair) you can change, then Bind computes the skin weights part by part. The default method follows the shape through the body's volume, so arms do not grab the torso and fingers do not grab each other; closest, hierarchy and heat methods are there too. A typical character binds in about a second.
- Quality report: after a bind, a score out of 100 and six checks (binding, bleed between unrelated parts, range of motion, symmetry, influence caps for Unity and Unreal, parts) with the worst places listed. On the owner's Mixamo characters FormRig's own binds score close to the artist weights they ship with.
- Paint weights: a heat map of any joint's weights, every influence at once, the value under the cursor, a brush with replace, add, subtract, scale, smooth and sharpen, mirror painting, locks, and flood, smooth, mirror, prune, limit, normalise and reset tools. Every stroke is one undo step.
- Clips: import FBX or BVH animation and it is fitted to your skeleton (Mixamo names map to FormRig's), generate a Range of motion clip, or pick from six bundled 100STYLE clips (CC BY 4.0, Ian Mason). Play, pause, scrub, loop and change speed in the new strip under the viewport, and watch the skin and joints move. Clips are saved in projects and exported in GLB and glTF.
- Every new interface string is translated in all 29 languages.

## 0.2.0 · 2026-11-02

- Check: a new first tab lists what is wrong with a mesh (scale and units, facing, up axis, off-centre origin, unwelded seams, open or non-manifold edges, zero-area triangles), how it is posed (T, A or other) and its separate parts (body, eyes, teeth, hair, props), each problem with a one-click fix that keeps any existing skin valid.
- Markers: pick a template (Humanoid with finger detail, spine, neck and tail counts, and an optional face; Quadruped and Bird as a first pass) and press Guess markers. On a T-posed humanoid the guesses land within about a centimetre of a hand-made rig; drag any marker to correct it and its mirror follows.
- Skeleton: Build skeleton turns the markers into a named humanoid skeleton (hips to fingers, VRM bone names) that you can move, add to, rename, remove, reparent, mirror and roll, joint by joint. It is bound rigidly for now so it exports as a working rig; real skin weights come in 0.3.0.
- FBX characters with skeletons (such as Mixamo exports) now show their joints in the right places.
- Exported GLB and glTF skins always pass the Khronos validator: weights sum to exactly one.
- Every interface string is translated in all 29 languages.

## 0.1.0 · 2026-11-01

- FormRig opens. A rounded splash with the FormRig mark shows while the engine starts, then the window appears whole, with no white frame.
- Home: Start, Recent, Projects and Outputs pages, a "Start from a character" card with the formats FormRig reads, and eight New rig templates (Humanoid, Humanoid with face, Quadruped, Bird, Multi-leg, Tentacle, Prop, Mechanical). The templates open an empty rig for now; their skeletons arrive in 0.2.0.
- Open characters from GLB, glTF, FBX, OBJ, STL, PLY and VRM, by menu, by dropping them on the window, or from another app or agent through the engine. FBX is converted to Y up and metres on the way in.
- A 3D viewport with shaded, wire and X-ray modes, the skeleton drawn over the model, and joints you can hover and click.
- The Skeleton inspector: mesh and skin counts, a filterable joint tree that stays in step with the viewport, and the selected joint's parent, position and children. Skin, Controls, Face and Export tabs are in place for the coming releases.
- Save and open `.frig` projects; export GLB or glTF with the skin, joints and morphs kept. Undo and redo.
- Preferences with General, Interface (28 themes, accent, language, text size), Workspace, Performance, Rigging Defaults, File Handling, Plugins and AI Models. Rigging Defaults and AI Models are stored now and used from later releases; Local only is on by default.
- The same menus in the window or in the macOS menu bar, a command palette, keyboard shortcuts and a status bar with the engine, GPU, document, joint and triangle readouts.
- One-command install, boot, doctor, desktop and app scripts, CI that runs on `main` and on `compile_v*` branches, and the FormRig agent skill.

## 0.0.1 · 2026-11-01

- The repository exists: Apache-2.0 licence with the NodeAgentc, Inc. 2026 copyright line, a notice that states the clean-room position, ignore rules that keep model weights out of the tree, and a readme that marks the project as planning.
- No app code yet. The development plan is with the owner for approval.
