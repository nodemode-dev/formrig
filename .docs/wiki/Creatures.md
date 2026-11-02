# Creatures

Templates other than Humanoid guess their markers and build skeletons the same way: choose the template, Guess markers, adjust, Build skeleton. Any marker can be skipped to leave its limb out, and Snap to centre puts a marker on the centre line.

| Template | Fields | Guess is based on | Joint names |
| --- | --- | --- | --- |
| Quadruped | digitigrade or plantigrade, ears, jaw, spine, neck, tail | foot clusters (lowest 6 percent of the mesh split at the largest gap), belly and back from the slab between the leg pairs | `pelvis`, `spine_01`.., `neck_01`.., `head`, `snout`, `tail_01`.., `front_upperleg_l`, `front_lowerleg_l`, `front_foot_l`, `front_toes_l`, `hind_*` and `_r` |
| Bird | spine, neck, tail | body axis and head end from the mesh; wing joints from lateral bands of the wing span; legs hang or trail behind by proportion | `pelvis`, `spine_01`.., `neck_01`.., `head`, `beak`, `tail_01`.., `wing_01_l` to `wing_04_l`, `upperleg_l`, `lowerleg_l`, `foot_l`, `toes_l` |
| Multi-leg | leg pairs (up to 8), segments per leg, spine | root and tip, body | `leg_PP_seg_SS_l` and `_r` |
| Tentacle | segments | slab centroids along the longest axis; the thick end is the root. `mid_NN` markers are interpolated if not placed | chain from root to tip |
| Mechanical | parts, pistons (`legs`), wheels (`tail`) | welded components: discs are wheels, long thin pieces are pistons, the rest are parts | one joint per part |
| Prop | sockets (`segments`) | root and sockets | root and socket joints |

The guesses are first passes. The Quadruped fractions were fitted on one model, so expect to move markers. The Mechanical template shows a read-only component count from the last mesh check.

Changing the template kind writes that kind's defaults and keeps the spine count.

## After the skeleton

Everything else works the same. [Skin and weights](Skin-and-Weights) binds part by part. [Controls](Controls) recognises arms, legs, front and hind legs, tails and necks on skeletons it did not build, from names and topology. A body is treated as horizontal (front legs, hind legs) when the hips to last spine vector is flat and there is no wing. Three-joint digitigrade legs get an IK solved as one rigid lower unit. Skeletons with no recognised limbs get forward kinematics controls on every joint.

## Limits

- Quadruped and bird guesses are placeholders compared with the humanoid guess.
- Spline IK for tails and tentacles, eye aim and piston aim are not built.
