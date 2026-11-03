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

The MediaPipe add-on is optional: about 372 MB (371.5 MB measured), installed into `<data>/addons/mediapipe` after you accept its licences, with Local only off. MediaPipe itself is Apache-2.0; its environment also holds LGPL and GCC-runtime libraries inside the OpenCV and numpy packages, and the dialog lists every part. It installs in two steps with exact package versions and the headless OpenCV build (no Qt), and gave the same landmarks as the full build on the same renders. An install made by an earlier version keeps working and says so; remove it and install again for the smaller one. It needs a face with enough detail to detect.

### Automatic mouth from the lip slit

Some heads, Michelle for one, model a real mouth slit: pairs of skin vertices at one position with opposing normals under the nose. When the skin has one (at least 6 pairs near the same height, spanning about 0.3 of the eye distance), the geometric run takes the mouth from it and the Mouth line reads From the mesh. The seam height and depth are the mean of the pairs; the lips sit 0.15 eye distances either side; the corner half width is the larger of 0.40 eye distances and 1.4 times the slit reach, because the slit ends before the visible corner; the nose base is searched above the slit, so it no longer lands in the philtrum groove; and the chin is the lowest profile point whose depth stays near the slit's. On Michelle the automatic landmarks land within 1.5 mm of a hand reference (corner 0.9 mm, lower lip 1.5 mm), where the profile search had put the mouth 31.7 mm low. A head with no slit takes the older path unchanged, and one whose closed mouth has no split vertex pair still needs hand placement.

The chin search now also stops at the neck. On a head with a short chin over a thin neck the chin used to sit on the chest (Michelle 1.2886 m, now 1.3447 m).

### Manual mouth placement

When the mouth is not found, the pane shows The mouth was not found and three buttons: Mouth left, Mouth right and Lower lip. Press one and click the model to place it, or click the model with a button pending; each placement is stored as a landmark you set (Mirror is not applied) and the landmarks run again keeping your points, with the confidence limit at zero. Placed points show Placed and the Mouth line reads Set by hand. A hand placement gave a stylized Soldier mouth 2.0 cm higher than the automatic one (0.40 eye distances) and 33 percent narrower, so check Soldier's mouth by hand; CesiumMan has no face in its geometry or texture, and the automatic mouth is 2.6 cm (12 percent of the head height) from a hand placed one, usable as a start.

Drag a landmark in the viewport; with Mirror on, its counterpart follows. Landmarks you move are never overwritten by a later automatic run. Eye centres and jaw pivots are interior points and move on a camera-facing plane. Stylised heads with a small mouth often need the lip landmarks nudged.

### Mouth line and Stylized

For a cartoon, robot or flat face the Stylized choice (Auto, Off, On) decides how the mouth is placed. Auto switches to it when the nose relief is under 10 percent of the eye distance or no nose is found; On always uses it; Off is the older behaviour, which refuses a head with no face. The stylized mouth places three points (both corners and the middle of the lower lip) from a mouth part or material when the mesh has one, otherwise from head proportions. The Mouth line shows where the mouth came from (From the mesh, From materials, From proportions, From the profile or Set by hand) and its confidence. Below a confidence of 0.3 the mouth is not placed on its own: the pane asks you to turn on Edit points and place both corners and the lower lip by hand. When there are no lips, the lip and mouth roll shapes are skipped. With On and no nose, the eye line falls back to 55 percent of the skin height.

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

Look type chooses what the target drives: Eye joints (default when both eye joints exist) turn the eyes, Look shapes returns the four weights `lookUp`, `lookDown`, `lookLeft` and `lookRight` for a head whose eyes are shapes (see Eye look in [Shapes](Shapes)). The type is stored and written as the VRM look-at type.

## Limits

- The hybrid profile (jaw bone plus a residual shape) is built, see [Shapes](Shapes); the lower face shapes turn with the jaw there.
- A stylized mouth whose midline crosses a void (a hood opening) takes its depth from the mouth corners, or the head front when there are none; Soldier's mouth depth went from -17.82 to 0.98.
- A stylised mouth below the confidence limit needs placing by hand.
- The MediaPipe install downloads about 400 MB and was not run on every platform.
