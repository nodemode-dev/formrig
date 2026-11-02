# Retarget

Retargeting moves an animation made for one skeleton onto yours. FormRig matches body chains, scales the hips to your leg length, and keeps planted feet planted with leg IK. It works from the published ideas of chain-based retargeters; the code is FormRig's own.

## Sources

| Source | Notes |
| --- | --- |
| Library | six trimmed 100STYLE clips (CC BY 4.0, Ian Mason) and five CMU motion capture trials (walk, run, jump, chicken dance, wave) |
| A clip already in the document | for example one you imported before |
| A file | FBX (animation-only files are accepted), BVH, or an ASF with its AMC. In the browser the chosen file is uploaded to `<data>/imports/` through `POST /api/files/store?kind=motion` (2 GB cap); the desktop app reads it in place |

CMU data is read at 120 fps and resampled to 30. Lengths are converted to metres, the clip starts at the origin, and its lowest foot is put on the floor.

## Run it

Open Retarget in the clip strip. Choose a source (or several files for a batch, which is one undo step), set the options and press Retarget. The new clip is selected and plays. Options are remembered.

| Option | Choices |
| --- | --- |
| Root motion | keep, remove (in place) or extract (the travel moves to a root joint above the hips when there is one, otherwise it is stored beside the clip) |
| Feet | plant (default) or free |
| Pose | the reference pose of both rigs for the arc between rest directions: as is, T, or 45 degree A |
| Scale | automatic (target over source thigh plus shin length), or a number |

Plain clip import (Import clip in the strip, `anim.import`) uses the same retargeter with foot planting; its `plant` argument is on by default, and `plant: false` keeps the plain joint transfer. It also falls back to the joint transfer when the skeleton cannot be chained (a fox, say). The reply names the `method` used and carries the foot slide `stats`. On the library walk onto Lola the worst stance slide went from 42.6 mm to 0.0 mm.

## How it works

1. Chains (spine, neck, head, jaw, arms with shoulder, legs with toes, eyes, five fingers per hand, tail) are derived from the joint map of [Convert](Convert) on your rig and from the source's canonical names.
2. Each mapped joint takes the source's world rotation change, adjusted for the difference between the two rest poses (the retarget pose arc) and for facing. Unmapped joints between anchors share the neighbours' rotation by rest length.
3. Hips: horizontal travel is scaled by the leg length ratio; hips height is your rest ankle height plus the scaled source height above the clip's 2nd percentile ankle height. There is no unit assumption (BVH in centimetres works).
4. Feet: for each leg, stance phases are found (low ankle, slow horizontal speed), the foot is locked at the mean horizontal position of the stance, and a two-bone IK solves the leg with the pole taken from the FK knee. If the leg cannot reach, the pelvis drops. Toe phases lock the toe for heel-off.

The status line after a run shows the mean foot slide in millimetres for the source, before planting and after. After is zero on detected stances by construction; it proves the lock, while the visible gain is in floor contact.

## Chain map

The panel lists each chain with an enable toggle, start and end joint selects and a reset. Edit a chain when the automatic one is wrong (a skirt joint in a leg chain, say). Changes are stored in the document.

## Source ghost

A line drawing of the source skeleton can be drawn over the character for comparison, at the playhead fraction of the source clip, in the source's units multiplied by the scale the run used. It is shifted so its hips sit on the retargeted hips, so only the pose differs. It follows whichever clip is playing.

## Limits

- Hand IK goals and stride warping are not built.
- Facing correction is by yaw only; Z up sources are not supported.
- CMU upper neck has no counterpart, and the CMU toe joint can sit 5 to 8 cm above the floor.
- Source and target must both be Y up.
- The retarget panel's chain select labels truncate in narrow rows.
