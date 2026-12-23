---
name: formrig-rigging
description: "Use when the person wants a character model rigged, checked, skinned, given a face, shapes or motion, or exported for Unity, Unreal, Godot, VRM or Blender, and the formrig MCP tools (file_import, mesh_check, rig_template, rig_guess, rig_build, skin_bind and the rest) are available. Covers the order of work end to end through tool calls: import, check and fix, template, guess, build, bind, report, controls, face, shapes, retarget a library clip, export GLB and VRM, validate. Covers reading each result, the confidence and report thresholds, long calls, error codes and recovery with undo. Not for changing formrig's own source code; use formrig-harness for that."
license: Apache-2.0
metadata:
  nodemode.author: nodemode-ai
  nodemode.pack-version: "0.10.0"
---

# Rigging a character with formrig

formrig holds one document in the MCP server process. Each tool is one engine command; each change is one undo step (`history_undo`, `history_redo`). A failed call changes nothing. The formrig window, when open, is a separate process with its own document.

## Conventions

1. Every file path is absolute. A relative path fails with `bad_args`.
2. A result is in `structuredContent`: `{ok, tool, elapsedMs, result}` or `{ok:false, error:{code, message, hint}}`. Read `result`; act on `error.hint`.
3. A result above 60000 characters is saved under the data folder and `result.saved_to` names the file. Read that file.
4. Joint matrices are left out of document summaries. `anim_pose` gives world joint positions.
5. Long tools (`mesh_check`, `mesh_fix`, `skin_bind`, `face_fit`, `ai_apply`) carry `_meta` `formrig/long`. `face_fit` took about 24 to 28 seconds on a 13380 vertex body. Send `_meta.progressToken` to get a started and a finished notification, and allow a client timeout of at least 120 seconds.
6. Annotations tell what is safe: `readOnlyHint` tools never change the document; `destructiveHint` tools discard data (file_new, file_import, weights_prune, weights_limit, weights_reset, control_remove, morph_remove).
7. Resources: `formrig://catalogue`, `formrig://document/summary`, `formrig://library/clips` (absolute paths of the bundled motions), `formrig://guide/rigging`.

## Order of work

1. Import. `file_import {path}` (glb, gltf, vrm, fbx, obj, stl, ply). Read meshes, vertices, skinned, joints and `warnings`.
2. Check. `mesh_check` returns `issues`; each has a `code` and often a `fix`. Apply each fix with `mesh_fix {fix}` (facing, origin, scale, up, merge, degenerate), then run `mesh_check` again. An issue with no `fix` (for example `open_edges`) is information; carry on unless it sits on the body. Seen: MPFB2 body gave `origin`, fixed by `mesh_fix origin`; Lola gave `unwelded` (fix `merge`) and `open_edges`.
3. Template. `rig_template {kind:"humanoid", fingers:5, face:true}`. Other kinds: quadruped, bird, multileg, tentacle, prop, mechanical.
4. Guess. `rig_guess` places markers and returns `confidence` per marker (0 to 1). Markers under 0.5 are suspect: move them with `rig_marker` or pull one onto the surface with `rig_snap`, then `rig_guess {only_missing:true}` never overwrites placed markers. Read `rig_state` to see all markers.
5. Build. `rig_build`. A mesh that already has a skin, as with MPFB2 and Mixamo files, answers `has_skin`; resend with `{replace_skin:true}`. The skeleton then has canonical joint names (56 joints for the humanoid with five fingers and no face joints).
6. Bind. `skin_bind {method:"voxel", max_influences:4}` takes about one to three seconds on these bodies. `closest`, `hierarchy` and `heat` are alternatives; `skin_parts` suggests per-part overrides for garments, eyes and hair.
7. Report. `skin_report {poses:"quick"}` returns a `score` and sections binding, bleed, rom, symmetry, caps, parts, each `pass`, `warn` or `fail`. Binding or bleed failing means rebind or paint (`weights_*`). A `rom` fail alone on a quick report means extreme poses stretch; run `poses:"rom"`, read `worst`, and fix those joints with `weights_smooth`, `weights_flood` or `weights_stroke`. Do not export on a binding fail.
8. Controls. `control_build` (67 controls on the humanoid), `control_state` to read them, `control_set` to pose, `control_key` to bake a pose into a clip. Optional: `helpers_add` for twist and volume joints on a bound character. Limb solvers: `control_build` options `eyes`, `spline_chains` and `digitigrade` (`auto`, `on`, `off`) choose them; `control_limb {limb, settings}` changes a limb's solver (`two_bone`, `leg3`, `spline`, `fk`) and its settings, `control_eyes` sets eye aim and limits, `control_piston` and `control_piston_remove` manage pistons, `control_fit_coupling {limb, clip}` fits a hock coupling. `control_state` lists them; every one bakes to joint keys through `control_key`.
9. Face. `face_build {tier:"standard"}` (core, standard or rich), `face_landmarks`, `face_fit` (long), then `face_shapes_generate {set:"arkit"}` for the 52 ARKit shapes (`set:"all"` adds ext_ and viseme shapes). Check with `face_qa` and `face_expressions`. Fix a shape with the `morph_*` tools. On a character that carries the face rig's 72 control morphs (made in FormFabric or FormCharacter), `face_rig_state` lists them and `face_rig_set {pose}` (or `values`, or `capture {scheme:"arkit", values}` from a tracker) sets an expression. `face_eyes_target` says whether the eyes can be driven, and `face_eyes_motion {seed, seconds}` adds a clip of looking and blinking eyes (`target` makes them follow a point).
10. Retarget. Read `formrig://library/clips` for absolute paths, then `anim_retarget {source:{path}, name}`. Feet planting is on by default; the result `slide_mm` gives foot slide before and after (Walk_Forward: 25.1 mm mean before, 0.0 after on MPFB2). `anim_list` shows the clips. `anim_retarget_batch {paths}` does several. With the Motion library add-on installed, `motion_library {query, category}` lists its 471 clips, `motion_target` says whether the character's chain map is ready, `motion_library_retarget {clip, name}` retargets one (`root_motion: "in_place"` keeps it on the spot), `motion_idle {stance}` makes a looping idle and `motion_loop {clip}` loops a clip; when `motion_library` says installed false, tell the person to install the add-on or run `./formrig motion fetch`.
11. Export. `export_profiles` lists ids: unity, unreal, godot, mixamo, vrchat, vrm1, vrm0, blender, maya, usd. For each: `export_check {profile}` then `export_run {profile, path}`; the extension must match the profile format (godot and blender glb, vrm1 and vrm0 vrm, the others fbx). Findings carry `severity` (error, warning, info), a `message` and a `fix`. An error blocks the write unless `options.force` is true; a warning writes. `vrm_state` shows missing bones and the VRM meta; set authors and licence terms with `vrm_meta_set` before publishing a VRM. For one game-ready GLB (55 humanoid joints at most in Unity and Unreal naming, 4 influences per vertex, sparse morphs, clips as animations), `export_game_plan` reports what it would hold without writing (read `skeleton.required_missing`, `parts[].influences_after` and `warnings`; a missing joint means mapping the chains with `anim_retarget_chain_set`), then `export_game_run {path, clips: "all"}` writes it.
12. Validate. `export_check` is the in-engine check. For files, a glTF validator on the GLB and VRM, and a three-vrm load of the VRM, are the outside checks when the person has them.
13. Save. `file_save {path}` writes a `.frig` project; `file_open` reads one.

## When a tool fails

| code | meaning | do |
| --- | --- | --- |
| bad_args | schema or path wrong | read the message, resend per the inputSchema |
| empty, no_mesh | no model | `file_import` |
| no_skeleton | no skeleton yet | `rig_template`, `rig_guess`, `rig_build` |
| no_skin | not bound | `skin_bind` |
| no_controls | no control rig | `control_build` |
| has_skin | mesh already skinned | `rig_build {replace_skin:true}` |
| bad_joint, bad_index | wrong index | list first (`rig_state`, `anim_list`) |
| internal | engine fault | `history_undo`, report it |

If a later step looks wrong, `history_undo` returns to the last good step; `history_redo` goes forward.

## Pose warnings

`pose.t` (arm not horizontal) is a warning for profiles that recommend a T pose. The file still writes. MPFB2 is an A pose (arm 47 to 53 degrees off) and exports with the warning; Mixamo T pose bodies (Lola, arm about 2 degrees) do not warn on it.

## Do not

1. Do not call `file_new` or `file_import` with unsaved work you need; both replace the document.
2. Do not guess markers under 0.5 confidence and move on without looking at them.
3. Do not report an export as good without `export_check` findings.
4. Do not send relative paths.

## Where these tools run

The formrig MCP server runs on a computer, over stdio (`./formrig run mcp`, or the installed app's `formrig run mcp`; add `--check` for its name, version and tool count), for Claude Code, Codex, OpenCode, Grok Build, Cursor and Antigravity; `./formrig agents install` writes their client files. FormRig for Android has no MCP server: there the window's Assistant runs the window's own commands with a language model provider chosen in Preferences, Providers, and agents in Termux work on files, not on this document.
