# Face controls and eye motion

Two parts of the Face tab work on a finished face. Face controls set the 72 named controls of the face rig (brows, lids, cheeks, nose, lips, mouth, chin, jaw) to an expression. Eye motion makes a clip of living eyes: where they look, when they blink, how the lids follow.

## Face controls

The controls are morph targets on the character's face mesh, named by control id (`brow_inner_up_l`, `lid_close_r`, `mouth_corner_up_l`, `jaw_open`). Characters made in FormFabric or FormCharacter from form3d's body models carry all 72 and arrive in FormRig with them. A character without them shows "No face controls on this character"; its own ARKit shapes (see [Shapes](Shapes)) are used instead.

In the Face tab, Face controls:

| Setting | Meaning |
| --- | --- |
| Pose | One of 18 built-in expressions: smile, grin, frown, surprise, fear, anger, disgust, sadness, contempt, kiss, blow, wide open, squint, blink, wink left, wink right, pout, sneer left |
| Amount | Scales the pose, 0 to 4; each control is clamped to 0..1 afterwards |
| Mirror | Swaps the character's left and right in the pose |
| Replace | On: controls the pose does not use go to 0. Off: the pose is added to what is set |

Apply sets the weights (one undo step) and Reset sets every control to 0. Opposed pairs net out before the clamp: mouth corner up and down, look left and right, look up and down, nostril flare and narrow, cheek puff and hollow, and the mouth and jaw sideways pairs.

Values from a face tracker go through the `face_rig_set` tool with `capture`: the 52 ARKit names (`jawOpen`, `eyeBlinkLeft`) or FACS action units (`AU12`, `AU12L` for one side). Names the rig has no control for (the tongue) come back as `unmapped`. `mirror` swaps sides for a capture whose left and right are the image's.

## Eye motion

Eye motion adds a new clip. A seeded generator with no clock gives the same clip for the same seed and settings. It makes fixations and look-aways joined by saccades whose length follows their size, micro-saccades and drift, blinks apart from the gaze (some double, some partial, a quick closing and a slower opening, more often after a large gaze shift), lids that follow vertical gaze, a lower-lid squeeze that lags the blink, and a slow pupil oscillation.

| Setting | Meaning |
| --- | --- |
| Seed | Same seed, same clip |
| Length (s) | 1 to 600 seconds, 30 frames a second |
| Blink every (s) | Average time between blinks, 1 to 30 (default 4.2); it scales the generator's shortest gap, mean wait and longest wait together |
| Look away chance | Chance that the next gaze shift is a look-away from the main direction, 0 to 1 (default 0.25) |
| Name | Name of the new clip |

Each eye turns its joint (left and right eye joints are found by name: `leftEye`, `l_eye`, `eye.L` and similar) and drives twelve channels (look left, right, up, down; lid close, widen, relax; lower lid up and down; cheek lift; inner squint; upper lid up) as morph weights. Two kinds of shapes are driven, whichever the mesh has: the face rig's controls (`lid_close_l`, `eye_up_r`) or ARKit shapes (`eyeBlinkLeft`, `eyeWideRight`, `cheekSquintLeft`); with ARKit shapes the eye joints do the looking and the look shapes are left alone. The tool `face_eyes_target` says what was found and the settings it takes.

The `face_eyes_motion` tool takes more: `settings` for any of the generator's values (gaze range, fixation times, micro-saccade size, drift, double and partial blink chance, widen, squint, cheek, pupil, hippus) and `target`, a point in the document's units that the eyes follow with catch-up saccades and smooth pursuit, with the head taken as upright facing +Z.

The clip holds the eye joints' rotations and the face mesh's morph weights. A lip sync clip (see [Lip sync](Lip-Sync)) is another clip on the same mesh; the clip strip plays one at a time, so the eye clip and the lip sync clip are made separately. The pupil value is generated and reported (`pupil_range`) but not written: there is no pupil shape to drive.

## Commands

| MCP tool | What it does |
| --- | --- |
| `face_rig_state` | The controls present on the character with their weights, the poses and the capture schemes |
| `face_rig_set` | Sets controls from a `pose`, `values`, a `capture` or `reset`, with `mirror`, `amount` and `replace` |
| `face_eyes_target` | The eye joints and shapes the generator found, its twelve channels and settings with their defaults |
| `face_eyes_motion` | Makes the clip: `seconds`, `fps`, `seed`, `name`, `target`, `settings` |

Both write commands are one undo step.

## Limits

The face rig's controls are form3d's own names over the Momentum Human Rig expression shapes (Apache-2.0, Meta); FormRig carries the controls only as the morph targets a character already has and does not build them. Following a target assumes an upright head facing +Z; a clip does not follow a head that other clips turn. Eye clips were checked on an MHR character and on an MPFB2 character with generated ARKit shapes, not in the window.
