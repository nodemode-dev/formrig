# Live deform preview

The viewport can show how the mesh deforms by a different skinning method while you pose or play, so you can see a candy-wrapper elbow or a stretched hip before you bake anything. It is a preview only: exports, weights and bakes do not change.

## Where

Open the Deform section at the bottom of the Skin tab. The Preview block is at the top.

| Control | Does |
| --- | --- |
| Deform method | Linear blend (the standard skinning every game engine uses), Dual quaternion, or Delta mush |
| Smoothing passes | delta mush only, 1 to 30, default 10 |
| Smoothing step | delta mush only, 0.1 to 1, default 0.5 |
| Stretch map | tints the mesh by how much its edges stretch or squash |

Switching method or turning the map on and off never rebuilds the model or flashes the view. The preview gets everything ready before it first shows, so a short Preparing the preview line can appear on the first use.

## Methods

- **Linear blend** is exactly what the viewport showed before. The picture is identical to the plain mesh.
- **Dual quaternion** keeps volume at twists, so a forearm turned 180 degrees does not collapse.
- **Delta mush** smooths the posed mesh and puts the rest-pose detail back. It rounds off creases and loses some volume. The passes and step are the same ones used when a corrective is baked (see [Deform](Deform)), so the preview matches the bake.

## Stretch map

Each edge is compared with its rest length. Blue and cool colours are squashed, neutral is unchanged, warm colours are stretched. The scale is fixed: the ends are a ratio of about 1.5 either way. Use it with the quality report in [Skin and weights](Skin-and-Weights) to find where weights need paint.

## Notes

- **Scaled bones.** Dual quaternion cannot show scale. A bone that is scaled or sheared blends linearly instead, and the pane says so: Scaled bones blend linearly, because dual quaternion cannot show scale. A skeleton with only moves and rotations is unaffected.
- **Float render target.** Delta mush and the stretch map need a graphics card feature (float render targets). Without it the pane shows No float render targets here, so delta mush and the stretch map are off, and Linear blend and Dual quaternion still work.
- **Morph shapes.** The preview shows skinning only; blend shapes are not part of it.
- **Speed.** Speed has been measured only on software graphics, where every mode is slow, Linear blend included. How it runs on a real graphics card is not yet measured.
- If the mesh changed after the preview data was built, the pane says the data does not match the mesh; pick the method again.

## For agents

`deform.preview_pack` {`mesh`, `iterations`, `step`} returns the welded vertices, neighbour lists, rest-smoothed positions and local detail as base64 arrays. `deform.evaluate` {`mesh`, `method` (`lbs`, `dqs`, `delta_mush`), `iterations`, `step`, optional `clip`, `time`, `joints`, `compare`} poses the model as `pose.solve` does and returns positions and normals, to check the window against the engine. Both only read.
