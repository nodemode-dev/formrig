# Skin and weights

## Bind

The Skin tab lists every separate part of the model with a suggested treatment. You can change each one:

| Treatment | For | What happens |
| --- | --- | --- |
| Body | the main mesh | weights are solved through the volume |
| Rigid | eyes, teeth, small props | the whole part follows one joint |
| Cloth | garments over the body | weights are transferred from the nearest body surface, then smoothed into places the transfer cannot reach |
| Hair | hair meshes | weights follow a chain of `hair` joints if there is one, else the whole part is rigid to the head |

Part numbers are the same in the viewport, the list and the `skin.parts` command. A model made of many closed pieces (a mannequin) has its pieces bound rigidly to the best joint.

Methods:

| Method | Idea |
| --- | --- |
| Voxel (default) | geodesic voxel binding: distance is measured through the solid, so an arm does not take the torso and a finger does not take its neighbour |
| Closest | the nearest bone segment |
| Hierarchy | closest, with a preference for the parent bone |
| Heat | bone heat diffusion on closed surfaces; falls back to voxel on open ones |

Settings: maximum influences per vertex (4, or 8 using a second skin set), voxel resolution, prune threshold and smoothing. A typical character binds in about a second. Weights are always stored normalised: each vertex sums to exactly one.

## Quality report

After a bind the tab shows a score out of 100 and six checks. Run it again at any time in Quick (16 poses) or ROM (34 poses) mode.

| Check | Looks for |
| --- | --- |
| Binding | unweighted or badly weighted vertices |
| Bleed | weight on joints that should not affect the vertex, such as a hand on the chest |
| Range of motion | volume loss and edge stretch as joints are posed, and twist collapse on forearms and upper arms |
| Symmetry | left and right weights that differ |
| Influence caps | how much weight is lost when limited to the Unity and Unreal caps |
| Parts | rigid parts that deform, cloth that sinks into the body |

The worst places are listed. The thresholds are working values, not a standard. A mannequin made of overlapping pieces fails the parts check by design, and the hip and shoulder edge-stretch checks can fail on topology that no weights can fix.

## Paint weights

Choose Paint weights in the rail. The viewport shows a heat map of one joint, or all influences at once, and the value under the cursor.

- Brush modes: replace, add, subtract, scale, smooth, sharpen. Falloff, radius and strength are set in the panel. Mirror painting paints the opposite side.
- Locks: a locked joint is never changed by any tool.
- Tools: flood, smooth, mirror, prune, limit and normalise, and reset a joint (its weight goes to the remaining influences, or to its parent).
- Normalise modes: interactive keeps your painted value and scales the others; post sets the raw value, then scales all; off puts the shortfall on the largest unlocked joint.
- Each stroke is one undo step. Brush size `[` and `]`, Shift inverts add and subtract, Ctrl or Cmd smooths. Left paints, middle or Alt+left orbits.

Seams do not tear: a stroke is applied to every vertex at the same position.

## Candidates

An AI model or a previous bind can be kept as a candidate and blended into the live weights region by region. See [AI models](AI-Models).

## Limits

- Interactive normalise cannot lower the only influence of a vertex.
- Hammer, move, copy and paste, transfer onto a re-meshed model, gradient, invert, levels and quantize are on [Weight tools](Weight-Tools).
- Dual quaternion and delta mush can be previewed live and used for correctives. See [Live deform preview](Live-Deform-Preview) and [Deform](Deform).
