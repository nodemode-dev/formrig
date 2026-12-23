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
| Character Creator 5 | the `RL_` prefix, `Waist`, `Spine01`, `Spine02`, `NeckTwist01` and limbs named `L_` and `R_` |
| Rigify | `DEF-` names |
| Auto-Rig Pro | including `_ref` variants |
| CMU | `lfemur`, `lhumerus` |
| BVH | common BVH names |
| MPFB2 | `upperarm01` style |
| Momentum Human Rig (MHR) | `root`, `c_spine0` to `c_spine3`, `c_neck`, `c_head`, `l_upleg`, `l_uparm`, `l_wrist`, `l_ball` and the `r_` side; twist joints ending `_proc` and ends ending `_null` are known extras |
| FormRig | the names Build skeleton writes |

Detection runs name tables first, then known aliases, then limb detection, and finally a name-free topology pass (used only when fewer than 10 slots are filled): the hips is the shallowest joint with two downward children and one upward, legs are the two heaviest downward chains, and so on. Joints such as twist, ik, corrective, metacarpal and `_end` are reported as known extras, not as unknown. The topology pass assumes Y up and a lateral X axis.

The card shows a small status for the matched table:

| Status | Meaning |
| --- | --- |
| Verified | every name was checked against the vendor's own published list or against real files: Mixamo, VRM, Unity (Humanoid bone names in Unity 6000.6), HumanIK (the FBX SDK node list), CMU, BVH |
| Verified core | the body names were confirmed, but finger and extra names are recalled: Unreal 5, Character Creator, Character Creator 5 and Auto-Rig Pro |
| Recalled | written from documentation and memory, not checked against a real export: Rigify and VRoid |
| Read from file | MPFB2 and MHR, whose names are read from files |

If yours is misread, fix single joints in the joint map and report the file. The status was read from the sources on 2026-11-03; the Mixamo, VRM, CMU, BVH and MPFB2 tables were also checked against real files in earlier versions.

What changed in v0.12.0: HumanIK has no Jaw or Eye node, so those names are gone, and its spine and neck run to nine segments; HumanIK shoulder extras, finger bases, fourth digit joints, roll nodes and foot digits are known extras, not unknown. VRM 0.x thumbs (`ThumbProximal`, `ThumbIntermediate`, `ThumbDistal`) map in full, 52 of 52 (it was 50 with two unknown); when the thumb has an Intermediate joint, Proximal is read as Metacarpal and Intermediate as Proximal by position, an inference from the two specifications. Character Creator 5 is a new convention with the 22 body joints mapped and its finger sub-joints listed as known extras, because their names are not published; a CC5 rig detects at confidence 1.00 with about 22 of 52 mapped and 0 unknown, and that is not a failure. Rigify `ORG-` and `MCH-` joints and Auto-Rig Pro `c_traj` and `c_pos` are known extras. Auto-Rig Pro renamed to UE5 names with its IK and twist bones detects as Unreal 5, as its export option intends.

Before and after on synthetic rigs of 52 to 66 joints with the standard hierarchy, one per convention: Mixamo, Unreal 5, Unity, VRM 1.0, HumanIK, Character Creator, Rigify, Auto-Rig Pro and VRoid map 52 of 52 both before and after. VRM 0.x went from 50 mapped and 2 unknown to 52 and 0, a CC5 rig from unknown 0.16 (21 mapped, 31 unknown) to detected at 1.00, HumanIK with nine extra nodes from 9 unknown to 0, and Rigify with `ORG-` and `MCH-` joints from 3 unknown to 0. The sample files are unchanged: Xbot, Michelle and Soldier read Mixamo at 1.00, CesiumMan stays 0.38 unknown and Fox 0.10, because those two use their own names. No real CC5 export has been read; send one to complete the finger names.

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
