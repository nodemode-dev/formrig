# Face

The Face tab prepares a head for expressions: it finds the face parts, places 41 landmarks, builds the face joints, and gives you a look-at target. [Shapes](Shapes) then makes the ARKit blendshapes, and [Lip sync](Lip-Sync) animates them.

## Parts

The head is split into connected pieces and each gets a role: face skin, left or right eyeball, upper or lower teeth, tongue, lashes, brows, hair. Roles come from names and materials first, then from a sphere fit for eyeballs. You can change any role; a role you set is kept when the detection runs again. A model with no eyeball parts is refused if its nose relief is not between 10 and 60 percent of the eye distance (a full-body mannequin is refused).

## Landmarks

41 landmarks (eye centres, lids, brows, nose, lips, chin, jaw corners and pivots, ears, cheeks, nostrils, forehead, head top). Two sources:

| Source | How |
| --- | --- |
| Geometric (default) | eye centres from the eyeballs or head proportions, the nose, lips, seam and chin from the silhouette of a midline slab, other points from fractions of the eye radius or the eye distance |
| MediaPipe add-on | five renders of the head (front, left and right three-quarter, up, down) go through MediaPipe Face Landmarker, and the 2D points are cast back onto the mesh and fused with a median |

The MediaPipe add-on is optional: about 400 MB, Apache-2.0, installed into `<data>/addons/mediapipe` after you accept its licence, with Local only off. It needs a face with enough detail to detect.

Drag a landmark in the viewport; with Mirror on, its counterpart follows. Landmarks you move are never overwritten by a later automatic run. Eye centres and jaw pivots are interior points and move on a camera-facing plane. Stylised heads with a small mouth often need the lip landmarks nudged.

## Face rig

Build face adds joints under the head in three tiers:

| Tier | Joints |
| --- | --- |
| Core | jaw and both eyes |
| Standard (default) | plus eyelids, a four-joint tongue and teeth |
| Rich | plus lip, mouth corner, brow, cheek and nostril joints |

Eyeballs and teeth bind rigidly; the tongue binds along four joints; lids take a smooth falloff; the lips split between head and jaw at the mouth seam. Lid joints follow the eyes through drivers (half of the eye pitch for the upper lid, 0.15 for the lower). An existing `jaw` joint is reused and is not removed by Remove face. The remove command returns the weights to the nearest surviving ancestor.

Face joints are built with an identity world orientation, so a local X rotation is pitch and Y is yaw.

## Look-at

A ring and cross target floats in front of the eyes (default 1.5 head heights away). Drag it and both eyes aim at it within limits (35 degrees yaw, 25 up, 30 down).

## Limits

- The hybrid profile (joints plus shapes) writes the shapes with a warning.
- Landmarks on very stylised mouths need manual correction.
- The MediaPipe install downloads about 400 MB and was not run on every platform.
