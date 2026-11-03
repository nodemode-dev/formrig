# Check

The Check tab is the first step. It reads the mesh and lists what is wrong with it before you rig anything. It never changes the mesh by itself.

## Import

Open a character with Import Character, by dropping the file on the window, or from an agent. Formats: GLB, glTF, FBX, OBJ, STL, PLY and VRM. FBX is converted to Y up and metres on the way in, and a skinned FBX keeps its skeleton. Only the first glTF skin is kept, and primitives that are not triangles are skipped; both add a warning. An animation-only FBX is not a character: import it as a clip (see [Retarget](Retarget)).

## What the check reports

| Item | What it means |
| --- | --- |
| Scale and units | the height, with a hint for metres, centimetres, millimetres or inches |
| Facing | which way the character looks. A good rig faces +Z |
| Up axis | Y up is expected. A Z up model is reported until fixed |
| Origin | the feet centre should sit at the world origin |
| Seams | vertices at the same place that are not joined (UV and normal splits) |
| Edges | open edges and non-manifold edges |
| Degenerate | triangles with no area |
| Pose | T, A or other, from the angle of the arms |
| Parts | the separate pieces of the mesh and a guess at each: body, eyes, teeth, hair, prop or unknown |

Part kinds come from mesh and node names first, then from size and position. They feed [Skin and weights](Skin-and-Weights) and the [Face](Face) tab.

## Document units

The Document units card (Check tab) says what one model unit is: Metres, Centimetres, Millimetres, Inches or Feet, or a custom number of metres (above 0, up to 1000). It also shows the Source and the Model size. The unit is stored in the project and every report that gives a length reads it: retarget slide and drop, export shifts, the face millimetre figures.

How it is set on import: an FBX from the unit the file declares (FormRig converts FBX to metres on load), a VRM or a glTF written by FormRig as metres, anything else from the largest extent of the skeleton's joints in world space, or the mesh bounds when there is no skeleton: 12 or more units and under 400 is centimetres, 400 or more is millimetres, otherwise metres. Inches are never detected. A new document is metres, and the Scale fix sets the unit to the new scale. The Source reads Default, Declared, Detected or User. Find from the model size sets it again from the extent; changing it by hand is one undo step. An older project without the key is detected when it opens.

Detected on the test models: Xbot, Michelle, Soldier, CesiumMan, RobotExpressive, RiggedFigure and BrainStem metres; Fox, Horse, Flamingo and Parrot centimetres. Soldier is the reason the skeleton is read first: its mesh is in centimetres but its joints are in metres through a parent scale, and the mesh bounds alone gave centimetres and retarget figures 100 times too small. Limits: face millimetre figures on Soldier use the document unit although its mesh space is centimetres, and a few reports (control snap joint delta, spring grid and face shape millimetres) still assume metres.

## Fixes

Each problem has a one-click fix: Facing, Origin, Scale (a factor or a unit such as cm, mm or in), Up axis, Merge (weld vertices equal in position, UV, skin and morph deltas, averaging normals) and Degenerate (remove empty triangles). A fix is one similarity transform applied to the root nodes, the skinned meshes and the inverse bind matrices together, so existing skin stays valid. A fix with nothing to do answers no change and adds no undo step.

## Rig found

If the file already has a skeleton from another tool, a Rig found card appears at the top of the tab. See [Convert](Convert).

## Limits

- An upside-down model is not detected.
- Facing is unknown for a Z up model until the up fix has been applied.
- The pose test needs at least 40 points on each arm.
