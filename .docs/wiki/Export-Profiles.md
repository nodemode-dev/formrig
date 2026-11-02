# Export profiles

The Export tab writes the document for a target. A profile sets names, axes, units and influence limits on a copy of the document, checks the copy, and writes it. The open document is never changed.

## Formats

| Format | Notes |
| --- | --- |
| GLB, glTF | skin, joints, morphs, clips and the FormRig data kept; the skin always passes the Khronos validator |
| FBX | FBX 7.4 binary written by FormRig (no Autodesk SDK). Axis (Y up or Z up), forward, unit (metres or centimetres), embedded animation, and numbered blend shape names for tools that need them |
| VRM | 1.0 and 0.x: humanoid bones, expressions, look-at, first person, spring bones and licence fields |
| BVH | one clip, chosen unit, order and rate |
| USD | through the OpenUSD add-on (about 224 MB, TOST-1.0); UsdSkel with joints, weights, blendshapes and animation |

Textures are kept. Base colour, normal, emissive, occlusion and metallic-roughness images are read from GLB, glTF, VRM and FBX files, stored in the project, and written back by GLB, glTF and VRM. FBX writes base colour, normal and emissive images; occlusion and metallic-roughness have no portable FBX slot and are listed as left out. The Textures choice for FBX is Beside the file (default: copies in a `NAME.textures` folder with relative paths), In the file (embedded, binary FBX only) or Leave out.

## Profiles

| Profile | Format | Axes, unit | Influences | What it sets |
| --- | --- | --- | --- | --- |
| Unity | FBX | Y up, metres | 4 or 8 | Humanoid bone names, at least 15 bones, T pose by default |
| Unreal | FBX | Z up, +X forward, centimetres | 4, 8 or 12 | a `root` joint above the pelvis, `ue5` names |
| Godot | GLB | Y up, metres | 4 or 8 | glTF 2.0; T pose facing +Z |
| Mixamo-compatible | FBX | Y up, centimetres | 4 or 8 | `mixamorig:` names |
| VRChat | FBX | Y up, metres | 4 or 8 | humanoid, jaw and eye bones, viseme shapes renamed to the wiki codes (`sil`, `pp`, `ff`, `th`, ...), size 0.5 to 5 m |
| VRM 1.0, VRM 0.x | VRM | Y up, metres | 4 or 8 | 0.x faces -Z and is turned on a copy |
| Blender | GLB or FBX | Y up (GLB); FBX axis and unit are free | 4 or 8 | |
| Maya | FBX | Y up, centimetres | 4 or 8 | |
| USD | USD | Y up | 4 or 8 | routes to the add-on |

Influences is a choice inside the profile's allowed list; weights are merged, capped, renormalised and the largest takes the residual so sums are exact.

## Check

Check runs when you change the target or an option and lists findings with a severity, a fix hint and a count. A finding marked "Fixed on export" is repaired automatically and does not block. Errors that remain disable Export (the engine refuses without `force`, and the window offers no force switch).

Errors include: no skeleton on a humanoid profile, joint indices outside the skeleton, negative or non-finite weights, unweighted vertices, sums off by more than 1e-6, duplicate joints on a vertex, NaN anywhere, empty or duplicate joint names, duplicate morph names, and missing required humanoid bones. Warnings include influences above the cap, skinned mesh nodes with a local transform, off-unit clip rotations, arms more than 20 degrees from horizontal (T pose), facing, size outside the profile range, missing VRChat visemes, and missing eye or jaw bones. Info lists morph count, how many materials carry images and which maps FBX leaves out, and meshes without UVs.

## Export

Press Export and choose a path. The prepared copy is checked again before writing.

The T pose profiles (Unity, Godot, Mixamo, VRChat, VRM 1.0 and VRM 0.x) bake a T pose into the exported copy when an arm is more than 20.5 degrees off horizontal: the arm joints are turned level, the skin is posed and becomes the new rest, and inverse bind matrices are rewritten. Weights and shapes are kept, and the open character is not changed. Turn the T pose option off (`t_pose: false` on `export.run`) to keep the current rest pose.

The Pose choice in the Export pane is Automatic (what the profile asks for), T pose, A pose or As it is (no bake). A pose lowers each upper arm to Arm angle below horizontal (10 to 80 degrees, default 45); every humanoid profile is marked as taking an A pose. Posing skin is Volume keeping (default: dual quaternion blend, which reduces the armpit collapse) or Linear (the older blend). After a write the status shows the arm angles before and after, the number of vertices moved, the Armpit volume (the shortest edge compared with its rest length near the armpit) and a warning when it falls below 0.6: the armpit may pinch, so try Volume keeping or a smaller arm angle. The shoulder joint itself stays at rest. Send to other apps from the same tab: see [GoF](GoF).

## Facts and gaps

The Unity, Unreal, Godot, VRChat, Blender, Maya and USD facts were read from the vendors' public pages and are cited in the profile data. Not verifiable from those pages: which 15 bones Unity marks as required (FormRig uses hips, spine, head and three leg and three arm bones), the Unreal Mannequin bone names, the `vrc.v_` aliases, Godot's influence limit, Maya's default influence count and the USD metres-per-unit default. Loading each export in its real target remains the final check.

Not done: T pose baking for shoulders and quadruped legs, smoothing of a pinched armpit, BVH as a profile, vertex and bone budgets per target.

## VRM licence fields

The VRM form in the tab sets the authors, licence terms and permissions. Empty authors become `Unknown` with a warning. The licence URL must be `https://vrm.dev/licenses/1.0/`. Only the fields you fill are written.
