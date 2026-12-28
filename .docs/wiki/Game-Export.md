# Game export

The Game export section at the end of the Export tab writes one GLB for game engines: a reduced humanoid skeleton under the names Unity and Unreal map by themselves, at most 4 joints on every vertex, morph targets stored sparsely, and the clips you choose as animations. It is a different job from an [Export profile](Export-Profiles), which keeps the character's own skeleton and renames it for a target. The open document is never changed.

## What is written

| Part | What the file holds |
| --- | --- |
| Skeleton | Up to 55 joints in the anatomical humanoid naming (Hips, Spine, Chest, UpperChest, Neck, Head, Jaw, LeftEye, RightEye, shoulders, arms, hands, three joints per finger, legs, feet, toes). A character joint that has no place in it is merged into the nearest joint above it that has |
| Skin | Weights of merged joints are added to the joint they merge into, then every vertex is reduced to 4 joints whose weights sum to 1. The report shows the largest influence count before and after, read back from the written file |
| Morphs | Every morph target, with deltas shorter than a micrometre dropped, so a face with 72 control shapes keeps about a tenth of the dense data |
| Pose | The bind pose, or with Keep pose the pose the document holds |
| Clips | None, or every clip of the document, sampled at the frame rate you set (30 by default) and written as animations of the game joints. Motion of a joint that was merged, such as a root above the hips, lands on the hips |
| Materials | Colour, emissive colour, transparency (cut-out too), two-sided faces, metallic and roughness of each material, and its PNG and JPEG images (base colour, normal, emissive, occlusion, metallic-roughness) unchanged |

Units are written in metres, whatever the document uses.

## Using it

1. Import or build a rigged character. The joints are found with the same chain map the [Motion library](Motion-Library) and [Retarget](Retarget) use; where the map leaves a part empty and the character's joints carry the names of the Momentum Human Rig or MPFB2 skeletons, those names are used.
2. In the Export tab, scroll to Game export. Choose Clips (none or all), Frame rate, and whether to write Morph targets, Keep pose and Textures.
3. Check builds the file in memory and fills the readout: joints written of the character's joints, influences per vertex before and after, morph targets with the share of data stored, and the size. Warnings appear under it.
4. Export asks for a file name and writes it. The command Export for Games... in the command palette does the same with the saved options.

The humanoid avatars of Unity and Unreal need 15 joints: Hips, Spine, Head, and for each side the upper leg, lower leg, foot, upper arm, lower arm and hand. When the character has no joint for one of them, the warning lists it; map the chains in the Retarget tab first (`anim_retarget_chain_set` for an agent) and check again.

## Commands

| MCP tool | What it does |
| --- | --- |
| `export_game_plan` | Builds the file in memory and returns the report: joints kept and what each came from, merged joints, missing humanoid joints, influences per mesh before and after, morph targets and how sparse they are, clips, materials, images, bytes and warnings. Writes nothing |
| `export_game_run` | The same build, written to `path` (absolute, ends in `.glb`; an existing file is refused unless `overwrite` is true) |

Both take `clips` (names or indices, or `"all"`), `fps`, `morphs`, `morph_epsilon` (metres), `keep_pose` and `textures`.

## Limits

- Meshes with no skin are left out and named in the warnings; props that hang on a joint need a skin to that joint first.
- Textures are carried only as PNG and JPEG; other image types are left out with a warning. One set of texture coordinates is used.
- The file has one skeleton and no corrective or twist joints of its own: joints the game names do not have are merged, so a twist joint's weights go to its parent.
- The result was read back and checked for joint counts, weights summing to 1, at most 4 influences, sparse morph counts and joint positions of a retargeted clip against the document (0.0003 mm worst), and re-imported by FormRig. It was not opened in Unity, Unreal or Godot, and not in the window.

The export is form3d's `form3d-export` (Apache-2.0, the Form family's engine pack from 0.14.0); FormRig converts the document for it and carries the images.
