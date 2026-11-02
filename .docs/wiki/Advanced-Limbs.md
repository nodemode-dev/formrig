# Advanced limbs

Build controls (see [Controls](Controls)) picks a solver for each limb. Two bone arms and legs are unchanged. Animals with a hock, tails, tentacles, necks, eyes and mechanical pistons get the solvers on this page. They are virtual like the rest of the control rig: the skeleton is not touched, and a clip plays unchanged while every control is at zero.

## Three bone legs

Horses, birds, dogs and cats stand on their toes, with a hip, a stifle (knee), a hock and a foot. The three bone leg solver reaches the foot to its target and bends the hock with the stifle, the way a real leg does, instead of keeping the lower leg rigid.

| Setting | Meaning |
| --- | --- |
| Coupling | how much the hock bends for each degree the stifle bends. 1.0 for horse and bird legs, about 0.75 for dog and cat legs. Both are starting values |
| Bias upper, Bias lower | how the bend is shared between the stifle and the hock. 1 and 0 gives the same result as a two bone leg |
| Hock min, Hock max (deg) | the range the hock may bend through |
| Soft reach | the share of full reach where easing starts, so a straight leg does not snap |
| Stretch | lets the leg grow up to 1.5 times to reach a far target |

Fit coupling from clip reads the active clip and sets the coupling from how the hock follows the stifle in it (clamped to 0.25 to 1.5). The result line shows the value and the average hock error in degrees. The leg always chooses the same bend for the same goal, so the knee does not flip when you drag the foot or sweep the pole control.

## Spline chains

Tails, tentacles and necks with four or more joints follow a curve. Build controls adds curve points (4 for short chains, 5 or 6 for long ones) that you move like any other control. Moving the first point changes the start direction only; the chain stays attached to its parent.

| Setting | Meaning |
| --- | --- |
| Length: Fixed length | every joint stays on the curve and the bone lengths do not change |
| Length: Stretch | the chain stretches or shortens along the curve |
| Length: Blend | between the two, set by Stretch amount |
| Curve | Bezier, Catmull-Rom (passes through its points) or B-spline (smoother, stays near them) |
| Even spacing | spreads the joints evenly instead of keeping the rest proportions |
| Twist start, Twist end, Twist easing | roll along the chain from the first to the last joint, with Linear, Ease in, Ease out or Ease in and out |

Beyond the end of the curve the chain continues straight. Switching a tail, tentacle or neck between Spline and FK only swaps its controls.

## Eyes

If the character has eye joints, Build controls adds an eye target. Move it and both eyes look at it, each inside its limits. Eye aim is on by default.

| Setting | Meaning |
| --- | --- |
| Eye aim | on or off |
| Convergence | 0 looks in parallel, 1 aims each eye at the target from its own position |
| Head follow | how far the head turns toward the target before the eyes do |
| Target distance (m) | where the target rests in front of the face |
| Inner, Outer, Up, Down limit (deg) | defaults 20, 30, 20 and 25, the VRM ranges |

An eye reaching its limit slows smoothly instead of stopping dead.

## Pistons

A piston is two parts, a cylinder and a rod, that turn toward each other's pivot without twisting. In the Pistons section pick a Body joint and a Rod joint, choose a mode and press Add (the button reads Update when that pair exists). Remove deletes the piston and its control, not the joints.

| Setting | Meaning |
| --- | --- |
| Mode: Sliding rod | both parts keep their size and only turn |
| Mode: Stretch | the cylinder also scales along its axis within the stroke range |
| Stroke min, Stroke max (m) | the shortest and longest distance between the two pivots |
| Max aim (deg) | the most a part may swing from its mounted pose |

## Where the settings live

The Controls tab has a Limb solver section (pick the limb and its solver; sections that do not apply to that solver are dimmed, never hidden), an Eyes section and a Pistons section. Settings apply when you leave a field or release a slider, and each is one undo step.

## Exports

- Every limb control bakes to ordinary joint rotations and translations when you key a pose, so GLB, glTF, FBX, VRM, BVH and USD files carry no solver. Game engines see plain bones.
- The eye limits are written to the VRM look at ranges (inner, outer, up and down) when the file has none stored. Ranges you stored on the look at yourself win.
- A Stretch piston scales its cylinder live, but the scale cannot be keyed into a clip yet, so a baked clip keeps the turning and not the stretch.

## Limits

- Snap IK on a three bone leg matches the FK pose only when the hock already follows the coupling. Spline limbs have no FK to spline snap.
- Dragging a spline chain end with cone limits (FABRIK) is not built.
- Eyes made of morph shapes instead of joints are not driven.
- The switches for eyes, spline chains and three bone legs in Build controls are not in the window; use the defaults, or set the limb solver afterward.

## For agents

| Command | Does |
| --- | --- |
| `control.build` | options `eyes`, `spline_chains`, `digitigrade` (`auto`, `on`, `off`) |
| `control.limb` | `limb` and `settings`: `solver` (`two_bone`, `leg3`, `spline`, `fk`), `coupling_k`, `bias`, `hock_min`, `hock_max`, `soft_reach`, `stretch`, `fit`, `stretch_amount`, `curve`, `even_divisions`, `twist_start`, `twist_end`, `twist_ease` |
| `control.eyes` | `convergence`, `ranges` (`inner`, `outer`, `up`, `down`), `head_follow`, `distance`, `enabled` |
| `control.piston`, `control.piston_remove` | `body`, `rod`, `mode`, `stroke_min`, `stroke_max`, `max_aim`; remove by `name` |
| `control.fit_coupling` | `limb`, `clip`; returns the value and the RMS hock error |
| `control.state` | lists limbs with `solver` and `settings`, the eye record, pistons, and control kinds `eye_target`, `spline_ctl` and `piston` |

`pose.solve` solves all of them and `control.key` bakes the pose into a clip.
