# Motion library

The motion library is 471 animation clips (walking, running, idling, sitting, talking, gestures, turns, reactions and handling objects) that FormRig retargets onto your character. The clips are the Microsoft Rocketbox animations (MIT, Copyright (c) 2020 Microsoft), converted to form3d's clip format by the form3d-motion pack and read by form3d's `frg-motion`. They are recorded on two adult performers.

The library is an add-on: nothing is bundled and nothing is downloaded until you accept the licence in the dialog. It is 82 MB, kept in `<data>/addons/motion/`. With Local only on (see [Cloud and Local only](Cloud-and-Local-Only)) the download is refused.

## Install

Open Motion library in the clip strip and press Download. The dialog lists the two licence parts: the Rocketbox clips (MIT) and the pack's own text (Apache-2.0). FormRig checks the archive against the SHA-256 it carries (`native/form3d-motion.json`) and unpacks nothing if the hash differs. Remove deletes the folder.

From a terminal, `./formrig motion fetch` does the same without the window. `FORM3D_MOTION_ARCHIVE=/path/to/form3d-motion-0.1.0.tar` uses a local copy of the archive, still checked, in both the add-on and the script. `FORMRIG_MOTION_PACK` names an already unpacked pack folder and is used as is.

## Retarget a library clip

1. Import a character with a skeleton. The pelvis and both legs must be found in the Retarget chain map (see [Retarget](Retarget)); the other chains are used when they exist, so a skeleton without fingers or toes still works. Characters on the Momentum Human Rig skeleton (`c_spine0`, `c_head`, `l_upleg` and so on), the kind FormFabric and FormCharacter make, are mapped by name since 0.22.0. When the button is greyed, the reason is shown under the options.
2. Open Motion library, search or pick a category, and choose a clip. The list shows the clip's category and length.
3. Set the options and press Retarget. The new clip is selected and plays.

| Option | Meaning |
| --- | --- |
| Root motion | Keep, or In place to remove the hips' horizontal travel from the new clip |
| Plant feet | Puts ankles that were planted in the source exactly on the floor in the knee plane, without stretching a leg (default on) |
| Body IK | Draws planted ankles to their holds with a full-body IK before the stance pass (default on) |
| Name | Name of the new clip from Retarget, Idle or Loop; empty uses the library clip's name, Idle, or the clip's name followed by loop |

Rotations are carried relative to the clip's own bind pose by joint name through the chain map, so the mapping you set in Retarget (including chains you edited or turned off) is the mapping used here. Chains with a different number of joints are matched by length fraction. The root's travel is scaled by the ratio of the two pelvis heights. Foot contacts are found on the source clip and held on your character. Warnings from the retargeter, such as a floor taken from the joints because no foot is skinned, are listed under the buttons.

With Plant feet off the result line says so instead of counting plants. In the command palette, Retarget from Motion Library opens this panel, Loop Clip loops the clip that is playing and Procedural Idle makes an idle; searching "motion" finds them.

Idle makes a looping idle from the engine's relaxed stance: breathing, a slow weight shift, head drift and arm sway, seeded so the same seed gives the same clip, with the feet held where the stance planted them. Loop makes a looping copy of the clip that is playing: the first frames are crossfaded into the end and the hips' horizontal travel is blended as velocity, so a walk keeps advancing.

## How the character is seen

The engine builds a metre-scale model of your character for the retargeter: Y up, Z forward, X to the character's left, the floor at zero. The axes are found from the hips, head and upper legs (snapped to the nearest axis within four degrees), the unit from the document's units, and the floor from the lowest vertex that the foot joints carry. Everything is converted back into your document's own axes and units when the clip lands, so nothing in the document is rotated or scaled. `motion_target` reports what was found: the slot-to-joint table, the missing slots, the floor, and warnings.

## Commands

| MCP tool | What it does |
| --- | --- |
| `motion_library` | Lists clips with `query`, `category`, `performer`, `root_motion`, `offset` and `limit`; says when the pack is not installed |
| `motion_library_record` | The pinned pack: version, address, SHA-256, size, licences |
| `motion_target` | How the open character is seen, and whether a clip can be retargeted |
| `motion_library_retarget` | Retargets a clip by `clip` name, with `stance`, `body_ik`, `look_at` (a point the head follows), `root_motion` and `name` |
| `motion_idle` | Procedural idle: `stance`, `seconds`, `fps`, `seed`, `amount`, `name` |
| `motion_loop` | Loops a clip of the document by index with a crossfade `window` |

All write commands are one undo step. Without the pack installed, `motion_library` returns `installed: false` and the others that need clips return `not_installed`.

## Credits and limits

Rocketbox is (c) 2020 Microsoft, MIT; the notice travels in `NOTICE`, `THIRD-PARTY-NOTICES.txt` and inside the pack. No Mixamo, AMASS, SMPL, CMU or other motion data is in this pack, and the Rocketbox child avatars are not used. The clip categories are guessed from clip names and were not reviewed by eye.

Limits: biped characters only (the pelvis and both legs are required); fingers are used only when the chain map has them; the clips are 30 fps adult motions, so a very small or very large character gets the root travel scaled by its pelvis height but its own proportions are not corrected beyond that. Body IK and the stance pass change ankles only where the source had a planted foot.
