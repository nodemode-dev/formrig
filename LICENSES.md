# Licences

FormRig is licensed under the Apache License 2.0 (`LICENSE`), Copyright 2026 NodeAgentc, Inc. This file lists every third-party item that ships with FormRig or builds it, as of the current release, with its licence and what the licence asks of us. Licences were read from each package's own metadata (`cargo metadata --locked` for `native/Cargo.lock` and `src-tauri/Cargo.lock`, the `license` field of every entry in `frontend/package-lock.json`, and the installed Python distribution metadata in the backend venv) on 2026-11-02. Models and datasets are listed with their status further down.

This file is the human list. The full licence texts of everything that ships (copyright lines, conditions and disclaimers) are in `THIRD-PARTY-NOTICES.txt`, written by `python3 setup/notices.py` from the installed Python packages, `frontend/package-lock.json` (production packages only), both `Cargo.lock` files with each crate's licence files from the cargo registry, the PyInstaller bootloader, `licenses/LGPL-2.1.txt` and the bundled data credits; a crate that publishes no licence file is recorded by its SPDX id and repository. `python3 setup/notices.py --check` fails when a shipped package, crate or add-on has no notice, and runs in the CI `tests` job. The file ships in every installer (`tauri.conf.json` `bundle.resources`), is frozen into the engine (`setup/freeze_backend`), is served at `/api/notices` and is shown under Preferences, General, About FormRig.

Policy: MIT, Apache-2.0, BSD, ISC, zlib, Unlicense, PSF-2.0 and OFL-1.1 everywhere; MPL-2.0 only for files distributed unmodified; no GPL, LGPL-only or AGPL code in anything distributed, with one exception: the LGPL-2.1-or-later Linux system libraries below, carried unmodified and dynamically linked in the AppImage; no non-commercial or no-derivatives assets. A new dependency needs the owner's yes. For add-ons the user downloads into the data folder (not shipped, not linked), the owner accepted on 2026-11-03 (questions 19 and 20): WTFPL parts (Rhubarb's "Where Am I?" library, which the FSF lists as a lax permissive, GPL-compatible licence), and the GCC runtime libraries libgfortran and libquadmath (GPL-3.0-or-later WITH GCC-exception-3.1, as numpy's own wheel `LICENSE.txt` states) inside the add-on environments. Each add-on dialog lists every licence part. The base FormRig backend does not ship numpy (no numpy in `backend/requirements*.txt`; the backend venv has none), so the GCC runtime libraries exist only inside user-downloaded environments.

## The owner's own family code

| Item | Licence | Where |
| --- | --- | --- |
| NodeMode design system: tokens, theme profiles, theme boot, dom-stable helpers, icon style | MIT (owner) | `frontend/src/styles/tokens.css`, `frontend/src/ui/themes.ts`, `frontend/src/ui/dom.ts`, `frontend/src/ui/icons.ts`, `frontend/index.html` |
| Shell, Home, Preferences, menus, status bar ported from formvis and formfabric | Apache-2.0 (owner) | `frontend/src/ui`, `frontend/src/shell`, `frontend/src/styles` |
| Desktop shell, splash and boot sequence ported from formfabric and formvis | Apache-2.0 (owner) | `src-tauri/src`, `frontend/public/splash.html` |
| Engine service and native workspace pattern ported from formfabric | Apache-2.0 (owner) | `backend/`, `native/` |
| form3d engine pack 0.14.0 (nodemode-dev/formai-binaries, folder `form3d`): `frg-core`, `frg-drive`, `frg-skin`, `frg-weights`, `frg-control`, `frg-face`, `frg-facefit`, `frg-morph`, `frg-anim`, `frg-analyze`, `frg-rig`, FormRig's own crates moved there unchanged at ed87c64, and since 0.19.0 `frg-body`, `frg-pose` and `frg-motion` (the body model, the pose skeleton and the motion retargeting the Motion library uses) and since 0.20.0 `frg-facesolve` (the face rig's control table, poses and tracker naming; the Momentum Human Rig expression shapes it names are data of the form3d-bodies pack, which FormRig does not download) and since 0.21.0 `form3d-export` (the game GLB writer; its Alembic writer was learned from ogawa-rs, MIT OR Apache-2.0, and the Alembic library's source, BSD-3-Clause, read as format documentation, with no code copied or linked) with `frg-groom`, `frg-look`, `frg-measure` and `frg-mouth`, which it needs and FormRig does not call. Downloaded by `setup/form3d.py`, checked against the SHA-256 in `native/form3d.json`, unpacked to `vendor/form3d-0.14.0/` (not in git) and compiled into the engine; its `NOTICE.md` and `THIRD-PARTY-NOTICES.txt` travel inside the pack | Apache-2.0 (owner) | `native/form3d.json`, `vendor/form3d-0.14.0/crates` |

## Window (frontend, ships in the app)

| Package | Version | Licence | Obligation |
| --- | --- | --- | --- |
| three | 0.187.0 | MIT | keep the copyright and licence notice |
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT | keep the notice |
| @fontsource/inter (Inter font) | 5.3.0 | OFL-1.1 | fonts may be bundled; do not sell the fonts alone; keep the licence |
| @fontsource/jetbrains-mono (JetBrains Mono font) | 5.3.0 | OFL-1.1 | same |
| @xterm/xterm (the dock's terminal) | 6.0.0 | MIT | keep the copyright and licence notice |
| @xterm/addon-fit | 0.11.0 | MIT | same |

`frontend/package-lock.json` holds 117 packages: the 6 above ship, 82 are build only and 29 are test only (neither ships). Test only: vitest 5.1.2 and happy-dom 21.0.4 (both MIT) with their 27 dependencies, MIT (25), BSD-2-Clause (entities 7.0.1) and Apache-2.0 (expect-type 1.4.0). Build only, by licence: Apache-2.0 (23: typescript 7.0.2 with its 20 platform packages `@typescript/typescript-*`, detect-libc 2.1.2, @dimforge/rapier3d-compat 0.12.0), MIT (33: vite 8.4.0, rolldown 1.3.4 and its 16 platform bindings, napi-windows-process-start-time 0.1.0, @oxc-project/types 0.160.0, @rolldown/pluginutils 1.1.1, @types/three 0.187.0, @types/stats.js 0.17.4, @types/webxr 0.5.24, @tweenjs/tween.js 23.1.3, fdir 6.5.0, fflate 0.8.3, fsevents 2.3.3, meshoptimizer 1.1.1, nanoid 3.3.20, picomatch 4.0.7, postcss 8.5.34, tinyglobby 0.2.17), MPL-2.0 (12: lightningcss 1.33.0 and its 11 platform binaries, used by vite to build CSS and not part of the output), ISC (picocolors 1.1.1), BSD-3-Clause (source-map-js 1.3.0), Apache-2.0 OR MIT (12: @tauri-apps/cli 2.13.0 and its 11 platform binaries, the command line the desktop build calls). fflate, meshoptimizer, rapier and tween.js arrive as dependencies of @types/three and are not imported by FormRig's code. The loaders in `three/examples/jsm` that FormRig uses (GLTF, FBX) are part of the three package under its MIT licence, and the FBX loader uses the copy of fflate (MIT) that three vendors in `examples/jsm/libs`.

## Engine (Rust, `native/`, ships inside the Python module)

`native/Cargo.lock` holds 99 packages: 37 of the owner's own (the 16 FormRig crates `frg-*` in `native/crates`, the test package `form3d-tests`, and the 20 crates of the form3d engine pack below, all Apache-2.0) and 62 third-party crates. The third-party crates are all permissive: 42 MIT OR Apache-2.0, 6 MIT, 5 Apache-2.0 OR MIT, 2 Unlicense OR MIT, 1 MIT OR Unlicense (ufbx), 1 Apache-2.0 (zopfli), 1 Apache-2.0 WITH LLVM-exception, 1 Zlib (zlib-rs), 1 CC0-1.0 OR MIT-0 OR Apache-2.0 (constant_time_eq), 1 MIT OR Apache-2.0 OR LGPL-2.1-or-later (r-efi 6.0.0, used under MIT), 1 (MIT OR Apache-2.0) AND Unicode-3.0 (unicode-ident, which carries Unicode data under the Unicode licence, a permissive licence that asks to keep its notice). There is no GPL or MPL crate in the engine, and no crate used under an LGPL licence. Direct dependencies: pyo3 0.30 (MIT OR Apache-2.0), gltf 1.4.1 (MIT OR Apache-2.0), ufbx 0.11.7 (MIT OR Unlicense), zip 9 (MIT), glam 0.34 (MIT OR Apache-2.0), serde and serde_json (MIT OR Apache-2.0). Full list: `cargo metadata --locked` in `native/`.

## Desktop shell (Rust, `src-tauri/`, linked into the app binary)

`src-tauri/Cargo.lock` holds 469 packages: FormRig's `formrig` shell (Apache-2.0) and 468 third-party crates across all target platforms (the Linux, macOS and Windows backends; 445 are linked into the binary, the rest are build-time only). By licence, the third-party crates are: 316 offered under MIT and/or Apache-2.0 (some with Zlib, Unlicense, CC0-1.0, MIT-0 or LLVM-exception alternatives), 114 MIT, 18 Unicode-3.0 (the ICU4X data crates and their helpers), 8 that list BSD-3-Clause or 0BSD alone or beside MIT or Apache-2.0, 2 Zlib, 2 Apache-2.0, 1 ISC, and the exceptions below. Unicode-3.0, CC0-1.0, MIT-0 and 0BSD are permissive licences that are not on the short policy list above: Unicode-3.0 asks only that its notice is kept, and the others are alternatives beside MIT or Apache-2.0. The owner should confirm Unicode-3.0 as acceptable. Exceptions:

| Crate | Licence | Obligation |
| --- | --- | --- |
| cssparser 0.37.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.38.0 | MPL-2.0 | distributed unmodified; their source is the published crate on crates.io; this notice points to it |
| r-efi 5.3.0, 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | used under MIT |

Tauri 2, tauri-plugin-shell and tauri-plugin-dialog are MIT OR Apache-2.0. tauri-plugin-single-instance 2.5.5 (`src-tauri/Cargo.lock`) is Apache-2.0 OR MIT (the `license` field the crates.io registry gives for that version); it is linked into the desktop binary on Linux, macOS and Windows, and its licence text is in the published crate.

### Linux system libraries (WebKitGTK, GTK, libsoup)

| Item | Licence | Where it ships | Obligation |
| --- | --- | --- | --- |
| WebKitGTK (`libwebkit2gtk-4.1`), GTK, libsoup, and the shared libraries the bundler copies with them | LGPL-2.1-or-later (WebKitGTK also has BSD parts) | Linux only, in the AppImage. The build uses `bundle.targets` `all`, so formcompiler makes an AppImage, a deb and an rpm; the deb and the rpm contain none of these libraries and the app loads them from the system. The AppImage carries them as separate files copied unmodified from the build machine's Ubuntu packages (`libwebkit2gtk-4.1-dev` in formcompiler's `linux_packages`) | LGPL as separate, replaceable shared libraries: dynamic linking only, no modification. The LGPL 2.1 text ships as `licenses/LGPL-2.1.txt` (`tauri.conf.json` `bundle.resources`, from `licenses/LGPL-2.1.txt` in the repository). `NOTICE` says the libraries are unmodified and where the source is: the upstream releases (https://webkitgtk.org/releases/, https://download.gnome.org/sources/gtk+/, https://download.gnome.org/sources/libsoup/) and, for the exact build in an AppImage, the Ubuntu source package of the same name and version. The AppImage carries whatever the build machine has; no step records the versions per release, and no written offer is stored in this repository or produced by the build |

## Engine service (Python, `backend/`, frozen into the app)

| Package | Version | Licence |
| --- | --- | --- |
| fastapi | 0.165.0 | MIT |
| starlette | 1.10.0 | BSD-3-Clause |
| pydantic, pydantic_core | 2.14.4, 2.50.5 | MIT |
| uvicorn (standard extras: httptools, uvloop, watchfiles, websockets, python-dotenv, PyYAML) | 0.55.0 | BSD-3-Clause (extras MIT, BSD-3-Clause, MIT OR Apache-2.0) |
| python-multipart | 0.0.34 | Apache-2.0 |
| anyio, h11, annotated-types, annotated-doc, typing-inspection | as locked | MIT |
| idna, click | as locked | BSD-3-Clause |
| typing_extensions | 4.16.0 | PSF-2.0 |
| opentelemetry-api (installed only because fastapi requires it; FormRig never imports or configures it, and no OpenTelemetry SDK or exporter is installed, so it records and sends nothing) | as resolved | Apache-2.0 |
| keyring | 25.7.0 (released 2025-11-16) | MIT |
| keyring, all platforms: jaraco.classes 3.4.0, jaraco.functools 4.6.0, jaraco.context 6.1.2, more-itertools 11.2.1 | as resolved | MIT |
| keyring, Linux (Secret Service): SecretStorage 3.5.0, jeepney 0.9.0, cryptography 51.0.1, cffi 2.1.1, pycparser 3.12 | as resolved | BSD-3-Clause, MIT, Apache-2.0 OR BSD-3-Clause, MIT-0, BSD-3-Clause |
| keyring, Windows (Credential Locker): pywin32-ctypes | 0.2.3 | BSD-3-Clause |
| keyring, Python below 3.12: importlib_metadata, zipp | as resolved | Apache-2.0, MIT |
| ptyprocess (the dock's terminals, macOS and Linux) | 0.7.0 | ISC |
| pywinpty (the dock's terminals, Windows) | 3.1.2 | MIT |

keyring needs no package on macOS (Keychain through ctypes) beyond the all-platform row. fastapi, uvicorn, python-multipart, keyring, ptyprocess and pywinpty are pinned in `backend/requirements*.txt`; the rest resolve from their metadata.

Build only: maturin 1.16.0 (MIT OR Apache-2.0); PyInstaller 6.22.3 (GPL-2.0 with the bootloader exception, which allows the frozen app to be distributed under any licence; PyInstaller itself is a build tool and its GPL code does not ship).

Test only (`backend/requirements-test.txt`, not shipped): pytest 9.2.0 (MIT), httpx 0.28.1 and httpcore 1.0.9 (BSD-3-Clause), certifi 2026.11.20 (MPL-2.0, unmodified), iniconfig 2.3.1 and pluggy 1.7.0 (MIT), packaging (Apache-2.0 OR BSD-2-Clause) and pygments (BSD-2-Clause, through pytest).

## Bundled motion data (assets/clips)

| Item | Licence | Obligation |
| --- | --- | --- |
| 100STYLE dataset, 6 trimmed BVH clips, Ian Mason, https://www.ianxmason.com/100style/ | CC BY 4.0 | credit "The 100STYLE Dataset - Ian Mason", state the changes (trimmed to 299 frames); see `assets/clips/CREDITS.md` |
| CMU Graphics Lab Motion Capture Database, 5 trials as unmodified ASF/AMC in `assets/clips/cmu/` (subjects 16, 143, 141), http://mocap.cs.cmu.edu/ | Own terms, no SPDX id. FAQ (http://mocap.cs.cmu.edu/faqs.php): "The motion capture data may be copied, modified, or redistributed without permission." Home page (http://mocap.cs.cmu.edu/): "This data is free for use in research projects. You may include this data in commercially-sold products, but you may not resell this data directly, even in converted form." | add to acknowledgements: "The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217."; do not sell the data itself; no warranty ("We do not guarantee the quality of the data."); see `assets/clips/CREDITS.md` |

## Bundled face template (crates/frg-facefit/assets of the form3d pack)

| Item | Licence | Obligation |
| --- | --- | --- |
| ICT-FaceKit Light (neutral head, tongue, teeth and eyeball geometry, landmark indices, 53 expression shapes), Copyright (c) 2020 USC Institute for Creative Technologies, https://github.com/ICT-VGL/ICT-FaceKit | MIT | keep the copyright and permission notice (reproduced in the pack's `crates/frg-facefit/assets/CREDITS.md` and `THIRD-PARTY-NOTICES.txt`, and in FormRig's `NOTICE` and `THIRD-PARTY-NOTICES.txt`); compiled into the engine through `include_bytes!` in `frg-facefit`; changes: geometry converted by `setup/tools/ict_face_template.py` to metres and a compact binary, lacrimal, eye blend, occlusion and eyelash parts dropped, gums and tongue vertices reordered and split into parts, the expression shapes renamed to ARKit names (browInnerUp and cheekPuff are sums of the left and right shapes), and a tongueOut shape added. The 100 identity PCA shapes and the full ICT model (a different USC licence) are not used |

## Other bundled material

| Item | Licence | Where |
| --- | --- | --- |
| FormRig icon (rendered bone chain with IK rings on a dark tile, supplied by the owner in v0.10.0), its monochrome glyph and the generated icon set | Apache-2.0 (owner, original artwork) | `assets/formrig_icon.png`, `assets/formrig_glyph.svg`, `src-tauri/icons` |
| Unity and Unreal receiver scripts | Apache-2.0 (owner) | `integrations/` |
| Export profile and rig convention tables (facts read from vendor documentation, with sources inside the files) | Apache-2.0 (owner) | `native/crates/frg-export/assets/profiles.json`, `native/crates/frg-convert/assets/profiles.json` |
| Momentum Human Rig v1.2.2 joint limits and twist shares (Copyright (c) Meta Platforms, Inc. and affiliates, https://github.com/facebookresearch/MHR), compiled into the engine from `crates/frg-pose/data/mhr.json` of the form3d pack; only per-joint Euler ranges in degrees and twist shares, no geometry, weights or shapes | Apache-2.0 | `vendor/form3d-0.14.0/crates/frg-pose/data/mhr.json`; the change note is in `NOTICE` and `THIRD-PARTY-NOTICES.txt` |

## Optional add-ons (installed after consent into the data folder, not shipped)

Each add-on is installed by the user into `<data>/addons/<name>/` in its own environment. FormRig shows the licence first and does nothing while Local only is on. The packages that pip resolves inside an add-on environment are fetched onto the user's computer and are not distributed by FormRig; the MediaPipe environment is inventoried below because it holds LGPL libraries.

| Add-on | Pinned | Licence | Notes |
| --- | --- | --- | --- |
| MediaPipe (`mediapipe` Python package, binary wheels only) with the `face_landmarker.task` model bundle (float16, sha256 pinned) | 0.10.32, installed in two steps (`--no-deps`, then 17 exact pins with `opencv-contrib-python-headless` 5.0.0.93 in place of `opencv-contrib-python`) | Apache-2.0 for the package; the model cards for the three models in a face landmarker bundle (BlazeFace short range, Face Mesh V2, Blendshape V2) each state Apache-2.0, read 2026-11-03 (the pinned file is the `1` path; its contents were not unpacked to confirm they are those versions); the dialog lists 12 parts, including the LGPL-2.1-or-later FFmpeg libraries, OpenSSL 1.1.1k and the GCC runtime libraries, see the inventory below | 371.5 MB (354.3 MiB) measured on 2026-11-03 against 408.0 MB (389.1 MiB) with `opencv-contrib-python`; landmarks identical (largest coordinate difference 0.0 on 6 images of the Michelle head) |
| Rhubarb Lip Sync (official release archive for the platform) | latest release, sha256 checked when the release API gives one | MIT, with BSD, Boost and WTFPL third-party parts (accepted, see the policy line) | v1.14.0 Linux archive installed and run on 2026-11-03: 87.2 MB download, 166.6 MB unpacked (the `res/sphinx` models must sit beside the binary); the third-party parts are listed in its `LICENSE.md` (read 2026-11-03: CMU Sphinx models, PocketSphinx, Sphinxbase, Flite, libogg, libvorbis, WebRTC and C++ Format under BSD licences; Boost and UTF8-CPP under BSL-1.0; Guidelines Support Library, TCLAP, Sound Change Applier and utf8proc under MIT; "Where Am I?" under the WTFPL); the dialog lists five parts; https://github.com/DanielSWolf/rhubarb-lip-sync |
| OpenUSD (`usd-core`, binary wheels only) | 26.11 | TOST-1.0, Apache-2.0 with a trademark change (PyPI metadata says `LicenseRef-TOST-1.0`) | about 224 MB; no dependencies |
| Audio2Face-3D | none | SDK MIT, models NVIDIA Open Model License | a slot only: FormRig never downloads it; the button opens the licence page |
| Motion library (the form3d-motion data pack: 471 clips converted from the Microsoft Rocketbox animations, unpacked from a tar archive, no packages) | 0.1.0, sha256 `841593b315fda075690b250c171afa0c9acb262e4082f13bada262a2208478b5` in `native/form3d-motion.json` | MIT for the clips, the map and the index, all derived from Microsoft Rocketbox (Copyright (c) 2020 Microsoft; text in `licenses/rocketbox/LICENSE.md` and in the pack), Apache-2.0 for the pack's own text files | 85,340,160 bytes (82 MB) download; unpacked to `<data>/addons/motion/form3d-motion-0.1.0/`; also fetched by `./formrig motion fetch`; nothing is downloaded while Local only is on; https://github.com/nodemode-dev/formai-binaries |

MediaPipe add-on environment since v0.13.0, as installed by the add-on's own two steps on Linux x86-64 and Python 3.12.3 on 2026-11-03 and read back with `pip freeze` (18 distributions plus pip 24.0 (MIT); macOS and Windows resolve the same names with platform wheels). Step one is `pip install mediapipe==0.10.32 --no-deps` (mediapipe lists `opencv-contrib-python` as a hard requirement, so its own resolve would bring the Qt build). Step two installs 17 exact pins, the six direct requirements of mediapipe (absl-py 2.5.1, flatbuffers 25.12.19, numpy 2.5.4, sounddevice 0.5.6, opencv-contrib-python-headless 5.0.0.93, matplotlib 3.11.2) and their dependencies, which the add-on pins as well: cffi 2.1.1, pycparser 3.12, contourpy 1.4.0, cycler 0.12.1, fonttools 4.68.0, kiwisolver 1.5.1, packaging 26.3, pillow 13.0.0, pyparsing 3.3.3, python-dateutil 4.0.0, tzdata 2026.6. Licences from each package's own metadata: absl-py, flatbuffers and tzdata Apache-2.0; numpy BSD-3-Clause AND 0BSD AND MIT AND Zlib AND CC0-1.0; sounddevice, fonttools and pyparsing MIT; cffi MIT-0; pycparser, contourpy and python-dateutil BSD-3-Clause; cycler and kiwisolver BSD; packaging Apache-2.0 OR BSD-2-Clause; pillow MIT-CMU; matplotlib the PSF-based matplotlib licence; OpenCV Apache-2.0. No GPL or AGPL package. Exception to the policy above, listed one by one in the dialog: the `opencv-contrib-python-headless` wheel holds 15 bundled libraries (84.7 MB, read from its `.libs` folder): FFmpeg libavcodec, libavformat, libavutil, libswscale and libswresample (the binary reports "LGPL version 2.1 or later"), libvpx, libaom, libavif, libpng, libdrm, OpenSSL 1.1.1k (libcrypto, libssl), OpenBLAS, libgfortran and libquadmath; it has no Qt library (a search of the environment finds only matplotlib's own Qt backend source files, which load nothing unless Qt is installed). The numpy wheel ships its own libgfortran, libquadmath and OpenBLAS (GPL-3.0-or-later WITH GCC-exception-3.1 for the first two), and Pillow ships permissive codec libraries. These are dynamic libraries inside a user-installed environment that FormRig neither links nor redistributes. The previous environment (v0.12.0, `opencv-contrib-python` 5.0.0.93, 40 libraries and 120.9 MB in its `.libs` folder, including Qt 5.15 under LGPL-3.0) works as it is; the status shows a note offering to remove and install again for the smaller one. Measured on the same machine: whole add-on folder 408,043,041 bytes before, 371,508,184 bytes after (36.5 MB less); the detector gave identical points on the six of eight renders where a face was found (478 points each, largest coordinate difference 0.0, same two views without a face in both).

## AI rigging models and services

FormRig contains only its own thin adapters (Apache-2.0) for these. No upstream code, weights or GPL text is stored in the repository. Code and weights are fetched after the user accepts the licences, by pinned commit and by sha256 when known, into `<data>/models/<id>/` (built in) or `<data>/models/byo/<id>/` (recipes), each in its own environment and process. The review of each repository, checkpoint and training set, with sources and the items that could not be confirmed, is `backend/adapters/LICENCES.md`.

| Model | Status | Code | Weights | Conflicts and notes |
| --- | --- | --- | --- | --- |
| Stub | built in, no download | Apache-2.0 (owner) | none | places a humanoid skeleton from the mesh |
| Tripo, Meshy, Anything World | built in as cloud adapters, no download | adapters Apache-2.0 (owner) | none; the vendor returns a rigged GLB | the user's own key, Local only off, vendor terms apply to what is uploaded |
| UniRig (commit 6793c66) | bring-your-own recipe, not built in | MIT | MIT (Hugging Face card) | vendors Michelangelo files headed GPL-3.0 in a repository whose LICENSE says MIT; trained on Articulation-XL2.0 |
| SkinTokens (commit 273b691) | bring-your-own recipe, not built in | MIT | MIT (Hugging Face card) | vendors 15 Michelangelo-derived files without a licence header, licence status unconfirmed; training data includes VRoid Hub and ModelsResource, terms not reviewed |
| MagicArticulate (commit de2172d) | bring-your-own recipe, not built in | Apache-2.0 | Apache-2.0 (Hugging Face card) | imports the GPL-3.0 Michelangelo code at run time and downloads its LGPL-3.0 checkpoint; needs the OPT-350m configuration file (OPT licence) |
| Puppeteer (commit 1c0f9fc) | bring-your-own recipe, not built in | Apache-2.0 | Apache-2.0 (Hugging Face card) | the same Michelangelo conflict; the skinning stage needs PartField under the NVIDIA licence, non-commercial research and education only |
| Make-It-Animatable (commit 8fb5138) | bring-your-own recipe, not built in since v0.13.0 (owner question 18), download about 2.3 GB | MIT | Apache-2.0 (Hugging Face card) | trained on Mixamo data whose terms were not reviewed; needs the gated `bones.fbx` template from the `jasongzy/Mixamo` dataset, which the user obtains with their own account; its Auto-Rig Pro submodule (GPL-3.0) is never fetched or called; its environment needs `bpy` 4.3.0 (Blender as a Python module, GPL-3.0), which pip downloads onto the user's computer when the user installs the recipe and presses Install, so FormRig no longer installs it by itself; `fvcore` 0.1.5.post20221221 (Apache-2.0) and `iopath` 0.1.10 (MIT) have no wheel on PyPI and are built from source through the manifest's `source_builds` allowlist, exactly these two names |
| Michelangelo shape encoder | fetched only by the MagicArticulate and Puppeteer recipes, after two acceptances | GPL-3.0 (repository) | LGPL-3.0 (checkpoint card), which disagrees with the code | run only as a separate process; FormRig never links or redistributes it |
| PartField | fetched only by the Puppeteer recipe | NVIDIA licence, non-commercial | same | not used when skinning prediction is off, but still downloaded by that install |
| Qwen3-0.6B (configuration files only) | fetched by the SkinTokens recipe | Apache-2.0 | not used | |

The five recipes are installed with `backend/adapters/byo/loader.py install <id> --accept-license` (and `--accept-conflicts` for the four with a conflict note; Make-It-Animatable has none), which prints each licence note first and refuses without the flags. Nothing is downloaded by that command. A recipe manifest may carry `source_builds`, a list of exact package names that must also be pinned with `==` in its requirements; the model installer then passes `--no-binary <names>` after `--only-binary :all:`, so only those packages may be built from source and every other package still has to be a wheel (checked 2026-11-03: fvcore and iopath built and imported, a third sdist-only package was still refused).

## Datasets and data provenance

| Item | Status | Licence | Obligation or caveat |
| --- | --- | --- | --- |
| 100STYLE | bundled (6 clips) | CC BY 4.0 | see Bundled motion data |
| CMU Graphics Lab Motion Capture Database | bundled (5 trials) | its own terms | see Bundled motion data |
| ICT-FaceKit Light | bundled as a converted binary | MIT | see Bundled face template |
| Articulation-XL2.0 | not distributed; training data of UniRig, MagicArticulate, Puppeteer and SkinTokens | cc-by-4.0 label, built from Objaverse and Objaverse-XL objects that carry individual licences | the label does not settle the licences of the objects |
| VRoid Hub, ModelsResource | not distributed; training data of SkinTokens | not reviewed | unconfirmed |
| Mixamo characters and animations | not distributed; training data of Make-It-Animatable | Adobe Mixamo terms, not reviewed | FormRig never uses Mixamo animations or code |
| MPFB2 bodies (CC0), formfabric assets | test material only, not shipped | CC0-1.0 | |

## Not used, by policy

Autodesk FBX SDK, Blender and `bpy`, PyMeshLab, MeshLib, pymeshfix, TetGen, CGAL, Pinocchio's library, SMPL and SMPL-X, AMASS, LAFAN1, Bandai Namco motion data, Mixamo animations, MetaHuman assets, and non-commercial model weights in anything FormRig ships or installs by itself (PartField is only reachable through the user-installed Puppeteer recipe, with its licence shown first). Reasons and sources: `DEV_PLAN.md` (planning sidecar), Dependencies to clear.
