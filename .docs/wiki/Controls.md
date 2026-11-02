# Controls

Build controls adds an animator's control rig to a bound character. It is virtual: the controls are data stored in the document and the skeleton is not touched, so exports are unchanged and the rig can be removed again.

## Build

Open the Controls tab or the Controls step in the strip (available once the skin is bound). Build controls reads the limbs it recognises by name and by shape and makes:

- master and root controls, hips and a spline chest;
- IK and FK arms and legs, with a pole control for each IK limb;
- soft IK and stretch;
- foot roll, bank, heel and toe twist;
- fingers: curl, spread and fist;
- tail and tentacle controls (base, mid, tip).

A skeleton with no recognised limbs (a machine, a loose hierarchy) gets a forward kinematics control on every joint below the root, with a warning.

## Pose

Pose mode shows the control shapes in the viewport: circle, square, cube, arrow, sphere and gear. Click a shape, or a button in the body picker, to select it.

| Key | Does |
| --- | --- |
| W | move gizmo |
| E | rotate gizmo |
| R | reset the selected control |
| K | key the pose |

Attributes such as IK blend, fist, spread, foot roll and bank are sliders. Layers (body, arms, legs, fingers, face, tweaks) can be shown or hidden. A pose solves in about a millisecond, so dragging follows the pointer. If a limb is in FK and you drag its IK control, the limb is first snapped to IK.

## Snap and spaces

- Snap a limb between IK and FK without a visible change. The hand stays put to well under a millimetre.
- Spaces: an IK, pole, hips, chest or root control can follow master, root, hips, chest, head, ik, any joint, or the world. Changing the space keeps the control where it is.
- Pinning holds a control in world space.

## Key pose

Key pose writes the pose of every joint into a clip at the current time, creating a clip named `Pose n` when none is active, and resets the pose controls. A clip plays unchanged when all controls are at zero, because controls add offsets on top of the base pose (rest or a clip).

## Limits

- Eye aim and piston aim targets are not built.
- Three-segment (digitigrade) legs solve the lower unit as one rigid piece below the knee.
- Leg stretch on FK, pole twist and spline IK for tails and tentacles are not done.
- The body picker shows a silhouette before pose mode starts.
