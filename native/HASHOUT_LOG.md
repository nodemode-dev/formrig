# HASHOUT_LOG · native

Living context for the Rust engine. What would be comments in the crates lives here, newest first. Read before editing anything under `native/`.

## v0.1.0 · 2026-11-01

### Workspace

- Crates: `frg-core` (document), `frg-io` (import, export, project), `frg-commands` (registry, history, session), `frg-py` (PyO3 module `frg_engine`). `frg-wasm` and `frg-skin` are deferred.
- Dependency versions mirror formfabric: pyo3 0.29 with abi3-py312, gltf 1.4 (utils, names), ufbx 0.11, zip 2 (deflate only), glam 0.34, serde 1, serde_json 1. `Cargo.lock` was seeded from formfabric's and pruned by cargo. No base64 crate: `frg-io/src/b64.rs` is a 25 line decoder for glTF data URIs.
- `rust-toolchain.toml` pins 1.99.1 with clippy and rustfmt but without the wasm target, since there is no wasm crate yet.
- `frg-py` has no pyproject: `maturin develop -m native/crates/frg-py/Cargo.toml` works from the Cargo metadata alone, module name `frg_engine`.

### Document (frg-core)

- One `Document` per session: `nodes` (index equals the source node index for glTF), `meshes` (one entry per glTF primitive or FBX material part), `materials` (name and base colour only), optional `Skeleton`, `warnings`.
- A `Node` lists `meshes: Vec<usize>`; a mesh shared by several nodes is stored once. Static meshes live in node space; skinned meshes live in the space the inverse bind matrices expect, and their node transform is ignored (glTF rule). `bounds()` follows the same rule.
- `Joint` stores its node index, the nearest joint ancestor as `parent`, and the inverse bind matrix. Local and world matrices in `doc.summary` come from the node hierarchy, so they stay consistent with export.
- Skin weights are `SkinSet`s of 4 influences each; two sets give 8. `influences` in the summary is the real maximum non-zero count per vertex, not the capacity.
- Morph targets keep their position and normal deltas and default weights so export is lossless. Target names come back as `target_N` on glTF import because the gltf crate does not expose `extras` here; FBX channel names are kept and written to `extras.targetNames`.
- Only the first glTF skin is kept. Nodes that use another skin lose their weights and a warning is added. Non-triangle primitives are skipped with a warning.

### Import (frg-io)

- glTF reader is formfabric's buffer handling (data URI, relative external files inside the model folder, size caps) minus the body-specific reduction. `.vrm` is read as GLB.
- FBX: ufbx with `right_handed_y_up`, `target_unit_meters` 1.0, `SpaceConversion::AdjustTransforms` (local transforms are adjusted, the root node is not carrying the conversion), `GeometryTransformHandling::ModifyGeometry`, animation ignored.
- FBX skeleton is the union of every bone referenced by a skin cluster, plus bone ancestors up to the root, so one rig shared by several meshes works. Inverse bind is the inverse of `cluster.bind_to_world` (or `node_to_world` for ancestor bones). Skinned vertices are baked to world space with `cluster.geometry_to_world`, which is what makes one inverse bind valid for every mesh. Up to 8 weights per vertex are kept (top 8, renormalised). Blend shapes become morph targets using the last keyframe of each channel. Known: not run against a skinned FBX here, no sample file was available.
- OBJ: polygons are fan triangulated, vertices are unified by (v, vt, vn), v of vt is flipped for the glTF origin, units are taken as metres. STL: ascii or binary (size check against the triangle count), unwelded with facet normals. PLY: ascii and binary little endian, float and integer properties, face lists fan triangulated; big endian is refused.
- Import validates the document (indices, skin bounds, node graph) before it replaces the session.

### Export (frg-io)

- GLB 2.0 and glTF with a `.bin` beside it are written from one builder. One glTF mesh per distinct node mesh group, so shared meshes stay shared. Meshes not referenced by a node get a root node of their own.
- Skin: `skins[0]` with all joints, `inverseBindMatrices`, and `skeleton` set to the first joint without a joint parent. JOINTS_n and WEIGHTS_n are written per skin set, morph targets as POSITION (and NORMAL) deltas with `weights`.
- `.frig` is a zip: `manifest.json` (`format` formrig-project, `version` 1, `app_version`, `name`) and `scene.glb`. Open caps entries at 64, manifest at 16 MiB, scene at 1 GiB. The format is not changed once released.

### Commands (frg-commands)

- Registry shape is formfabric's (`Command`, `Hints`, `catalogue`, `dispatch_json`, scalar coercion and schema validation in `args.rs`). Groups: system, file, doc, history.
- History is snapshot based: `Session::replace` pushes the previous document, `reset` (new, open) clears history. 50 steps, 1 GiB approximate cap. Undo and redo with nothing to do reply `{"epoch"}` unchanged instead of an error.
- `epoch` bumps on new, import, open, save (path and dirty change), undo and redo. Import sets `dirty` true and leaves `path` null so a Save always asks for a `.frig` location; save renames the document to the file stem.
- `frg_commands::glb(&Session)` returns an empty vector for an empty document; `frg-py` caches the bytes per epoch.
- `frg-py::guarded` is formfabric's panic guard generalised: dispatch returns an `internal` error reply, `glb()` raises `ValueError`.

### Verified by running

- `cargo build --release`, `cargo clippy --workspace -- -D warnings` and `--all-targets` clean on 1.99.1.
- `maturin develop --release` into a throwaway venv, then import of OBJ, ASCII and binary STL, PLY, the two formfabric MPFB2 GLBs (163 joints, 13380 vertices, 4 influences), a hand written ASCII FBX (Z up, centimetre scale converted), `glb()`, `.frig` save and open, glTF export and re-import.

## v0.2.0

- First skinned FBX run, on the owner's Mixamo characters (X Bot, Y Bot, Peasant Man, Lola, Zlorp; local only, never committed): all import with 43 to 67 joints, heights 1.8 to 2.05 m after unit conversion, Zlorp (121 MB) in 0.2 s. An animation-only FBX (no mesh) is refused by `file.import`; clips are Phase 19.
- glTF-Validator flagged `ACCESSOR_WEIGHTS_NON_NORMALIZED` on X Bot (29) and Zlorp (370): after normalising in float, a lone weight can land one ulp under 1 (0.99999976), and the validator's tolerance scales with the non-zero count. `gltf_out` now snaps each vertex: the largest weight becomes 1 minus the sum of the others, across all weight sets. All seven test exports then validate with 0 errors.
- Remaining validator warning on some FBX exports: `NODE_SKINNED_MESH_LOCAL_TRANSFORMS` (the mesh node keeps the FBX node transform; glTF ignores it for skinned meshes, so rendering is unaffected). Resetting it needs the vertices re-expressed in the skeleton's space; revisit with the export profiles in Phase 20.

### v0.2.0 · rig (frg-rig, ENGINE-RIG)

- New crate `frg-rig` (deps: frg-core, glam). `frg-core` gains `Rig` (template, markers, stage, provisional_skin) on `Document` and `rig.rs`; `Rig::state()` is the one JSON shape used by `rig.state`, `doc.summary.rig` and the `.frig` manifest `rig` key. The key is written only when the rig is not default; old projects open with `Rig::default()`. `frg-core` now depends on serde_json (already a workspace dependency).
- Stage: `rig.template` moves none to markers; `rig.build` sets skeleton (provisional or none bind). `bound` is reserved for the Phase 9 real skin. Undo is the existing snapshot history, so template, marker, guess, build and joint edits are each one step.
- Markers: ids are the contract's. `required` is true for the core humanoid set, false for finger and face markers (the builder derives them from proportions when absent). `rig.guess` never overwrites a marker with source `user`; `only_missing` also keeps guessed ones. `rig.marker` and `rig.symmetrize` mirror across a plane taken from the placed left/right pairs (normal from the pair vectors, flattened to the horizontal plane), falling back to the centre markers' x.
- Frame: the cloud is the union of every mesh sampled densely from its triangles (5 mm at 1.8 m, 3 M cap), static meshes in world space, skinned meshes in skin space. Humanoid frame: lateral axis is whichever of x or z is wider in the 65 to 90 % height band, forward sign from the feet versus shins, symmetry plane refined by mirrored histogram correlation. Animals: body axis is the longer horizontal extent, head end is the end with the higher mean height.
- Humanoid guess (published anthropometric proportions plus cross-section measurement): crotch is the first height where the section closes at the symmetry plane; pelvis 0.104 H and hip joint 0.066 H above it; ankle from the instep (front profile drops to shin level); knee halfway hip to ankle; toe at 0.64 of heel to front; arm axis is a line fit through bbox centres of lateral slabs beyond the torso edge (torso edge by gap clustering so hanging arms do not count), shoulder is the mean of the torso half width below the armpit and tip minus 0.416 H, wrist is tip minus 0.106 H, elbow halfway; neck is found from the narrowest section above the shoulders; chest at 0.637 pelvis to neck; head top and chin from the top slab and the face profile drop. Arms that never leave the torso fall back to a weak estimate (confidence 0.5). Face markers are proportional (confidence 0.35). Quadruped and bird are crude (feet clusters, body extremities, confidence 0.3). Multileg, tentacle, prop, mechanical only get root plus tip or body.
- Error on X_Bot_derigged against the X_Bot.fbx joints (mapping in the contract): median 1.16 cm, maximum 6.46 cm (head_top: the Mixamo HeadTop_End leans 6 cm forward of the skull centre line). The FBX joint world positions in `doc.summary` of rigged Mixamo files are not reliable (all upper bones report the same point), so ground truth was taken as the inverse of the exported inverse bind matrices; revisit the FBX local transforms (`SpaceConversion::AdjustTransforms`) before Phase 9.
- Build: root joint (floor under the pelvis), then VRM names for humanoids: `hips`, `spine`, `chest`, `upperChest` (`spine_04` and up sit between `chest` and `upperChest`), `neck`, `neck_02`.., `head`, `leftShoulder` (clavicle) and so on, `leftToes`, `leftEye`/`rightEye`/`jaw` with the face option, `tail_01`.. from the hips. Spine joints are on the quadratic through pelvis, chest and neck markers at `tc * k / n`. Head joint is 0.32 of the way from neck to head top. Fingers: LOD 5 is thumb (Metacarpal, Proximal, Distal) plus Index, Middle, Ring, Little (Proximal, Intermediate, Distal); LOD 3 is thumb, Index, Middle; LOD 1 is one `MiddleProximal` mitten joint. Quadruped names: `pelvis`, `spine_01..`, `neck_01..`, `head`, `snout`, `tail_01..`, `front_upperleg_l`, `front_lowerleg_l`, `front_foot_l`, `front_toes_l`, `hind_upperleg_l`, `hind_lowerleg_l`, `hind_foot_l`, `hind_toes_l` and `_r`. Bird: `pelvis`, `spine_01..`, `neck_01..`, `head`, `beak`, `tail_01..`, `wing_01_l` to `wing_04_l`, `upperleg_l`, `lowerleg_l`, `foot_l`, `toes_l`.
- Orientation: bone local Y points at the first child; X is the limb plane normal for arms and legs (arm default up, leg default lateral) and the horizontal perpendicular to Y elsewhere. `roll` in `doc.summary` is the twist about the bone of the joint rotation relative to the shortest-arc frame from +Y, `length` is the distance to the first child; neither is stored. `rig.roll` recomputes all rotations (auto, world_up, plane).
- Provisional bind: every mesh is flattened first (static meshes baked to world space with the node transform, node reset to identity and detached to the scene root, so skinned mesh nodes carry no transform) then each vertex gets weight 1 on the nearest bone segment (segments run joint to each child, leaves get a half-length tail, the `root` joint is not a deformer). Meshes shared by several nodes are baked once against the first node. Joint edits re-run the rigid bind while `provisional_skin` is true. Replacing a skin removes the old joint nodes and re-attaches their non-joint children to the nearest kept ancestor keeping world position.
- `rig.build` returns `has_skin` when any mesh is skinned, the skin is not our provisional one and `replace_skin` is not true; a skeleton without skinned meshes is replaced silently.
- Joint edits act on world matrices: moving a joint aims its parent and itself at the new position with the shortest arc and rebases children so they stay put; mirror targets are found by name (`left`/`right` prefix or contained word, `_l`/`_r`, `.L`/`.R`) across the plane x equal to the mean of the left/right pairs. The engine assumes the lateral axis is x for joint mirroring. Inverse binds are forced to a last row of 0 0 0 1 (glTF-Validator rejects `1.0000001`).
- Verified: `cargo build --release`, `cargo clippy --workspace -- -D warnings` (also `--all-targets`), `./formrig engine build`, then Python: X_Bot_derigged humanoid fingers 5 face on (56 joints, GLB validates with 0 errors and 0 warnings), MPFB2 female and male with skin stripped (A pose, 53 and 43 joints), Zlorp as quadruped, bird and tentacle (no crash, `has_skin` returned then replaced), `.frig` save and reopen keeps template, markers, stage, skeleton and provisional flag, undo and redo across template, guess, marker, symmetrize and build, joint move, add, rename, reparent, remove, mirror and roll.
- Known limits: A-pose arm guesses are weak (MPFB2 elbow about 10 cm off its own rig); characters facing along x are handled by the frame but joint mirroring assumes x; the quadruped and bird guesses are placeholders for Phase 13.

### v0.2.0 · mesh check

- New crate `frg-analyze` (deps: frg-core, glam only): `check(&Document) -> Report` and `fix_facing`, `fix_origin`, `fix_scale(doc, Option<f32>)`, `fix_up`, `fix_merge`, `fix_degenerate`, each returning a new `Document` or a `Problem{code,message}`. `mesh.check` and `mesh.fix` in `frg-commands/src/mesh_cmds.rs` (group `doc`).
- Points are world space for static meshes and skin space for skinned ones. Welding is per mesh, grid-quantised at 1e-5 of the overall diagonal. Components are union-find over welded ids; `closed` means zero open edges. Degenerate means a collapsed welded id or area under half of (1e-5 diag) squared.
- Orientation: mirror error (mean nearest distance of reflected samples, normalised by height) for the three axes picks the lateral axis; the plane is refined by a three-stage scan. Up is the remaining axis with the larger extent (Y preferred); facing sign is 2x (feet slice mean minus shin slice mean) plus (head mean minus neck mean) along the remaining axis, unknown under 0.4% of height. Z up reports facing `unknown` until the up fix is applied. Upside-down models are not detected.
- `origin_offset` is the feet centre point: symmetry plane, lowest point, mean of the bottom 3% along the facing axis. `fix origin` moves it to the world origin. `fix facing` rotates about the vertical axis through it so the model faces +z.
- Pose: principal axis of the arm region (outside 16% of height from the plane, 45% to 95% of height) per side, angle below horizontal; T up to 14 degrees, A to 62, else other; null when a side has under 40 points.
- Every fix is one similarity transform applied to the root nodes, to skinned and unplaced meshes, and to the inverse binds (ib times the inverse transform), so skins stay valid. `merge` welds vertices equal in position, uv, skin and morph deltas and averages their normals; `scale` takes a factor or unit string (m, cm, mm, in). A fix with nothing to do returns error `no_change` and makes no undo step.
- Unit hint from height: under 12 m, 12 to 400 cm, 400 and up mm, 58 to 82 in.
- Component kinds: mesh or node name keywords first, then size (a quarter of the largest piece is body), position outside the body bounds is prop, small spherical high pieces are eyes, large open high pieces are hair, else unknown.
- Registered in `lib.rs` (`mod mesh_cmds`, `all.extend(mesh_cmds::commands())`), `frg-analyze` in the workspace and `frg-commands` dependency lists. `mesh.fix` returns `summary_of`, so it carries the `rig` key.

### v0.2.0 · FBX node transforms (parent session)

- Mixamo FBX joints all reported nearly the same world position (every bone above the hips at about 1.146 m): each node's raw `local_transform` carried the 0.01 unit scale while its translation stayed in centimetres, so composing TRS compounded the scale to zero down the chain. `fbx.rs` now sets each node from ufbx's evaluated matrices: local = inverse(parent `node_to_world`) times own `node_to_world`, which already folds in unit, axis and FBX inheritance rules. Checked on X Bot (hips 1.043 m, head 1.599 m, hands ±0.713 m, feet 0.087 m) and Zlorp; all six Mixamo exports still validate with 0 errors; the rigged X Bot's overlay sits inside the body in the window.
