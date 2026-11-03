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

## Paint layers

The Layers panel in paint mode stacks edits on top of the base weights the way an image editor stacks layers. The base is the bind; every layer above it holds a sparse set of weight rows, an opacity and an optional mask. A layer is switched off with its eye, and the stack can be reordered, renamed, duplicated and deleted.

- **Channel** chooses what the brush paints: Weights (the active layer, or the base when it is active), Layer mask (how much of the layer shows, 1 where unmasked) or Blend mask (see below).
- **Opacity** and **Blend mode** per layer. **Over** covers the rows below by opacity times mask, and a vertex the layer never touched keeps the base row bit for bit. **Add** is a correction layer: its values are signed (-1 to 1, set with Set on selection or Add to selection), they are added to the row below by opacity times mask, negatives are clipped at 0 and the unlocked joints are scaled back to a sum of 1. **Replace influences** owns a set of joints: where the layer is opaque those joints take exactly the layer's values and the other joints share what is left; if nothing is left to share it behaves as Over. Over is the only mode the production tools document; Add and Replace influences are FormRig's own design.
- Every weights tool in [Weight tools](Weight-Tools) edits the active layer, so a smooth or a gradient can be thrown away by deleting the layer. Locked joints stay locked across layers.
- Mask tools: Invert mask, Clear mask, Apply mask (turn a binary mask into the layer's coverage) and Mask from selection.
- **Merge down** folds a layer into the one below, exactly for two Over layers (the first layer merges into the base in any mode); any other pair is refused with a note to flatten, because an Add or Replace influences result depends on the rows beneath it. **Flatten** writes the composite into the base and removes the layers; the composite is what export, pose, deform and every other command already read, so export always writes flattened weights.
- Layers are stored losslessly in the `.frig` (reopening gives the same stack, composite difference 5.96e-8) and are left out of GLB and glTF files. A project with a very large stack on a 60,000 vertex mesh can reach the 16 MiB manifest limit.

Measured on Xbot (12,473 and 15,901 vertices) and Michelle: an empty layer changes the composite by 0.0; a random five layer stack against an independent computation differs by 5.9e-8 with rows summing to 1 within 3e-8; merge down at most 5.96e-8; flatten leaves the composite unchanged; undo of a layer delete is exact. With the v0.13.0 modes, 72 random stacks of 2 to 5 mixed layers sum to 1 within 1.28e-7 with no negative or empty row, agree with an independent computation within 1.57e-7, and an Add of 0 or a Replace influences layer at opacity 0 leaves the composite exactly as it was. Maya JSON export sits beside Maya XML: XML to JSON to XML differs by 0.0 over 25,350 (Xbot) and 39,987 (Michelle) weights.

## Blend mask

The Blend mask channel paints, per vertex, how much dual quaternion skinning is mixed into linear blend: red is dual quaternion (1), blue is linear blend (0), and the brush value sets the mix. The panel has Smooth mask and Clear blend mask; agents can also flood and paint a gradient. There is no tool that derives the mask from the weights. Preview with the blend mask shows it live as the Blend mask mix method of the Deform section; see [Live deform preview](Live-Deform-Preview). The mask is used by the bake and corrective generation too. GLB and glTF carry it in the file's extras; FBX and VRM have no place for it, so those export the plain weights and a pose bake uses the mix. Why this is the safe form of dual quaternion is on [Patents and deformers](Patents-and-Deformers).

## Weight files

Weights can be written to a file and read back from the Weight files block. Details and every option are on [Weight tools](Weight-Tools).

## Candidates

An AI model or a previous bind can be kept as a candidate and blended into the live weights region by region. See [AI models](AI-Models).

## Limits

- Interactive normalise cannot lower the only influence of a vertex.
- Hammer, move, copy and paste, transfer onto a re-meshed model, gradient, invert, levels and quantize are on [Weight tools](Weight-Tools).
- Dual quaternion and delta mush can be previewed live and used for correctives. See [Live deform preview](Live-Deform-Preview) and [Deform](Deform).
