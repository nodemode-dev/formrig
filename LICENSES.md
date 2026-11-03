# Licences

FormRig is licensed under the Apache License 2.0 (`LICENSE`), Copyright 2026 NodeAgentc, Inc. This file lists every third-party item that ships with FormRig or builds it, as of v0.8.0, with its licence and what the licence asks of us. Licences were read from each package's own metadata (`cargo metadata --locked` for `native/Cargo.lock` and `src-tauri/Cargo.lock`, the `license` field of every entry in `frontend/package-lock.json`, and the installed Python distribution metadata in the backend venv) on 2026-11-02. Models and datasets are listed with their status further down.

Policy: MIT, Apache-2.0, BSD, ISC, zlib, Unlicense, PSF-2.0 and OFL-1.1 everywhere; MPL-2.0 only for files distributed unmodified; no GPL, LGPL-only or AGPL code in anything distributed; no non-commercial or no-derivatives assets. A new dependency needs the owner's yes.

## The owner's own family code

| Item | Licence | Where |
| --- | --- | --- |
| NodeMode design system: tokens, theme profiles, theme boot, dom-stable helpers, icon style | MIT (owner) | `frontend/src/styles/tokens.css`, `frontend/src/ui/themes.ts`, `frontend/src/ui/dom.ts`, `frontend/src/ui/icons.ts`, `frontend/index.html` |
| Shell, Home, Preferences, menus, status bar ported from formvis and formfabric | Apache-2.0 (owner) | `frontend/src/ui`, `frontend/src/shell`, `frontend/src/styles` |
| Desktop shell, splash and boot sequence ported from formfabric and formvis | Apache-2.0 (owner) | `src-tauri/src`, `frontend/public/splash.html` |
| Engine service and native workspace pattern ported from formfabric | Apache-2.0 (owner) | `backend/`, `native/` |

## Window (frontend, ships in the app)

| Package | Version | Licence | Obligation |
| --- | --- | --- | --- |
| three | 0.186.1 | MIT | keep the copyright and licence notice |
| @tauri-apps/api | 2.11.1 | Apache-2.0 OR MIT | keep the notice |
| @fontsource/inter (Inter font) | 5.3.0 | OFL-1.1 | fonts may be bundled; do not sell the fonts alone; keep the licence |
| @fontsource/jetbrains-mono (JetBrains Mono font) | 5.3.0 | OFL-1.1 | same |

`frontend/package-lock.json` holds 72 packages: the 4 above ship, the other 68 are build only (not shipped). Build only, by licence: Apache-2.0 (23: typescript 7.0.2 with its 20 platform packages `@typescript/typescript-*`, detect-libc 2.1.2, @dimforge/rapier3d-compat 0.12.0), MIT (31: vite 8.3.5, rolldown 1.2.16 and its 15 platform bindings, @oxc-project/types 0.156.0, @rolldown/pluginutils 1.0.1, @types/three 0.186.0, @types/stats.js 0.17.4, @types/webxr 0.5.24, @tweenjs/tween.js 23.1.3, fdir 6.5.0, fflate 0.8.3, fsevents 2.3.3, meshoptimizer 1.1.1, nanoid 3.3.20, picomatch 4.0.7, postcss 8.5.32, tinyglobby 0.2.17), MPL-2.0 (12: lightningcss 1.33.0 and its 11 platform binaries, used by vite to build CSS and not part of the output), ISC (picocolors 1.1.1), BSD-3-Clause (source-map-js 1.2.2). fflate, meshoptimizer, rapier and tween.js arrive as dependencies of @types/three and are not imported by FormRig's code. The loaders in `three/examples/jsm` that FormRig uses (GLTF, FBX) are part of the three package under its MIT licence, and the FBX loader uses the copy of fflate (MIT) that three vendors in `examples/jsm/libs`.

## Engine (Rust, `native/`, ships inside the Python module)

`native/Cargo.lock` holds 73 packages: the 24 FormRig crates (`frg-*`, Apache-2.0) and 49 third-party crates. The third-party crates are all permissive: 34 MIT OR Apache-2.0, 4 MIT, 3 Apache-2.0 OR MIT, 2 Unlicense OR MIT, 1 MIT OR Unlicense (ufbx), 1 Apache-2.0, 1 Apache-2.0 WITH LLVM-exception, 1 MIT OR Zlib OR Apache-2.0 (miniz_oxide), 1 0BSD OR MIT OR Apache-2.0 (adler2), 1 (MIT OR Apache-2.0) AND Unicode-3.0 (unicode-ident, which carries Unicode data under the Unicode licence, a permissive licence that asks to keep its notice). There is no GPL, LGPL or MPL crate in the engine. Direct dependencies: pyo3 0.29 (MIT OR Apache-2.0), gltf 1.4.1 (MIT OR Apache-2.0), ufbx 0.11.5 (MIT OR Unlicense), zip 2 (MIT), glam 0.34 (MIT OR Apache-2.0), serde and serde_json (MIT OR Apache-2.0). Full list: `cargo metadata --locked` in `native/`.

## Desktop shell (Rust, `src-tauri/`, linked into the app binary)

`src-tauri/Cargo.lock` holds 469 packages: FormRig's `formrig` shell (Apache-2.0) and 468 third-party crates across all target platforms (the Linux, macOS and Windows backends; 445 are linked into the binary, the rest are build-time only). By licence, the third-party crates are: 316 offered under MIT and/or Apache-2.0 (some with Zlib, Unlicense, CC0-1.0, MIT-0 or LLVM-exception alternatives), 114 MIT, 18 Unicode-3.0 (the ICU4X data crates and their helpers), 8 that list BSD-3-Clause or 0BSD alone or beside MIT or Apache-2.0, 2 Zlib, 2 Apache-2.0, 1 ISC, and the exceptions below. Unicode-3.0, CC0-1.0, MIT-0 and 0BSD are permissive licences that are not on the short policy list above: Unicode-3.0 asks only that its notice is kept, and the others are alternatives beside MIT or Apache-2.0. The owner should confirm Unicode-3.0 as acceptable. Exceptions:

| Crate | Licence | Obligation |
| --- | --- | --- |
| cssparser 0.37.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.38.0 | MPL-2.0 | distributed unmodified; their source is the published crate on crates.io; this notice points to it |
| r-efi 5.3.0, 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | used under MIT |

Tauri 2, tauri-plugin-shell and tauri-plugin-dialog are MIT OR Apache-2.0.

## Engine service (Python, `backend/`, frozen into the app)

| Package | Version | Licence |
| --- | --- | --- |
| fastapi | 0.141.1 | MIT |
| starlette | 1.10.0 | BSD-3-Clause |
| pydantic, pydantic_core | 2.14.2, 2.50.2 | MIT |
| uvicorn (standard extras: httptools, uvloop, watchfiles, websockets, python-dotenv, PyYAML) | 0.53.0 | BSD-3-Clause (extras MIT, BSD-3-Clause, MIT OR Apache-2.0) |
| python-multipart | 0.0.32 | Apache-2.0 |
| anyio, h11, annotated-types, annotated-doc, typing-inspection | as locked | MIT |
| idna, click | as locked | BSD-3-Clause |
| typing_extensions | 4.16.0 | PSF-2.0 |
| keyring | 25.7.0 (released 2025-11-16) | MIT |
| keyring, all platforms: jaraco.classes 3.4.0, jaraco.functools 4.6.0, jaraco.context 6.1.2, more-itertools 11.2.1 | as resolved | MIT |
| keyring, Linux (Secret Service): SecretStorage 3.5.0, jeepney 0.9.0, cryptography 50.0.2, cffi 2.1.1, pycparser 3.12 | as resolved | BSD-3-Clause, MIT, Apache-2.0 OR BSD-3-Clause, MIT-0, BSD-3-Clause |
| keyring, Windows (Credential Locker): pywin32-ctypes | 0.2.3 | BSD-3-Clause |
| keyring, Python below 3.12: importlib_metadata, zipp | as resolved | Apache-2.0, MIT |

keyring needs no package on macOS (Keychain through ctypes) beyond the all-platform row. Only keyring is pinned in `backend/requirements*.txt`; the rest resolve from its metadata.

Build only: maturin 1.11.5 (MIT OR Apache-2.0); PyInstaller 6.22.3 (GPL-2.0 with the bootloader exception, which allows the frozen app to be distributed under any licence; PyInstaller itself is a build tool and its GPL code does not ship).

## Bundled motion data (assets/clips)

| Item | Licence | Obligation |
| --- | --- | --- |
| 100STYLE dataset, 6 trimmed BVH clips, Ian Mason, https://www.ianxmason.com/100style/ | CC BY 4.0 | credit "The 100STYLE Dataset - Ian Mason", state the changes (trimmed to 299 frames); see `assets/clips/CREDITS.md` |
| CMU Graphics Lab Motion Capture Database, 5 trials as unmodified ASF/AMC in `assets/clips/cmu/` (subjects 16, 143, 141), http://mocap.cs.cmu.edu/ | Own terms, no SPDX id. FAQ (http://mocap.cs.cmu.edu/faqs.php): "The motion capture data may be copied, modified, or redistributed without permission." Home page (http://mocap.cs.cmu.edu/): "This data is free for use in research projects. You may include this data in commercially-sold products, but you may not resell this data directly, even in converted form." | add to acknowledgements: "The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217."; do not sell the data itself; no warranty ("We do not guarantee the quality of the data."); see `assets/clips/CREDITS.md` |

## Bundled face template (native/crates/frg-facefit/assets)

| Item | Licence | Obligation |
| --- | --- | --- |
| ICT-FaceKit Light (neutral head, tongue, teeth and eyeball geometry, landmark indices, 53 expression shapes), Copyright (c) 2020 USC Institute for Creative Technologies, https://github.com/ICT-VGL/ICT-FaceKit | MIT | keep the copyright and permission notice (reproduced in `native/crates/frg-facefit/assets/CREDITS.md` and `NOTICE`); changes: geometry converted by `setup/tools/ict_face_template.py` to metres and a compact binary, lacrimal, eye blend, occlusion and eyelash parts dropped, gums and tongue vertices reordered and split into parts, the expression shapes renamed to ARKit names (browInnerUp and cheekPuff are sums of the left and right shapes), and a tongueOut shape added. The 100 identity PCA shapes and the full ICT model (a different USC licence) are not used |

## Other bundled material

| Item | Licence | Where |
| --- | --- | --- |
| FormRig icon (rendered bone chain with IK rings on a dark tile, supplied by the owner in v0.10.0), its monochrome glyph and the generated icon set | Apache-2.0 (owner, original artwork) | `assets/formrig_icon.png`, `assets/formrig_glyph.svg`, `src-tauri/icons` |
| Unity and Unreal receiver scripts | Apache-2.0 (owner) | `integrations/` |
| Export profile and rig convention tables (facts read from vendor documentation, with sources inside the files) | Apache-2.0 (owner) | `native/crates/frg-export/assets/profiles.json`, `native/crates/frg-convert/assets/profiles.json` |

## Optional add-ons (installed after consent into the data folder, not shipped)

Each add-on is installed by the user into `<data>/addons/<name>/` in its own environment. FormRig shows the licence first and does nothing while Local only is on. The packages that pip resolves inside an add-on environment are fetched onto the user's computer and are not distributed by FormRig; the MediaPipe environment is inventoried below because it holds LGPL libraries.

| Add-on | Pinned | Licence | Notes |
| --- | --- | --- | --- |
| MediaPipe (`mediapipe` Python package, binary wheels only) with the `face_landmarker.task` model bundle (float16, sha256 pinned) | 0.10.32 | Apache-2.0 for the package (as shown in the dialog); the model cards for the three models in a face landmarker bundle (BlazeFace short range, Face Mesh V2, Blendshape V2) each state Apache-2.0, read 2026-11-03 (the pinned file is the `1` path; its contents were not unpacked to confirm they are those versions) | 399 MB measured; the transitive packages are not pinned and are inventoried below |
| Rhubarb Lip Sync (official release archive for the platform) | latest release, sha256 checked when the release API gives one | MIT (its repository also credits BSD, Boost and WTFPL parts) | v1.14.0 Linux archive installed and run on 2026-11-03: 87.2 MB download, 166.6 MB unpacked (the `res/sphinx` models must sit beside the binary); the third-party parts are listed in its `LICENSE.md` and include "Where Am I?" under the WTFPL, which is not on the policy list above and needs the owner's yes; https://github.com/DanielSWolf/rhubarb-lip-sync |
| OpenUSD (`usd-core`, binary wheels only) | 26.11 | TOST-1.0, Apache-2.0 with a trademark change (PyPI metadata says `LicenseRef-TOST-1.0`) | about 224 MB; no dependencies |
| Audio2Face-3D | none | SDK MIT, models NVIDIA Open Model License | a slot only: FormRig never downloads it; the button opens the licence page |

MediaPipe add-on environment, as resolved by pip for `mediapipe==0.10.32` on Linux x86-64 and Python 3.12.3 on 2026-11-03 (19 distributions including pip; macOS and Windows resolve the same names with platform wheels). Licences are from each package's own metadata. Direct requirements of mediapipe: absl-py 2.5.1 (Apache-2.0), numpy 2.5.4 (BSD-3-Clause AND 0BSD AND MIT AND Zlib AND CC0-1.0), sounddevice 0.5.6 (MIT), flatbuffers 25.12.19 (Apache-2.0), opencv-contrib-python 5.0.0.93 (Apache-2.0 for OpenCV, see the exception below), matplotlib 3.11.2 (PSF-based matplotlib licence). Further packages: cffi 2.1.1 (MIT-0), pycparser 3.12 (BSD-3-Clause), contourpy 1.4.0 (BSD-3-Clause), cycler 0.12.1 (BSD), fonttools 4.68.0 (MIT), kiwisolver 1.5.1 (BSD), packaging 26.3 (Apache-2.0 OR BSD-2-Clause), pillow 13.0.0 (MIT-CMU), pyparsing 3.3.3 (MIT), python-dateutil 4.0.0 (BSD-3-Clause), tzdata 2026.6 (Apache-2.0), pip 24.0 (MIT). No GPL or AGPL package. Exception to the policy above: the `opencv-contrib-python` wheel (116 MB of bundled libraries) ships FFmpeg (libavcodec, libavformat, libavutil, libavfilter, libswscale, libswresample, libavdevice) under LGPL-2.1 and, because it is the non-headless wheel, Qt 5.15 (LGPL-3.0), alongside libvpx, libaom, libavif, libpng, OpenSSL 1.1.1k and X11 and xcb libraries; numpy ships libgfortran and libquadmath (GPL-3.0 with the GCC runtime library exception). These are dynamic libraries inside a user-installed environment that FormRig neither links nor redistributes, but the owner should accept that explicitly. `opencv-contrib-python-headless` 5.0.0.93 has the same OpenCV code without Qt; it was tested here with `mediapipe` installed `--no-deps` and the detector gave identical landmarks (largest coordinate difference 0 on three views of the Michelle head), but mediapipe 0.10.32 requires `opencv-contrib-python` in its own metadata, so the swap needs a two-step pip install, not a pin change, and is not made.

## AI rigging models and services

FormRig contains only its own thin adapters (Apache-2.0) for these. No upstream code, weights or GPL text is stored in the repository. Code and weights are fetched after the user accepts the licences, by pinned commit and by sha256 when known, into `<data>/models/<id>/` (built in) or `<data>/models/byo/<id>/` (recipes), each in its own environment and process. The review of each repository, checkpoint and training set, with sources and the items that could not be confirmed, is `backend/adapters/LICENCES.md`.

| Model | Status | Code | Weights | Conflicts and notes |
| --- | --- | --- | --- | --- |
| Stub | built in, no download | Apache-2.0 (owner) | none | places a humanoid skeleton from the mesh |
| Make-It-Animatable (commit 8fb5138) | built in, downloaded on consent (about 2.3 GB) | MIT | Apache-2.0 (Hugging Face card) | trained on Mixamo data whose terms were not reviewed; needs the gated `bones.fbx` template from the `jasongzy/Mixamo` dataset, which the user obtains with their own account; its Auto-Rig Pro submodule (GPL-3.0) is never fetched or called |
| Tripo, Meshy, Anything World | built in as cloud adapters, no download | adapters Apache-2.0 (owner) | none; the vendor returns a rigged GLB | the user's own key, Local only off, vendor terms apply to what is uploaded |
| UniRig (commit 6793c66) | bring-your-own recipe, not built in | MIT | MIT (Hugging Face card) | vendors Michelangelo files headed GPL-3.0 in a repository whose LICENSE says MIT; trained on Articulation-XL2.0 |
| SkinTokens (commit 273b691) | bring-your-own recipe, not built in | MIT | MIT (Hugging Face card) | vendors 15 Michelangelo-derived files without a licence header, licence status unconfirmed; training data includes VRoid Hub and ModelsResource, terms not reviewed |
| MagicArticulate (commit de2172d) | bring-your-own recipe, not built in | Apache-2.0 | Apache-2.0 (Hugging Face card) | imports the GPL-3.0 Michelangelo code at run time and downloads its LGPL-3.0 checkpoint; needs the OPT-350m configuration file (OPT licence) |
| Puppeteer (commit 1c0f9fc) | bring-your-own recipe, not built in | Apache-2.0 | Apache-2.0 (Hugging Face card) | the same Michelangelo conflict; the skinning stage needs PartField under the NVIDIA licence, non-commercial research and education only |
| Michelangelo shape encoder | fetched only by the MagicArticulate and Puppeteer recipes, after two acceptances | GPL-3.0 (repository) | LGPL-3.0 (checkpoint card), which disagrees with the code | run only as a separate process; FormRig never links or redistributes it |
| PartField | fetched only by the Puppeteer recipe | NVIDIA licence, non-commercial | same | not used when skinning prediction is off, but still downloaded by that install |
| Qwen3-0.6B (configuration files only) | fetched by the SkinTokens recipe | Apache-2.0 | not used | |

The four recipes are installed with `backend/adapters/byo/loader.py install <id> --accept-license --accept-conflicts`, which prints each licence note first and refuses without both flags. Nothing is downloaded by that command.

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
