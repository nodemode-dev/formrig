# Troubleshooting

Start with `./formrig doctor`. It checks Node, Python, Rust, the venv, the engine module, the frontend packages, the interface translations and the two ports, and prints `ready` or the lines to fix.

## Install and start

| Symptom | Cause and fix |
| --- | --- |
| Engine routes answer 503 "the engine module is not built" | `frg_engine` is not installed in the backend venv (backend/venv). Run `./formrig engine build`. `/api/health` shows `engine.native` as false until then |
| `engine build` is slow or the machine stalls | the first build compiles every crate. On a small machine run one build at a time |
| Rust errors about the toolchain | `rust-toolchain.toml` pins 1.99.1. Install rustup from https://rustup.rs and let it fetch the toolchain, or run `rustup toolchain install 1.99.1` |
| Port 8370 or 5370 is in use | set `FORMRIG_PORT` or `FORMRIG_FRONTEND_PORT`. Vite uses `strictPort`, so it will not pick another port by itself |
| Pressing Ctrl+C left a server running | find the process id and stop that process. Do not kill by pattern. A service started from the desktop shell exits within about 2 seconds of the shell |
| Desktop build fails on Linux | install the WebKitGTK 4.1 development packages that `./formrig install-desktop` lists |
| The window shows "engine down" | the service is not running or is on another port. Start `./formrig backend` and reload |

## Import and check

| Symptom | Cause and fix |
| --- | --- |
| Import is refused: animation-only FBX | the file has no mesh. Import it as a clip, see [Retarget](Retarget) |
| A second skin is missing | only the first glTF skin is kept; the warning says which meshes lost weights |
| PLY not read | big endian PLY is refused |
| The model faces sideways or lies down | Check tab: fix Up axis, then Facing. A Z up model reports facing unknown until the up fix is applied |
| Guessed markers are far off | an A pose or an unusual body. Drag them, or use Only missing after placing a few by hand |

## Skin

| Symptom | Cause and fix |
| --- | --- |
| Bleed between arm and torso | try the Voxel method with a higher resolution, mark small pieces Rigid, or paint and use Prune and Limit |
| Range of motion fails at hips or shoulders | usually topology. Add helpers in [Deform](Deform) |
| Rebind lost your painted weights | Bind replaces the skin. Keep the current weights as a candidate first, then blend them back, see [AI models](AI-Models) |
| A locked joint will not change | unlock it; every weights tool leaves locked joints alone |
| Paste says "copy some weights first" | the copy buffer belongs to the open document and is emptied when you open, import or start a document. Copy again |
| The transfer source list says No meshes read | the file could not be read; the reason shows under the list. Choose a GLB, FBX or similar with a mesh |
| A transfer result warns about low confidence pieces | some pieces of the target had fewer than three matched vertices. Raise the reach or Normal angle, or turn on Fit to target size |
| Corrective generate refuses a joint | the message ends with the number of usable and singular vertices. A joint where dual quaternion equals linear blend refuses because there is nothing to correct |
| Some images are missing after save and reopen | update to 0.11.0, which keeps the specular colour image and images no material uses. FBX lists the specular slot as left out |

## Face

| Symptom | Cause and fix |
| --- | --- |
| The face landmarks are refused | the model has no eyeballs and the nose relief is outside 10 to 60 percent of the eye distance. Assign the roles of the parts by hand, or use a head model |
| MediaPipe AI landmarks say the add-on is missing | install it from the Face tab after accepting its licence, with Local only off |
| Lips or lids are off on a stylised head | drag the lip and lid landmarks, then rebuild |
| Lip sync does nothing | the face has no `jawOpen` and viseme shapes yet. Generate shapes first. A Hybrid face has no full `jawOpen`; generate with the Shapes profile for lip sync |
| The mouth was not found | a stylised head with no clear mouth, or a head whose closed mouth has no slit. Press Mouth left, Mouth right and Lower lip in turn and click the model, see [Face](Face) |
| The mouth landmarks sit low or the chin is on the chest | update to 0.11.0, which finds the mouth from a real lip slit and stops the chin search at the neck. Drag the landmarks if the head has neither |
| Hybrid jawOpen moves only the lip on a head with a thin neck | the fit now reaches skin below the chin (the Neck row on the card). If Neck reads 0, the skin already extends below the chin |
| Synthesise a tongue says it was not synthesised | the tongue joints are missing. Build the face at the Standard or Rich tier first |
| The lips do not meet with mouthClose and jawOpen both at 1 in Hybrid | leave Turn with the jaw on. The card shows Seal and Plain gaps in millimetres |
| A cloth grid says its sideways links are not kept in VRM | expected: each column runs as its own chain in a VRM. Fit the columns or accept the difference |
| A Hybrid jaw stayed a full shape | the card gives the reason: the jaw explained too little of the motion (under 60 percent), or the lip arc was too far off, or there is no jaw. Raise the Jaw angle limit or use Shapes |
| `tongueOut` is missing | the head has no tongue part, so it is left out. Set Tongue to Empty shape if a tool needs all 52 names |
| A cloth grid column is marked in the Check list | that column strays more than 10 percent of its chain length when the sideways links are removed, as a VRM would. The VRM will move differently from the grid; accept it or use fewer, stiffer columns |
| VRChat limits says Over the limits | a component has more than 128 transforms or there are more than 4 global colliders; the chains over are listed |

## Export

| Symptom | Cause and fix |
| --- | --- |
| Export is disabled | the Check lists an error that is not fixed on export. Read the finding's hint and fix it |
| Unity cannot find a Humanoid | the rig is missing required bones (hips, spine, head, three leg and three arm bones per side). Use the joint map in [Convert](Convert) |
| A GLTFExporter in three says "Morph target name not found" after loading an FBX | export FBX with numbered blend shape names (the `morph_names` option) |
| formcraft cannot convert a FormRig FBX | turn off the embedded animation option for that export |
| USD says the add-on is needed | install OpenUSD from the Export tab, with Local only off |
| The armpit pinches after a T pose or A pose export | leave Armpit repair on Automatic, which tries Fit weights, smoothing, delta mush and a helper joint and keeps the best (on Michelle and Soldier at 45 and 30 degrees all eight sides met the limits). If a limit is still missed (volume outside 0.90 to 1.10 or an edge under 0.6 of rest), lower the Arm angle, or set Pose applies to Keep the mesh, which poses nothing |
| A rig stretches into long edges after a pose bake | update to 0.11.0. Earlier versions mixed bind frames on rigs whose joints sit under a scaled parent (Soldier) |
| A fox or horse export has odd hoof or hind leg edges | the exported copy uses the quadruped reference pose. The hip edges are fitted when Armpit repair is Automatic or Fit weights (Horse: none above 1.6, was 2 at up to 2.38); with Armpit repair Off, or on the Fox (longest edge 1.60), a few can stay long. Keep the mesh avoids it |
| An FBX shows no textures in the target | the images are in the `NAME.textures` folder beside the file (keep it with the FBX), or set Textures to In the file. Occlusion and metallic-roughness maps cannot be written to FBX |
| Helpers add says something was left out | adding that helper would have lowered the range of motion, so it was skipped. Turn off protect_rom in `helpers.add` to force it |
| A retargeted foot is still sliding | set Foot contact to Steady; for an in place clip set Ground speed to Auto (or a number) so stances are found |
| A four-legged retarget finds few stances | set Foot contact to Animal and Ground speed to Auto. Since 0.12.0 the Fox Walk reaches a duty of 0.55 and the Run about 0.34; a clip whose paw rolls a lot may still be sparse |
| Retarget lengths look 10 or 100 times off | the document unit is wrong. Check the Document units card in the Check tab and press Find from the model size, or set the unit by hand |
| Received edits shows nothing | the editor script writes to the `Return` folder of the GoF folder; with FormRig running it finds the folder through the engine.json file in the data folder (`FORMRIG_DATA_DIR` moves it). The return needs its `.frgreturn` file as well as the GLB, and appears within a second after the files stop changing |
| Received edits says the file was sent from a different model | the document open now is not the one that was sent. Open that project first, or apply anyway if you know the two match |
| Apply edits reads Apply by transfer | the returned mesh does not line up with this one vertex for vertex (it was re-meshed, or its vertices were welded or split). Weights are moved over by closest point, which changes some rows by more than the editor's own edits did |
| Received edits reports more rows than you edited | an FBX holds one weight row per position, so the unedited half of a hard edge pair can read as edited. Send a GLB, or check the list of rows before you apply |
| Merge down is refused | the pair is not two Over layers, or the layer's weight coverage exceeds its blend coverage, so the two cannot be merged exactly. Flatten the stack instead, which writes the composite |
| A layer mode other than Over is refused | only Over is built; Add and Replace influences are not |
| Weight import matches few vertices | the counts differ, so the match fell back to Position; raise Match distance a little, or choose UV. A Maya XML written by another tool may not follow the layout FormRig reads; try Maya JSON or export with FormRig |
| The blend mask preview looks like linear blend | no blend mask is painted yet (the panel says so). Choose the Blend mask channel and paint or flood a value |
| Rhubarb will not install, "HTTP Error 403: Forbidden" | the network policy blocks the release list on `api.github.com`. Allow it, then install again |
| Make-It-Animatable install ends at 32 percent with "No matching distribution found for fvcore" | the manifest of an older copy of the recipe lacks the `source_builds` list. Install the recipe again with `--force` from v0.13.0 or later; see [AI models](AI-Models) |
| The MediaPipe add-on says it was installed by an earlier version | it works as it is. Remove it and install again to get the smaller package set without the Qt libraries |
| Hands drift or the pelvis dips on a retarget | turn on Hands Reach, or Pelvis limit with a larger Vertical; the status line reports the goal error, drop and released frames |
| A Fox BVH written by FormRig will not retarget onto a horse | both must be four-legged skeletons; leave Four-legged on Auto. Left and right are read from the forward direction, so a skeleton facing sideways reads wrongly |
| A CMU walk leans the head | the upper neck joint is shared with the lower neck since 0.11.0. A raw lean of a few degrees remains in some trials |

## Network, models and keys

| Symptom | Cause and fix |
| --- | --- |
| "Local only is on" when installing or testing | turn it off in Preferences, AI Models, and back on afterwards |
| A model says it cannot run | the reasons are listed: no NVIDIA GPU, not installed, or a missing file. Use a cloud model or the geometric bind |
| Make-It-Animatable (recipe) says `bones.fbx` is missing | accept the terms of the Hugging Face dataset jasongzy/Mixamo with your own account and save `bones.fbx` as the message says |
| A recipe install refuses | repeat with `--accept-license`, and `--accept-conflicts` for the Michelangelo-based recipes (not needed for Make-It-Animatable). See [AI models](AI-Models) |
| The key status says a file is used | the system has no password store (a headless Linux session). The key file is readable only by you. Install a Secret Service provider such as GNOME Keyring to move it |

## Agents

| Symptom | Cause and fix |
| --- | --- |
| The MCP client cannot start the server | run `./formrig install` first; `./formrig mcp` needs the backend venv |
| Tool calls fail with `no_skeleton` or `no_skin` | the error's hint names the tool to call first, see [MCP](MCP) |
| An outside client cannot start `formrig-engine mcp` | give the full path of the engine program with `mcp` as the only argument; a first argument that is neither `mcp` nor an option exits with code 2 |

## Android

| Symptom | What to do |
| --- | --- |
| The Android build stopped fetching Chaquopy's Python runtime with HTTP 429 (0.17.0) | Fixed in 0.17.1: `setup/android_wheels.py` falls back to Google's mirror of Maven Central and checks the pinned SHA-256. Update the checkout |
| The build stops with "does not match its pinned SHA-256" | A source served a different file. Do not change the pin; retry later or report it |
| A tool says it is not available on Android | AI models, cloud rigging, add-ons and the terminal need programs Android does not let an app run. Use the desktop app for those. See [Android](Android) |

## Reporting a problem

Say the version (`./formrig help` prints it), the platform, the command or button, and the exact message. Do not attach models you do not have the right to share.
