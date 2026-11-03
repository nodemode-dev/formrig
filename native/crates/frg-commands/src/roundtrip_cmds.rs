use frg_core::Document;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::roundtrip::{self, Analysis, Options, Record};
use crate::{args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn need_doc(s: &Session) -> Result<(), CommandError> {
    if s.doc.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    Ok(())
}

fn stamp_schema() -> Value {
    crate::no_args()
}

fn stamp(s: &mut Session, _a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    Ok(roundtrip::stamp(&s.doc))
}

fn props(extra: Value) -> Value {
    let mut p = json!({
        "path": {"type": "string", "description": "Absolute path of the returned GLB, glTF or FBX file."},
        "record": {"type": "object", "description": "The send record written when the model was sent (joint names, document fingerprint, row hashes). Optional."},
        "engine": {"type": "string", "enum": ["unity", "unreal", "other"], "description": "Which engine sent the file back: sets how many influences per vertex it keeps (4, 8, no limit). Default other."},
        "limit": {"type": "integer", "description": "Influences per vertex the sending engine keeps, 1 to 16; overrides engine. Rows with more influences than this in the open document are left out."},
        "tolerance": {"type": "number", "description": "Largest weight difference that still counts as unedited, default 0.0001."},
        "position_tolerance": {"type": "number", "description": "How close two vertices must be to match, as a fraction of the bounding box diagonal, default 0.00001."}
    });
    if let (Some(map), Some(more)) = (p.as_object_mut(), extra.as_object()) {
        map.extend(more.clone());
    }
    json!({"type": "object", "properties": p, "required": ["path"], "additionalProperties": false})
}

fn inspect_schema() -> Value {
    props(json!({}))
}

fn apply_schema() -> Value {
    props(json!({
        "shapes": {"type": "boolean", "description": "Also take the shapes whose deltas changed. Default false."},
        "method": {"type": "string", "enum": ["rows", "transfer"], "description": "rows (default) writes the edited rows; transfer moves the returned weights onto the open mesh by closest point, for a returned mesh that was re-meshed."}
    }))
}

fn options(a: &Value) -> Result<Options, CommandError> {
    let number = |key: &str, lo: f64, hi: f64, fallback: f64| -> Result<f64, CommandError> {
        match a.get(key) {
            None | Some(Value::Null) => Ok(fallback),
            Some(v) => v.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi).ok_or_else(|| bad(format!("{key} must be a number between {lo} and {hi}"))),
        }
    };
    let limit = match a.get("limit") {
        None | Some(Value::Null) => match a.get("engine").and_then(Value::as_str) {
            Some("unity") => Some(4),
            Some("unreal") => Some(8),
            _ => None,
        },
        Some(v) => Some(v.as_u64().filter(|x| (1..=16).contains(x)).ok_or_else(|| bad("limit must be a whole number from 1 to 16"))? as usize),
    };
    Ok(Options { tolerance: number("tolerance", 1e-6, 0.5, 1e-4)?, position_tolerance: number("position_tolerance", 1e-9, 0.01, 1e-5)?, limit, per_position: false })
}

struct Loaded {
    ret: Document,
    analysis: Analysis,
    path: String,
}

fn load(s: &Session, a: &Value) -> Result<Loaded, CommandError> {
    need_doc(s)?;
    let path = args::file_path(a, "path", None)?;
    if !std::path::Path::new(&path).is_file() {
        return Err(CommandError::new("not_found", format!("{path} is not a file on disk")));
    }
    let mut opts = options(a)?;
    opts.per_position = std::path::Path::new(&path).extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("fbx"));
    let ret =frg_io::import_file(&path).map_err(|e| CommandError::new("import_failed", format!("{path} could not be read: {e}")))?;
    let extras = roundtrip::read_extras(&path);
    let record = a.get("record").filter(|r| r.is_object()).map(Record::from_json);
    let analysis = roundtrip::analyse(&s.doc, &ret, &extras, record.as_ref(), &opts).map_err(|e| match e.split_once(':') {
        Some((code @ "not_skinned", text)) => CommandError::new(if code == "not_skinned" { "not_skinned" } else { "bad_file" }, text),
        Some(("bad_file", text)) => CommandError::new("bad_file", text),
        _ => CommandError::new("bad_file", e),
    })?;
    Ok(Loaded { ret, analysis, path })
}

fn with_file(mut report: Value, loaded: &Loaded) -> Value {
    let format = std::path::Path::new(&loaded.path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    report["file"] = json!(loaded.path);
    report["format"] = json!(format);
    report
}

fn inspect(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let loaded = load(s, a)?;
    let report = loaded.analysis.report.clone();
    Ok(with_file(report, &loaded))
}

fn transfer_rows(s: &Session, loaded: &mut Loaded, a: &Value) -> Result<Document, CommandError> {
    roundtrip::into_original_frame(&mut loaded.ret, &loaded.analysis);
    let bytes = frg_io::to_glb(&loaded.ret).map_err(|e| CommandError::new("export_failed", format!("the returned mesh could not be prepared: {e}")))?;
    let temp = std::env::temp_dir().join(format!("formrig_return_{}.glb", std::process::id()));
    std::fs::write(&temp, bytes).map_err(|e| CommandError::new("io", format!("could not write a temporary file: {e}")))?;
    let source_file = temp.to_string_lossy().into_owned();
    let mut scratch = Session { doc: s.doc.clone(), ..Session::default() };
    let _ = a;
    let targets: Vec<usize> = scratch.doc.meshes.iter().enumerate().filter(|(_, m)| m.skinned()).map(|(i, _)| i).collect();
    let mut failure = None;
    for t in targets {
        let Some(source) = roundtrip::pick_source(&scratch.doc, &loaded.ret, t) else { continue };
        let reply = crate::dispatch(&mut scratch, "weights.transfer", &json!({"source_file": source_file, "source_mesh": source, "target_mesh": t, "align": "none", "smooth_iterations": 0}));
        if let Err(e) = reply {
            failure = Some(e);
            break;
        }
    }
    let _ = std::fs::remove_file(&temp);
    match failure {
        Some(e) => Err(e),
        None => Ok(scratch.doc),
    }
}

fn apply(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut loaded = load(s, a)?;
    let method = a.get("method").and_then(Value::as_str).unwrap_or("rows");
    if method != "rows" && method != "transfer" {
        return Err(bad("method must be rows or transfer"));
    }
    let shapes = a.get("shapes").and_then(Value::as_bool).unwrap_or(false);
    let (mut doc, applied) = if method == "transfer" {
        let doc = transfer_rows(s, &mut loaded, a)?;
        (doc, json!({"method": "transfer"}))
    } else {
        if !loaded.analysis.lined_up {
            let reason = loaded.analysis.report["reason"].as_str().unwrap_or("the returned mesh does not line up").to_string();
            return Err(CommandError::new("not_lined_up", format!("{reason}; use the transfer method")));
        }
        let mut doc = s.doc.clone();
        let done = roundtrip::apply(&mut doc, &loaded.ret, &loaded.analysis, shapes, &s.doc);
        (doc, json!({"method": "rows", "rows": done.rows, "twins": done.twins, "skipped_new_joint": done.skipped_new_joint, "clamped": done.clamped, "shapes": done.shapes, "shape_vertices": done.shape_vertices}))
    };
    doc.dirty = true;
    s.replace("Apply Returned Edits", doc);
    let report = with_file(loaded.analysis.report.clone(), &loaded);
    let mut out = summary_of(s);
    out["roundtrip"] = report;
    out["applied"] = applied;
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command { id: "roundtrip.stamp", mcp: "roundtrip_stamp", group: Group::Skin, label: "Stamp For Send", description: "A fingerprint of the open document with the joint names and one hash per skinned vertex row, kept with a send so a file that comes back from Unity or Unreal can be matched to it.", keys: &[], hints: READ, schema: stamp_schema, run: stamp },
        Command { id: "roundtrip.inspect", mcp: "roundtrip_inspect", group: Group::Skin, label: "Inspect Returned Edits", description: "Read a model that came back from Unity or Unreal and report what changed against the open document: weight rows by joint, joints added or renamed, shapes, and the scale and axis fitted. An FBX that holds one row per position counts a hard edge pair as one edited row and lists the vertex that follows it as twins_following. Changes nothing.", keys: &[], hints: READ, schema: inspect_schema, run: inspect },
        Command { id: "roundtrip.apply", mcp: "roundtrip_apply", group: Group::Skin, label: "Apply Returned Edits", description: "Write the edited weight rows (and with shapes the changed shape deltas) of a returned model into the open document; unedited rows keep their exact values. The transfer method moves weights onto the open mesh by closest point for a re-meshed return. One undo step.", keys: &[], hints: WRITE, schema: apply_schema, run: apply },
    ]
}
