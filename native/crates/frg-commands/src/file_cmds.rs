use frg_core::Document;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, no_args, Command, CommandError, Group, Session, DESTROY, EXTERNAL};

fn path_schema(note: &'static str) -> Value {
    json!({
        "type": "object",
        "properties": {"path": {"type": "string", "description": note}},
        "required": ["path"],
        "additionalProperties": false
    })
}

fn import_schema() -> Value {
    path_schema("Absolute path of a glb, gltf, vrm, fbx, obj, stl or ply model.")
}

fn project_schema() -> Value {
    path_schema("Absolute path of the .frig project.")
}

fn save_schema() -> Value {
    let mut schema = project_schema();
    schema["properties"]["overwrite"] = args::overwrite_schema();
    schema
}

fn export_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "Absolute path to write."},
            "format": {"type": "string", "enum": ["glb", "gltf", "vrm", "bvh", "fbx"], "description": "fbx writes binary FBX 7.4 (mesh, skin, blend shapes, clips) with axis, unit, forward and embed_anim; glb is one file; gltf writes the .gltf and a .bin beside it; vrm writes VRM 1.0 (or 0.x with vrm_version) as one GLB (humanoid, expressions, look-at, spring bones; clips are left out); bvh writes the skeleton and one clip as a Biovision file."},
            "vrm_version": {"type": "string", "enum": ["0", "1"], "description": "VRM only. 1 (default) writes VRMC_vrm 1.0. 0 writes the VRM 0.x extension: the model is turned to face -Z, thumbs use the 0.x names, spring bones and colliders use the 0.x layout, and chest and neck are required."},
            "clip": {"type": "integer", "minimum": 0, "description": "BVH only. Index of the clip to write; the first clip when left out, the rest pose when the document has none."},
            "unit": {"type": "string", "enum": ["m", "cm"], "description": "BVH only. Length unit of offsets and positions, m by default."},
            "order": {"type": "string", "enum": ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"], "description": "BVH only. Euler order of the rotation channels, ZXY by default."},
            "fps": {"type": "number", "minimum": 1, "maximum": 480, "description": "BVH only. Frame rate; the clip's own rate when left out."},
            "axis": {"type": "string", "enum": ["y_up", "z_up"], "description": "FBX only. Up axis of the file, y_up by default. unit (m or cm) also applies to FBX: coordinates are written in that unit with UnitScaleFactor set to match."},
            "forward": {"type": "string", "enum": ["+x", "-x", "+y", "-y", "+z", "-z"], "description": "FBX only. File axis the character faces, +z for y_up and -y for z_up by default; it must be perpendicular to the up axis."},
            "embed_anim": {"type": "boolean", "description": "FBX only. Write the clips as animation stacks, true by default."},
            "textures": {"type": "string", "enum": ["copy", "embed", "none"], "description": "FBX only. copy (default) writes the base colour, normal and emissive images into a NAME.textures folder beside the file and references them by relative path; embed stores them inside the FBX; none leaves them out. Occlusion and metallic-roughness maps have no portable FBX slot and are listed in the report as dropped."},
            "morph_names": {"type": "string", "enum": ["names", "index"], "description": "FBX only. names (default) keeps the morph names. index writes 0, 1, 2 ... as the blend shape channel names: three.js FBXLoader names morph tracks by index and GLTFExporter looks that index up as a name, so only index names let FBXLoader then GLTFExporter convert animated morphs."},
            "overwrite": args::overwrite_schema()
        },
        "required": ["path", "format"],
        "additionalProperties": false
    })
}

fn read_file(path: &str) -> Result<Vec<u8>, CommandError> {
    std::fs::read(path).map_err(|e| CommandError::new(if e.kind() == std::io::ErrorKind::NotFound { "not_found" } else { "io" }, format!("could not read {path}: {e}")))
}

fn new(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    s.reset(Document { name: "Untitled".into(), ..Document::default() });
    Ok(json!({}))
}

fn import(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "path", None)?;
    if !std::path::Path::new(&path).exists() {
        return Err(CommandError::new("not_found", format!("{path} does not exist")));
    }
    let mut doc = frg_io::import_file(&path).map_err(|e| CommandError::new("import_failed", e))?;
    crate::anim_cmds::separate_names(&mut doc);
    doc.dirty = true;
    s.replace(crate::history_cmds::IMPORT, doc);
    s.weight_clip = None;
    Ok(summary_of(s))
}

fn open(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "path", None)?;
    let bytes = read_file(&path)?;
    let mut doc = frg_io::open_project(bytes).map_err(|e| CommandError::new("open_failed", e))?;
    doc.path = Some(path);
    doc.dirty = false;
    s.reset(doc);
    Ok(summary_of(s))
}

fn save(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "path", Some(frg_io::EXTENSION))?;
    if s.doc.path.as_deref() != Some(path.as_str()) {
        args::may_replace(a, &path)?;
    }
    if let Some(stem) = std::path::Path::new(&path).file_stem().and_then(|x| x.to_str()) {
        s.doc.name = stem.to_string();
    }
    let bytes = frg_io::save_project(&s.doc, frg_io::APP_VERSION).map_err(|e| CommandError::new("save_failed", e))?;
    args::write_atomic(&path, &bytes)?;
    s.doc.path = Some(path.clone());
    s.doc.dirty = false;
    s.epoch += 1;
    Ok(json!({"path": path}))
}

fn export(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let format = args::string(a, "format")?;
    let path = args::file_path(a, "path", Some(format))?;
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is nothing to export"));
    }
    args::may_replace(a, &path)?;
    if format == "gltf" {
        args::may_replace(a, &std::path::Path::new(&path).with_extension("bin").to_string_lossy())?;
    }
    let fail = |e: String| CommandError::new("export_failed", e);
    if format == "vrm" {
        let old = a.get("vrm_version").is_some_and(|v| v.as_str() == Some("0") || v.as_i64() == Some(0));
        let (vrm, report) = if old { frg_io::to_vrm0(&s.doc) } else { frg_io::to_vrm(&mut s.doc) }.map_err(fail)?;
        args::write_atomic(&path, &vrm)?;
        return Ok(json!({"path": path, "bytes": vrm.len(), "vrm": report}));
    }
    if format == "bvh" {
        let clip = a.get("clip").and_then(Value::as_u64).map(|c| c as usize);
        let unit = a.get("unit").and_then(Value::as_str).unwrap_or("m");
        let order = a.get("order").and_then(Value::as_str).unwrap_or("ZXY");
        let fps = a.get("fps").and_then(Value::as_f64).map(|f| f as f32);
        let (text, report) = frg_io::to_bvh(&s.doc, clip, unit, order, fps).map_err(fail)?;
        args::write_atomic(&path, text.as_bytes())?;
        return Ok(json!({"path": path, "bytes": text.len(), "bvh": report}));
    }
    if format == "fbx" {
        let axis = match a.get("axis").and_then(Value::as_str).unwrap_or("y_up") {
            "y_up" => frg_io::FbxAxis::YUp,
            "z_up" => frg_io::FbxAxis::ZUp,
            other => return Err(CommandError::new("bad_args", format!("axis must be y_up or z_up, not {other}"))),
        };
        let unit = match a.get("unit").and_then(Value::as_str).unwrap_or("m") {
            "m" => frg_io::FbxUnit::Metre,
            "cm" => frg_io::FbxUnit::Centimetre,
            other => return Err(CommandError::new("bad_args", format!("unit must be m or cm, not {other}"))),
        };
        let textures = match a.get("textures").and_then(Value::as_str) {
            None => frg_io::FbxTextures::Copy,
            Some(t) => frg_io::FbxTextures::parse(t).ok_or_else(|| CommandError::new("bad_args", format!("textures must be copy, embed or none, not {t}")))?,
        };
        let opts = frg_io::FbxOptions { axis, unit, forward: a.get("forward").and_then(Value::as_str).map(str::to_string), embed_anim: a.get("embed_anim").and_then(Value::as_bool).unwrap_or(true), textures, target: Some(path.clone()) };
        let (fbx, mut report) = frg_io::to_fbx_with(&s.doc, &opts, a.get("morph_names").and_then(Value::as_str) == Some("index")).map_err(fail)?;
        args::write_atomic(&path, &fbx)?;
        report["textures"]["files"] = json!(frg_io::write_fbx_textures(&s.doc, &opts).map_err(fail)?);
        return Ok(json!({"path": path, "bytes": fbx.len(), "fbx": report}));
    }
    let bytes = if format == "glb" {
        let glb = frg_io::to_glb(&s.doc).map_err(fail)?;
        args::write_atomic(&path, &glb)?;
        glb.len()
    } else {
        let bin_path = std::path::Path::new(&path).with_extension("bin");
        let bin_name = bin_path.file_name().and_then(|n| n.to_str()).unwrap_or("scene.bin").to_string();
        let (json, bin) = frg_io::to_gltf(&s.doc, &bin_name).map_err(fail)?;
        args::write_atomic(&path, &json)?;
        if !bin.is_empty() {
            args::write_atomic(&bin_path.to_string_lossy(), &bin)?;
        }
        json.len() + bin.len()
    };
    Ok(json!({"path": path, "bytes": bytes}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "file.new",
            mcp: "file_new",
            group: Group::File,
            label: "New Project",
            description: "Discard the current document and history and start an empty project. Unsaved work is lost.",
            keys: &["Mod+N"],
            hints: DESTROY,
            schema: no_args,
            run: new,
        },
        Command {
            id: "file.import",
            mcp: "file_import",
            group: Group::File,
            label: "Import Model",
            description: "Replace the document with a model file (glb, gltf, vrm, fbx, obj, stl, ply). Converted to Y up, metres, right handed. Undoable. Returns the document summary.",
            keys: &["Mod+I"],
            hints: EXTERNAL,
            schema: import_schema,
            run: import,
        },
        Command {
            id: "file.open",
            mcp: "file_open",
            group: Group::File,
            label: "Open Project",
            description: "Open a .frig project, replacing the document and clearing history. Returns the document summary.",
            keys: &["Mod+O"],
            hints: EXTERNAL,
            schema: project_schema,
            run: open,
        },
        Command {
            id: "file.save",
            mcp: "file_save",
            group: Group::File,
            label: "Save Project",
            description: "Write the document to a .frig project file (zip with manifest.json and scene.glb). An existing file other than the document's own project is refused unless overwrite is true.",
            keys: &["Mod+S"],
            hints: DESTROY,
            schema: save_schema,
            run: save,
        },
        Command {
            id: "file.export",
            mcp: "file_export",
            group: Group::File,
            label: "Export Model",
            description: "Write the document as GLB 2.0, glTF with a .bin, or VRM 1.0, keeping the skeleton, skin weights, hierarchy and morph targets. VRM needs the required humanoid bones (see vrm.state) and writes VRMC_vrm with meta, humanoid, expressions and look-at, plus VRMC_springBone when springs exist; vrm_version 0 writes the VRM 0.x extension instead. Format bvh writes the skeleton and one clip (clip, unit, order, fps) as a Biovision file. Format fbx writes binary FBX 7.4 with the mesh, skin clusters, blend shapes, materials and every clip as an animation stack (axis y_up or z_up, unit m or cm, forward, embed_anim); the report lists counts and the axes written. An existing file is refused unless overwrite is true.",
            keys: &["Mod+Shift+E"],
            hints: DESTROY,
            schema: export_schema,
            run: export,
        },
    ]
}
