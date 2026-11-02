# Live deform preview

The viewport can show how the mesh deforms by a different skinning method while you pose or play, so you can see a candy-wrapper elbow or a stretched hip before you bake anything. It is a preview only: exports, weights and bakes do not change.

## Where

Open the Deform section at the bottom of the Skin tab. The Preview block is at the top.

| Control | Does |
| --- | --- |
| Deform method | Linear blend (the standard skinning every game engine uses), Dual quaternion, or Delta mush |
| Smoothing passes | delta mush only, 1 to 30, default 10; a precompute setting |
| Smoothing step | delta mush only, 0.1 to 1, default 0.5; a precompute setting |
| Stretch map | tints the mesh by how much its edges stretch or squash |

Switching method or turning the map on and off never rebuilds the model or flashes the view. The preview gets everything ready before it first shows, so a short Preparing the preview line can appear on the first use.

## Methods

- **Linear blend** is exactly what the viewport showed before. The picture is identical to the plain mesh.
- **Dual quaternion** keeps volume at twists, so a forearm turned 180 degrees does not collapse.
- **Delta mush** rounds off creases and loses some volume while keeping the rest-pose detail. It is evaluated by Direct Delta Mush: from the rest mesh alone, FormRig precomputes per vertex and per bone a small smoothing matrix, and each frame blends those with the joints' current matrices and finds the best-fitting rotation for the stored detail. The posed mesh is never smoothed itself. The passes and step are the same ones used when a corrective is baked (see [Deform](Deform)), so the preview matches the bake. Direct Delta Mush approximates classic delta mush rather than equalling it: against the old result the mean difference is a few millionths to 7 hundred-thousandths of the model's size, and the worst single vertex up to about 2 percent in extreme limb turns. Why it is built this way is on [Patents and deformers](Patents-and-Deformers).

## Stretch map

Each edge is compared with its rest length. Blue and cool colours are squashed, neutral is unchanged, warm colours are stretched. The scale is fixed: the ends are a ratio of about 1.5 either way. Use it with the quality report in [Skin and weights](Skin-and-Weights) to find where weights need paint.

## Patents

The delta mush evaluation and the rules for dual quaternion skinning follow a patent check, described in plain words on [Patents and deformers](Patents-and-Deformers).

## Notes

- **Scaled bones.** Dual quaternion cannot show scale. A bone that is scaled or sheared blends linearly instead (dual quaternion falls back to linear blend on scaled joints), and the pane says so: Scaled bones blend linearly, because dual quaternion cannot show scale. A skeleton with only moves and rotations is unaffected.
- **Changing the smoothing.** Smoothing passes and Smoothing step are computed ahead of time from the rest mesh, so moving either slider re-reads the preview data (a short Preparing the preview) instead of changing one number live. The cost per frame does not grow with the passes. The data is large: about 8 to 11 MB per mesh of a 12,000 to 16,000 vertex character, and a 60,000 vertex mesh is around 40 MB.
- **Float render target.** Delta mush and the stretch map need a graphics card feature (float render targets). Without it the pane shows No float render targets here, so delta mush and the stretch map are off, and Linear blend and Dual quaternion still work.
- **Morph shapes.** The preview shows skinning only; blend shapes are not part of it, delta mush included.
- **Speed.** Speed has been measured only on software graphics, where every mode is slow, Linear blend included. How it runs on a real graphics card is not yet measured.
- If the mesh changed after the preview data was built, the pane says the data does not match the mesh; pick the method again.

## For agents

`deform.preview_pack` {`mesh`, `iterations`, `step`} returns the welded vertices, the rest-smoothed positions, the detail (rest minus smoothed, in rest space), the rest normals and the per vertex bone smoothing matrices (`omega`, 12 bones kept per vertex) as base64 arrays. The triangle arrays are empty. `deform.evaluate` {`mesh`, `method` (`lbs`, `dqs`, `delta_mush`), `iterations`, `step`, optional `clip`, `time`, `joints`, `compare`} poses the model as `pose.solve` does and returns positions and normals, to check the window against the engine. Both only read.
