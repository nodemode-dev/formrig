# Markers

Markers are the points the skeleton is built from: hips, knees, ankles, shoulders, wrists, head top and so on. They are metres in Y up space. Every marker has a position, a side, a mirror partner, whether it is required, and a source: guessed by FormRig or placed by you.

## Choose a template

Pick a template in the workflow strip or on a Home tile: Humanoid, Quadruped, Bird, Multi-leg, Tentacle, Prop or Mechanical. The Humanoid template has fields for finger detail (5 fingers with 3 joints, 3 fingers, or one mitten joint), spine count, neck count, tail count and an optional face. Other templates have their own fields, see [Creatures](Creatures).

## Guess

Guess markers places every marker from the shape of the mesh and gives each a confidence from 0 to 1. A guess never overwrites a marker you placed. With Only missing it also keeps earlier guesses.

How it works for a humanoid: the symmetry plane and the facing come from the mesh, and the points come from published body proportions plus cross-sections of the mesh (the crotch is the first height where the section closes, the arm axis is a line fit through the arm slabs, and so on). Finger and face markers are proportional estimates with low confidence.

On a T-posed humanoid the guesses land about a centimetre from a hand-made rig (the median error on the maintainers' test character was 1.16 cm). Arms in an A pose are weaker: an elbow can be several centimetres off. Check them and drag.

## Edit

| Action | How |
| --- | --- |
| Move | drag a marker in the viewport; with Mirror on, its partner moves too |
| Place | select a marker in the list, then click the surface; the marker goes to the midpoint between where the ray enters and leaves the body |
| Next or previous | Tab, Shift+Tab |
| Mirror on or off | M |
| Symmetrize | copy one side onto the other across the symmetry plane |
| Skip | leave a marker out; the limb that needs it is not built |
| Snap to centre | move a centre marker onto the symmetry plane |
| Clear | remove all markers |

Only the active marker shows its name tag in the viewport; the list names all of them. Required markers that are missing are marked in the list.

## Next

Press Build skeleton in the strip, see [Skeleton](Skeleton).
