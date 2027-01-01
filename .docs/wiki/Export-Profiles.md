# Export profiles

The Export tab writes the document for a target. A profile sets names, axes, units and influence limits on a copy of the document, checks the copy, and writes it. The open document is never changed. For one GLB with a reduced humanoid skeleton, 4 influences and sparse morph targets, see [Game export](Game-Export).

## Formats

| Format | Notes |
| --- | --- |
| GLB, glTF | skin, joints, morphs, clips and the FormRig data kept; spring chains and colliders as `VRMC_springBone`, which other apps read; custom properties of nodes as they came in; the skin always passes the Khronos validator |
| FBX | FBX 7.4 binary written by FormRig (no Autodesk SDK). Axis (Y up or Z up), forward, unit (metres or centimetres), embedded animation, and numbered blend shape names for tools that need them |
| VRM | 1.0 and 0.x: humanoid bones, expressions, look-at, first person, spring bones and licence fields |
| BVH | one clip, chosen unit, order and rate |
| USD | through the OpenUSD add-on (about 224 MB, TOST-1.0); UsdSkel with joints, weights, blendshapes and animation |

Textures are kept. Base colour, normal, emissive, occlusion and metallic-roughness images are read from GLB, glTF, VRM and FBX files, stored in the project, and written back by GLB, glTF and VRM. FBX writes base colour, normal and emissive images; occlusion and metallic-roughness have no portable FBX slot and are listed as left out. The Textures choice for FBX is Beside the file (default: copies in a `NAME.textures` folder with relative paths), In the file (embedded, binary FBX only) or Leave out.

The material settings of a GLB, glTF or VRM file are kept too: opaque, cut-out (with its cutoff) or blended transparency, two-sided faces, the metallic and roughness values, and the strength of the normal and occlusion images. They are stored in the project and written back by GLB, glTF, VRM and the game export. FBX has no place for them. Shading beyond glTF's basic material, such as clear coat, sheen, unlit or MToon, is not kept.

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

The T pose profiles (Unity, Godot, Mixamo, VRChat, VRM 1.0 and VRM 0.x) bake a T pose into the exported copy when an arm is more than 20.5 degrees off horizontal: the arm joints are turned level, the skin is posed and becomes the new rest, and inverse bind matrices are rewritten. Weights and shapes are kept, and the open character is not changed. Turn the T pose option off (`t_pose: false` on `export.run`) to keep the current rest pose. The bake now turns the shoulders too, and a four-legged skeleton gets its own reference pose (see Quadruped reference pose below).

### Bake mode

Pose applies to chooses what the bake changes. Move the mesh (default) poses the skin and makes that the new rest, as before, with the skin frame fixed so a rig whose joints sit under a scaled parent (Soldier) no longer stretches its edges. Keep the mesh leaves every vertex where it was: the joints are turned to the pose and their inverse bind matrices are recomputed, so the bind matrices stay what they were (a difference of 2.4e-7 on Michelle). The character keeps the arm pose it had, and the status says so. Armpit repair is dimmed with Keep the mesh because nothing is posed.

### Armpit repair

Armpit repair acts only on Move the mesh. The region is the skin within 1.5 upper arm radii of the underarm point, and posed vertices are never relaxed.

| Mode | What it does |
| --- | --- |
| Automatic (default) | tries Off, Fit weights (3 and 8 sweeps), Smooth weights (1, 2, 4 and 8 passes), Delta mush (2, 5 and 10 iterations) and Helper joint on a copy and keeps the one with the lowest score, then lists what it tried. The score counts the armpit volume outside 0.90 to 1.10 of rest, the shortest edge below 0.6, the longest above 1.6, the 99th percentile above 1.3 and flipped faces |
| Fit weights | chooses the weights of each armpit vertex (at most four skin classes, a pattern search of 1 to 20 sweeps) so that the dual quaternion result of the unchanged rest vertex keeps its edge lengths and the region volume and has no flips, while staying near the old weights and its neighbours. Each arm is fitted on its own region. The posed positions are always the skinning of the chosen weights; nothing is relaxed afterward |
| Smooth weights | smooths the skin weights in the region (border pinned, 4 influences) |
| Delta mush | blends a Direct Delta Mush result (10 iterations, step 0.5) into the region through a smooth mask |
| Helper joint | adds a shoulder volume helper to the exported copy and bakes it with swing only |
| Off | plain dual quaternion |

The status card shows the chosen method with its passes, the volume per side before and after the repair, the edge range, flipped faces, and for Keep the mesh the bind difference. The volume is the unsigned sum of the triangle fans from the region centroid, which also works on a rig like Soldier's. Measured at arm angle 45 and 30 with Automatic, which now chooses Fit weights (volume, shortest edge, longest edge, left and right; plain dual quaternion in brackets): Michelle at 45 0.99 and 1.01, 0.75 and 0.79, 1.22 and 1.30 (0.80, 0.49, 1.19); Michelle at 30 1.01 and 1.01, 0.78 and 0.81, 1.32 and 1.28; Soldier at 45 0.99 and 0.94, 0.74 and 0.70, 1.22 and 1.16 (0.76, 0.40, 1.14); Soldier at 30 1.00 and 0.99, 0.82 and 0.75, 1.09 and 1.11. All eight sides sit inside volume 0.90 to 1.10, shortest edge at least 0.6, longest edge at most 1.6, with no flipped faces. The longest edge over the whole mesh is unchanged by the repair (Michelle 1.52 and 1.33, Soldier 1.76 and 1.50, the same as without it). Fit is the same weight change as the older methods, made before the pose is evaluated, which is what the limits measure. Fit weights is rejected when the worst edge ratio is not better than the plain pose, which keeps it from making the Fox worse (an unguarded fit gave 7.8 there). Re-binding the armpit after the pose cannot change the posed positions that the limits measure, so it is not offered. Check the shoulders in your target at a large arm angle.

### Quadruped reference pose

For a fox or a horse, T pose and A pose both mean one reference pose: the spine level, every leg chain from its root to the foot vertical and the soles on the floor. Fox spine pitch went from 22.4 to 0.0 degrees and the Horse from 14.4 to 0.0. Skin influences from a joint far from the vertex (a hoof vertex weighted 44 percent to the pelvis, say) are dropped on the exported copy before the bake and the rest renormalised. With Armpit repair on Automatic or Fit weights, a four-legged bake also fits the hot spots at the hips (edge ratios outside 0.65 to 1.5 plus two rings, one fit per connected spot). The Horse reference pose had 2 of 1,750 hip edges above 1.6 (the longest 2.38); it now has none and the longest is 1.15. The Fox longest edge ratio stays 1.60.

### Pose choice

The Pose choice in the Export pane is Automatic (what the profile asks for), T pose, A pose or As it is (no bake). A pose lowers each upper arm to Arm angle below horizontal (10 to 80 degrees, default 45); every humanoid profile is marked as taking an A pose. Posing skin is Volume keeping (default: dual quaternion blend, which reduces the armpit collapse) or Linear (the older blend). Pose applies to and Armpit repair are described above. After a write the status shows the arm angles before and after, the number of vertices moved, the Armpit volume (the shortest edge compared with its rest length near the armpit) and a warning when it falls below 0.6: the armpit may pinch, so try Volume keeping or a smaller arm angle. The shoulder joint itself stays at rest. The pose line in the pane names the active option; the T pose finding in the check list still reads as a T pose recommendation whatever you chose. Send to other apps from the same tab: see [GoF](GoF).

## Facts and gaps

The Unity, Unreal, Godot, VRChat, Blender, Maya and USD facts were read from the vendors' public pages and are cited in the profile data. Not verifiable from those pages: which 15 bones Unity marks as required (FormRig uses hips, spine, head and three leg and three arm bones), the Unreal Mannequin bone names, the `vrc.v_` aliases, Godot's influence limit, Maya's default influence count and the USD metres-per-unit default. Loading each export in its real target remains the final check.

The Unity, Unreal and Godot profiles are provided and have not yet been verified inside each engine. Springs can now be baked into a clip, so any exporter can carry them: bake springs into a clip. From 0.14.3, VRM files keep their humanoid map and expressions when opened.

Not done: BVH as a profile (a quadruped BVH still imports as a retarget source, see [Retarget](Retarget)) and vertex and bone budgets per target.

## Units

The document stores what one model unit is (metres, centimetres, millimetres, inches, feet or a custom number). Export reports use it: the Unreal profile's sole shift (`sole_y_shift_m`) and every length in the status are in real metres whatever the mesh is drawn in. Set it in the Check tab, see [Check](Check).

## VRM licence fields

The VRM form in the tab sets the authors, licence terms and permissions. Empty authors become `Unknown` with a warning. The licence URL must be `https://vrm.dev/licenses/1.0/`. Only the fields you fill are written.

A character that brings its own VRM 1.0 terms, an imported VRM or a project that was exported as VRM before, shows those terms, and the export changes only the fields you change; a field you empty is removed. Any other character starts with the terms you used last on this computer. A VRM 0.x file does not bring its terms along, so it starts with the strictest ones: no author, only the author may use it, no commercial use, no changes.
