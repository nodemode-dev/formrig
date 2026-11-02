# Deform

The Deform section sits at the bottom of the Skin tab. It holds helper joints, corrective shapes, parameters, drivers and bake. It hides itself while you paint.

## Helper joints

Add helpers inserts:

- twist joints along the upper arms, forearms, thighs and shins (default 2, 2, 2 and 1 per segment), which copy a fraction of the roll of the next joint, so a forearm twisted 180 degrees keeps its thickness;
- volume joints at the hips and knees, which restore volume when the joint bends.

Part of the skin weight moves onto the new joints. Add is idempotent (it removes earlier helpers first) and Remove puts the weights back exactly. A segment that already has joints between its ends is skipped and listed. Elbow, shoulder and wrist volume helpers exist but are off by default, because measurement showed them making those joints worse.

The pane shows a Before and After table of the quality score, range of motion and the worst value, using the engine's own report.

## Correctives

A corrective is a shape that fades in as a joint bends. Choose a joint, an axis (or swing, the bend of a hinge), an angle and a method:

| Method | Reference result |
| --- | --- |
| Dual quaternion (DQS) | skinning with dual quaternions, which keeps volume at twists |
| Delta mush | evaluated directly: smoothing matrices worked out once from the rest mesh are blended with the joints, so the posed mesh is never relaxed (see Patents and Deformers) |
| Volume | restores each vertex's distance to the bone |

FormRig poses the joint, computes the plain linear blend result and the reference result, and stores the difference as a morph target with a driver that fades it in from 0 to the angle. The preview slider changes the weight without a round trip. A shape made for 90 degrees does not cover 140; add another for larger bends. A corrective that changes nothing is refused.

## Parameters and drivers

Parameters are named sliders with a minimum, maximum and default. A driver reads one value and writes another:

| Driver kind | From | To |
| --- | --- | --- |
| `copy_rotation` | a joint's rotation channel (x, y, z, swing, twist or all), scaled by a fraction | another joint's rotation |
| `joint_to_morph` | a joint | a morph weight |
| `joint_to_parameter` | a joint | a parameter |
| `parameter_to_joint` | a parameter | a joint |
| `parameter_to_morph` | a parameter | a morph weight |

A map is linear (optionally clamped) or a piecewise-linear curve. Several drivers on one target combine by add, multiply or min.

## Bake

Bake samples a clip at its frame rate, evaluates every driver, and writes the driven joint tracks and morph weights into the clip. Corrective shapes, helpers and drivers survive saving, GLB export and re-import.

## Limits

- Delta mush is a smoothing method and loses volume; use DQS or Volume for elbows.
- Edge stretch at the hip and shoulder is usually topology, not weights.
- A live preview of dual quaternion, delta mush and a stretch map is in [Live deform preview](Live-Deform-Preview).
