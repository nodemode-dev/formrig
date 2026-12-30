<p align="center">
  <img src="assets/app-icon/formrig-256.png" width="128" height="128" alt="FormRig icon: the Form family rigging mark">
</p>

<h1 align="center">FormRig</h1>
<p align="center">
  <b>Character rigging; a rigging studio for the Form family.</b><br>
  Skeleton, skin, controls, face and retargeting from any mesh, on a Rust engine with a three.js viewport,<br>
  from the FormAI family of apps; agents drive it over MCP. Runs locally, no account.<br>
  Free and open-source under Apache-2.0.
</p>

<p align="center">
  <img alt="version 0.23.2" src="https://img.shields.io/badge/version-0.23.2-eef0f4?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/rust-1.99.1-f97316?style=flat-square&logo=rust&logoColor=white">
  <img alt="TypeScript" src="https://img.shields.io/badge/typescript-vite-3178c6?style=flat-square">
  <img alt="macOS, Windows, Linux" src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-native-2f7bf5?style=flat-square">
  <img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-Apache--2.0-3a3a3a?style=flat-square">
  <img alt="Status: Live - v0.23.2" src="https://img.shields.io/badge/status-Live%20--%20v0.23.2-2ea043?style=flat-square">
</p>

<p align="center">
  <a href="https://formai.tools/"><b>Download FormRig on formai.tools</b></a> ·
  <a href="#run-it-from-source">Run it from source</a>
</p>

<p align="center">
  <img src="docs/images/formrig-hero.png" alt="FormRig with a rearing horse statue open in the viewport, its generated quadruped skeleton drawn over the model and the joint tree in the Skeleton tab on the right" width="100%">
  <br>
  <sub>A horse statue (CC0, Poly Haven) with a quadruped skeleton built from guessed markers.</sub>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#everything-in-the-box">In the box</a> ·
  <a href="#built-for-agents">Agents</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#download">Download</a> ·
  <a href="#run-it-from-source">Run from source</a>
</p>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>Any mesh in</h3>
      Open GLB, glTF, FBX, OBJ, STL, PLY or VRM, place markers or let FormRig guess them, and build a skeleton for the body at hand.
    </td>
    <td width="25%" valign="top">
      <h3>Skin that holds</h3>
      Bind with voxel, closest bone or heat weights, then read a quality report and paint weights with layers and masks.
    </td>
    <td width="25%" valign="top">
      <h3>Local and private</h3>
      No account and no upload. The network stays off unless you switch a cloud service on with your own key.
    </td>
    <td width="25%" valign="top">
      <h3>Agent-ready</h3>
      The window, the palette and an MCP server call the same 191 commands from one registry.
    </td>
  </tr>
</table>

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/formrig-skin.png" alt="The Skin tab after binding the horse, with the bind settings and a quality report scoring 100 with Binding, Bleed and Range of motion passing" width="100%">
      <br><sub>A voxel bind and its quality report.</sub>
      <h3>Bind and check</h3>
      Per-part binding with four or eight influences, a report that scores the result, and range of motion cards for left and right limbs.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/formrig-export.png" alt="The Export tab listing GLB, glTF, VRM, Unity Humanoid and Unreal Mannequin with axis, unit and pose options below" width="100%">
      <br><sub>Export profiles with axis, unit and pose options.</sub>
      <h3>Every target</h3>
      Export GLB, glTF, FBX, VRM and BVH, plus USD with the optional OpenUSD add-on. Profiles for Unity, Unreal and Godot are provided, with a T pose or A pose output.
    </td>
  </tr>
</table>

## Everything in the box

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>Rig and skin</h4>
      Humanoid · Quadruped · Bird · Multi-leg · Tentacle · Prop · Mechanical · Markers · Voxel, closest bone and heat bind · Weight paint · Delta mush · Dual quaternion
    </td>
    <td width="33%" valign="top">
      <h4>Controls and motion</h4>
      IK and FK · Space switching · Spline spines · Foot roll · Faces and ARKit shapes · Spring chains and bone grids for skirts (export to VRM today) · Lip sync · Retarget FBX and BVH motions; 11 clips are bundled and you bring your own motions · A motion library add-on of 471 Rocketbox clips (MIT) with procedural idles and loops · Face controls (18 poses on 72 controls, tracker names) and seeded eye motion clips
    </td>
    <td width="33%" valign="top">
      <h4>Formats</h4>
      Opens: GLB · glTF · FBX · OBJ · STL · PLY · VRM · BVH as a motion in Retarget · Saves: GLB · glTF · FBX · VRM · BVH · USD with the OpenUSD add-on · A game GLB on a reduced humanoid skeleton with 4 influences, sparse morphs and clips · Native: <code>.frig</code>
    </td>
  </tr>
</table>

## Built for agents

191 commands live in one registry in `native/crates/frg-commands`; the window, the palette and the MCP server all call them.

```sh
./formrig agents install         # writes .mcp.json (Claude Code and Grok Build), .codex/config.toml, .cursor/mcp.json, opencode.json and Antigravity's ~/.gemini/config/mcp_config.json, installs the skills
./formrig run mcp                # MCP server on stdio for Claude Code, Codex, OpenCode, Grok Build, Cursor and Antigravity
./formrig run mcp --check        # print the server's name, version and tool count, then stop
```

`.mcp.json`, `.codex/config.toml` and `.cursor/mcp.json` are already wired in this repo. The `formrig-rigging` skill rigs a character end to end. See [`AGENTS.md`](AGENTS.md).

Inside the app, the agent dock opens Claude Code, Codex, OpenCode, Grok Build, Cursor and Antigravity in tabs beside the viewport, each connected to FormRig's tools, and Ollama with the model you chose. A program that is not on the computer yet has an Install button that runs its maker's official installer in a dock tab, with the command shown.

## Providers and the Assistant

Preferences, Providers holds the language model providers: OpenCode, OpenCode Go, Anthropic, OpenAI, xAI, Google, OpenRouter, Ollama and LM Studio are ready, and you can add any OpenAI-compatible address of your own with its key and model (typed, or picked from the provider's model list). OpenCode picks the right endpoint per model. Keys live in your system's password store; where there is none, in an encrypted file readable only by you, with its key kept in your config folder. A key is sent only to its own provider. With Local only on, only a provider on this computer is reached.

The Assistant is a tab of the agent dock (Window, Assistant). Ask it in words and it runs FormRig's own commands, the ones in the menus, in the open window, where you see each change and can undo it. It is off until you turn it on in Preferences, Providers.

## Menus and the titlebar

On Linux and Windows FormRig draws its own titlebar: its mark, the menus, the title, and minimise, maximise and close, with the window's edges to resize it. On Linux, Preferences, Workspace, "Use the desktop's titlebar" puts the desktop's titlebar back with the menus in a row under it, from the next start. On a Mac the menus are in the menu bar at the top of the screen, never inside the window.

## Android

FormRig for Android is the same window and the same Rust engine, run inside the app, for Android 14 and newer on 64-bit ARM. On a large screen with a mouse (DeX, Chromebook-class and desktop mode) it is the desktop layout; on a tablet it is touch-sized; on a phone it is one column. The full menu row stays on every size and scrolls sideways when it does not fit. `.frig`, `.frgreturn` and model files open from other apps, and anything you save or export can be saved to the device.

AI rigging models, cloud rigging, add-ons and the terminal are not available on Android: they run programs of their own, which Android does not allow, and the app says so where you would use them. Every rigging tool of the engine works. The dock has the Assistant, Ollama by its address, and a Termux tab that starts Claude Code, Codex, OpenCode or Grok Build in Termux once Termux allows it (the tab shows the two steps). The APK is built by `setup/build_android` and released from FormCompiler; see [`android/README.md`](android/README.md).

## Under the hood

- **Engine:** a Rust workspace with one crate per area, exposed to Python as `frg_engine` (`native/`). The document, skinning, weights, controls, face and morph crates come from form3d, the Form family's shared 3D engine pack in [formai-binaries](https://github.com/nodemode-dev/formai-binaries), pinned by the record `native/form3d.json` and unpacked to `vendor/`.
- **Window:** vanilla TypeScript and Vite with a three.js viewport, 26 themes and 30 languages (`frontend/`).
- **Service:** a FastAPI engine service on 127.0.0.1:8370 that hosts files, jobs and the AI adapters (`backend/`).

<!-- formbench:start -->
## FormBench

<p>
  <a href="https://formai.tools/benchmarks/formrig/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://formai.tools/benchmarks/formrig/score-dark.svg">
      <img src="https://formai.tools/benchmarks/formrig/score.svg" alt="FormRig's current FormBench scores: Parity and Beyond" width="720">
    </picture>
  </a>
</p>

How FormRig compares with what it replaces and with its open rivals, check by check: [formai.tools/benchmarks/formrig](https://formai.tools/benchmarks/formrig/). The picture always shows the newest scores.
<!-- formbench:end -->

## Download

| Platform | Download | Release |
|---|---|---|
| macOS | [Download FormRig for macOS](https://formai.tools/get/formrig/macos) | [FormRig releases on FormCompiler](https://github.com/nodemode-dev/formcompiler/releases?q=formrig-v&expanded=true) |
| Windows | [Download FormRig for Windows](https://formai.tools/get/formrig/windows) | [FormRig releases on FormCompiler](https://github.com/nodemode-dev/formcompiler/releases?q=formrig-v&expanded=true) |
| Linux | [Download FormRig for Linux](https://formai.tools/get/formrig/linux) | [FormRig releases on FormCompiler](https://github.com/nodemode-dev/formcompiler/releases?q=formrig-v&expanded=true) |

All FormRig builds are compiled and released from [FormCompiler](https://github.com/nodemode-dev/formcompiler); this repo holds the source.

## Run it from source

Prefer it in your browser, or want to contribute? Run the web UI straight from this repo.

**Requires:** Node 22, Python 3.12+ and Rust 1.99.1 (pinned in `rust-toolchain.toml`). Linux desktop builds also need the WebKitGTK 4.1 development packages.

```sh
git clone git@github.com:nodemode-dev/formrig.git
cd formrig
./formrig_oc_install     # installs the backend, builds the engine, installs the frontend
./formrig                # backend on 8370, web UI at http://localhost:5370
```

`./formrig desktop dev` opens the desktop window instead. On Windows use `formrig_oc_install.bat` and `formrig.bat`.

The engine build first downloads the form3d engine pack named in `native/form3d.json`, checks its SHA-256 and unpacks it to `vendor/form3d-<version>/`; a mismatch stops the build and installs nothing. `./formrig engine fetch` does only that step.

| Service | URL | Notes |
|---|---|---|
| Frontend | http://localhost:5370 | Vite dev server, HMR on 5371, `server.host` false |
| Backend | http://127.0.0.1:8370 | FastAPI, local only; `./formrig serve` also serves the built interface |

| Variable | Purpose |
|---|---|
| `FORMRIG_DATA_DIR` | where projects, models, received files and settings live (default `~/Formrig`) |
| `FORMRIG_PORT` | the backend port (default 8370) |
| `FORM3D_ARCHIVE` | a local `form3d-<version>.tar` to use instead of the download; it is still checked against `native/form3d.json` |
| `FORM3D_MOTION_ARCHIVE` | a local `form3d-motion-<version>.tar` for the Motion library add-on and `./formrig motion fetch`; it is still checked against `native/form3d-motion.json` |
| `FORMRIG_MOTION_PACK` | an already unpacked form3d-motion folder for the engine to read instead of `<data>/addons/motion/` |

> [!IMPORTANT]
> **Status:** live. FormRig is built and released for macOS, Windows and Linux. See [`CHANGELOG.md`](CHANGELOG.md).

**Contributing:** branch from `main`, keep changes to source here, and leave packaging and releases to formcompiler. See [`CONTRIBUTING.md`](CONTRIBUTING.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md), [`BRANCHING.md`](BRANCHING.md) and [`AGENTS.md`](AGENTS.md). Report security issues privately as [`SECURITY.md`](SECURITY.md) describes.

## Repository

| Path | What it is |
|---|---|
| `native/` | Rust engine workspace and the command registry; `form3d.json` pins the form3d engine pack, `form3d-motion.json` pins the motion library download, `form3d-tests/` holds FormRig's tests of its crates |
| `vendor/` | the unpacked form3d pack, written by `setup/form3d.py`, not in git |
| `frontend/` | Vite app: shell, three.js viewport, inspector tabs |
| `backend/` · `src-tauri/` | FastAPI engine service · Tauri 2 desktop shell with the engine as a sidecar |

Docs: [`.docs/wiki`](.docs/wiki) · Agents: [`CLAUDE.md`](CLAUDE.md), [`AGENTS.md`](AGENTS.md) · Contributing: [`CONTRIBUTING.md`](CONTRIBUTING.md), [`BRANCHING.md`](BRANCHING.md)

---

## Maintainers

| Maintainer | Role |
|---|---|
| [@nodemode-ai](https://github.com/nodemode-ai) | Owner |
| [@gbarnai](https://github.com/gbarnai) | Co-owner |

Code owners are set in [`.github/CODEOWNERS`](.github/CODEOWNERS).

## License

FormRig is licensed under the Apache License 2.0 ([`LICENSE`](LICENSE), SPDX `Apache-2.0`). Copyright 2026 NodeAgentc, Inc. Third-party notices: [`NOTICE`](NOTICE), [`LICENSES.md`](LICENSES.md) (what each component is and why) and [`THIRD-PARTY-NOTICES.txt`](THIRD-PARTY-NOTICES.txt) (their full licence texts).

<sub>Screenshot content: a CC0 model from Poly Haven.</sub>

<sub>FormRig is still being actively developed and tested.</sub>
