# Licences

FormRig is licensed under the Apache License 2.0 (`LICENSE`), Copyright 2026 NodeAgentc, Inc. This file lists every third-party item that ships with FormRig or builds it, as of v0.1.0, with its licence and what the licence asks of us. Licences were read from each package's own metadata (Cargo, npm lock, Python distribution metadata) on 2026-11-01.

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

Build only (not shipped): typescript 7.0.2 (Apache-2.0), vite 8.3.5 (MIT), @types/three 0.186.0 (MIT).

## Engine (Rust, `native/`, ships inside the Python module)

53 crates, all MIT, Apache-2.0, BSD, ISC, zlib or Unlicense. Direct dependencies: pyo3 0.29 (MIT OR Apache-2.0), gltf 1.4.1 (MIT OR Apache-2.0), ufbx 0.11 (MIT OR Unlicense), zip 2 (MIT), glam 0.34 (MIT OR Apache-2.0), serde and serde_json (MIT OR Apache-2.0). Full list: `cargo metadata` in `native/`.

## Desktop shell (Rust, `src-tauri/`, linked into the app binary)

469 crates, all permissive except:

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

## Not used, by policy

Autodesk FBX SDK, Blender and `bpy`, PyMeshLab, MeshLib, pymeshfix, TetGen, CGAL, Pinocchio's library, SMPL and SMPL-X, AMASS, LAFAN1, Bandai Namco motion data, Mixamo animations, MetaHuman assets, non-commercial model weights. Reasons and sources: `DEV_PLAN.md` (planning sidecar), Dependencies to clear.
