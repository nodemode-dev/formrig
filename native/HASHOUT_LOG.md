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
