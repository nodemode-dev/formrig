# Convert

Convert adopts a rig that was made elsewhere. FormRig reads the skeleton's names and shape, maps each joint to the VRM humanoid name it plays, and lets controls, retargeting, the face rig and exports work on it as it is. The skin weights are never touched.

## Rig found

When a file has a skeleton, the Check tab shows a Rig found card: the detected convention, the confidence, the number of joints mapped and unmapped.

| Convention | Matches |
| --- | --- |
| Mixamo | `mixamorig:` and `mixamorig1:` prefixes |
| Unreal Engine 5 | the mannequin names (`pelvis`, `spine_01`, ...) |
| Unity | HumanBodyBones names |
| VRM and VRoid | VRM humanoid names, VRoid `J_Bip_` names |
| HumanIK | HumanIK joint names |
| Character Creator and AccuRIG | the `CC_Base_` prefix |
| Rigify | `DEF-` names |
| Auto-Rig Pro | including `_ref` variants |
| CMU | `lfemur`, `lhumerus` |
| BVH | common BVH names |
| MPFB2 | `upperarm01` style |
| FormRig | the names Build skeleton writes |

Detection runs name tables first, then known aliases, then limb detection, and finally a name-free topology pass (used only when fewer than 10 slots are filled): the hips is the shallowest joint with two downward children and one upward, legs are the two heaviest downward chains, and so on. Joints such as twist, ik, corrective, metacarpal and `_end` are reported as known extras, not as unknown. The topology pass assumes Y up and a lateral X axis.

The tables for Mixamo, VRM, CMU, BVH and MPFB2 were checked against real files. The tables for Unreal, Unity, HumanIK, Character Creator, Rigify, Auto-Rig Pro and VRoid were written from documentation and recall; if yours is misread, fix single joints in the joint map and report the file.

## Keep names or rename

| Button | Effect |
| --- | --- |
| Keep names | stores the detected map. Nothing else changes |
| Rename to | renames every mapped joint to another convention (FormRig, Unreal, Unity, Mixamo and others), including clip tracks and the joint names inside controls, drivers and other stored data |

A rename that would collide with a joint that keeps its name is skipped and listed. Skin weights, joint order and inverse binds are not touched, and both modes are one undo step. Control names and driver ids that embed a joint name are not renamed.

## Joint map

In the Skeleton tab, a folded Joint map lists every joint with its canonical name. Change a row with the select (Unmapped sends null). Clear drops your overrides and returns to the detected map.

## Limits

- Conventions are humanoid. Quadrupeds and other creatures are not detected by name tables.
- The `VRMC_vrm` humanoid map of an imported VRM is not read; names are matched instead.
- Rigs that are not Y up with X lateral get no topology fallback.
