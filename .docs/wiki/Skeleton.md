# Skeleton

Build skeleton turns the markers into joints. The Skeleton tab then lets you edit them joint by joint.

## Build

For a humanoid the joints take VRM humanoid names: `hips`, `spine`, `chest`, `upperChest`, `neck`, `head`, `leftShoulder`, `leftUpperArm`, finger joints, `leftToes`, and with the face option `leftEye`, `rightEye` and `jaw`. A root joint sits on the floor under the pelvis. Longer spines and necks add `spine_04` and up between `chest` and `upperChest`, and `neck_02` and up. Tails add `tail_01` and so on. Creature names are in [Creatures](Creatures).

Joint orientation: the local Y axis points at the first child. For arms and legs, X is the limb plane normal. Elsewhere X is the horizontal perpendicular.

The new skeleton is bound rigidly: each vertex follows its nearest bone with weight 1. It exports as a working rig at once. Real weights come from [Skin and weights](Skin-and-Weights). If the mesh already has a skin, Build asks before replacing it.

## Edit joints

| Action | Effect |
| --- | --- |
| Move | the gizmo moves the joint; its parent bone is re-aimed at it and the children stay in place |
| Add | a new joint under a parent at a world position |
| Remove | the children move to the parent and the joint's weights go to the parent, in paint layers too |
| Rename | any name no other joint has; clips, controls, drivers, springs and retarget chains follow. See [Convert](Convert) for renaming a whole convention |
| Reparent | drag a row onto another in the joint tree; the joint keeps its world position |
| Mirror | copy the joints of one side onto their counterparts (matched by `left` and `right`, `_l` and `_r`, `.L` and `.R`) |
| Roll | recompute orientation: `auto` (limb plane for limbs, world up elsewhere), `world_up` or `plane` |

Clips keep up with these edits: their keys are rewritten so that each joint moves as before, measured from the new rest pose. Building a skeleton again does the same for joints that keep their name, and it removes paint layers and joint locks.

While the rig is still on its first rigid bind, joint edits redo that bind. After a real bind or any weight edit, they do not.

Mirroring assumes the lateral axis is X, with the character's left on +X.

## Joint map and AI rigging

At the end of the Skeleton tab are the joint map (see [Convert](Convert)) and the AI rigging section (see [AI models](AI-Models)).

## Next

Bind the skin. If the model came with a rig, use Rig found in the Check tab instead of building a new one.
