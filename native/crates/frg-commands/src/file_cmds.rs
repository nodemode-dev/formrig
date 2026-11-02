use frg_core::Document;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, no_args, Command, CommandError, Group, Session, DESTROY, EXTERNAL, WRITE};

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

fn export_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "Absolute path to write."},
            "format": {"type": "string", "enum": ["glb", "gltf", "vrm"], "description": "glb is one file; gltf writes the .gltf and a .bin beside it; vrm writes VRM 1.0 as one GLB (humanoid, expressions, look-at, spring bones; clips are left out)."}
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
    doc.dirty = true;
    s.replace("Import", doc);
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
    if let Some(stem) = std::path::Path::new(&path).file_stem().and_then(|x| x.to_str()) {
        s.doc.name = stem.to_string();
    }
    let bytes = frg_io::save_project(&s.doc, frg_core::ENGINE_VERSION).map_err(|e| CommandError::new("save_failed", e))?;
    args::write_atomic(&path, &bytes)?;
    s.doc.path = Some(path.clone());
    s.doc.dirty = false;
    s.epoch += 1;
    Ok(json!({"path": path}))
}

fn export(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "path", None)?;
    let format = args::string(a, "format")?;
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is nothing to export"));
    }
    let fail = |e: String| CommandError::new("export_failed", e);
    if format == "vrm" {
        let (vrm, report) = frg_io::to_vrm(&mut s.doc).map_err(fail)?;
        args::write_atomic(&path, &vrm)?;
        return Ok(json!({"path": path, "bytes": vrm.len(), "vrm": report}));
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
            description: "Write the document to a .frig project file (zip with manifest.json and scene.glb).",
            keys: &["Mod+S"],
            hints: WRITE,
            schema: project_schema,
            run: save,
        },
        Command {
            id: "file.export",
            mcp: "file_export",
            group: Group::File,
            label: "Export Model",
            description: "Write the document as GLB 2.0, glTF with a .bin, or VRM 1.0, keeping the skeleton, skin weights, hierarchy and morph targets. VRM needs the required humanoid bones (see vrm.state) and writes VRMC_vrm with meta, humanoid, expressions and look-at, plus VRMC_springBone when springs exist.",
            keys: &["Mod+Shift+E"],
            hints: WRITE,
            schema: export_schema,
            run: export,
        },
    ]
}
