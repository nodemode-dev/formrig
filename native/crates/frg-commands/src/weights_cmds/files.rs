use frg_weights::files::{Dest, Match, Missing, Options};
use serde_json::{json, Value};

use super::{bad, conv, flag, need_doc, num, uint};
use crate::doc_cmds::summary_of;
use crate::{args, Command, CommandError, Group, Session, DESTROY, WRITE};

const MAX_FILE: u64 = 512 * 1024 * 1024;

fn mesh_of(s: &Session, a: &Value) -> Result<usize, CommandError> {
    need_doc(s)?;
    let mi = match a.get("mesh") {
        None | Some(Value::Null) => s.doc.meshes.iter().position(|m| m.skinned()).ok_or_else(|| CommandError::new("no_skin", "build a skeleton with skin weights first"))?,
        Some(_) => uint(a, "mesh")?,
    };
    match s.doc.meshes.get(mi) {
        None => Err(CommandError::new("bad_index", format!("there is no mesh {mi}"))),
        Some(m) if !m.skinned() => Err(CommandError::new("not_skinned", format!("mesh {mi} carries no skin weights; bind first"))),
        Some(_) => Ok(mi),
    }
}

fn export_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mesh": {"type": "integer", "description": "Engine mesh index; the first skinned mesh when absent."},
            "format": {"type": "string", "enum": ["formrig", "gltf", "maya_xml", "maya_json"], "description": "formrig writes a .frweights.json file; gltf writes a GLB with the evaluated weights; maya_xml and maya_json write a Maya deformerWeights file of the evaluated weights."},
            "precision": {"type": "integer", "description": "maya_xml and maya_json only: 1..9 decimals. Absent writes each weight exactly."},
            "weight_tolerance": {"type": "number", "description": "maya_xml and maya_json only: weights at or below this are not written. Default 0."},
            "layers": {"type": "string", "enum": ["evaluated", "all"], "description": "evaluated writes the composite; all keeps the base, every layer, its mask and blend channel. Default evaluated."},
            "file": {"type": "string", "description": "Absolute path to write; for formrig the text is returned when absent."},
            "max_influences": {"type": "integer", "description": "gltf only, 1..8, default 4."},
            "overwrite": args::overwrite_schema()
        },
        "required": [],
        "additionalProperties": false
    })
}

fn export(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = mesh_of(s, a)?;
    let all = match a.get("layers").and_then(Value::as_str) {
        None | Some("evaluated") => false,
        Some("all") => true,
        Some(_) => return Err(bad("layers must be evaluated or all")),
    };
    let file = match a.get("file") {
        None | Some(Value::Null) => None,
        Some(_) => Some(args::file_path(a, "file", None)?),
    };
    if let Some(path) = &file {
        args::may_replace(a, path)?;
    }
    match a.get("format").and_then(Value::as_str).unwrap_or("formrig") {
        "formrig" => {
            let text = frg_weights::files::export_formrig(&s.doc, mi, all).map_err(conv)?;
            let bytes = text.len();
            let mut out = json!({"format": "formrig", "mesh": mi, "layers": if all { "all" } else { "evaluated" }, "bytes": bytes});
            match file {
                Some(path) => {
                    args::write_atomic(&path, text.as_bytes())?;
                    out["file"] = json!(path);
                }
                None => out["text"] = json!(text),
            }
            Ok(out)
        }
        "gltf" => {
            let path = file.ok_or_else(|| bad("file is required for the gltf format"))?;
            let max = num(a, "max_influences", 1.0, 8.0, Some(4.0))? as usize;
            let mut doc = s.doc.clone();
            doc.skin_locks.clear();
            frg_weights::limit(&mut doc, max).map_err(conv)?;
            let layered = doc.ext.get("paint_layers").cloned();
            if all {
                if let Some(l) = layered {
                    doc.ext.insert("paint_layers_export".into(), l);
                }
            } else {
                doc.ext.remove("dq_mask");
            }
            let bytes = frg_io::to_glb(&doc).map_err(|e| CommandError::new("export_failed", e))?;
            args::write_atomic(&path, &bytes)?;
            Ok(json!({"format": "gltf", "mesh": mi, "layers": if all { "all" } else { "evaluated" }, "max_influences": max, "bytes": bytes.len(), "file": path}))
        }
        kind @ ("maya_xml" | "maya_json") => {
            if all {
                return Err(bad("Maya files carry the evaluated weights only; choose evaluated"));
            }
            let precision = match a.get("precision") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_u64().filter(|p| (1..=9).contains(p)).map(|p| p as usize).ok_or_else(|| bad("precision must be a whole number from 1 to 9"))?),
            };
            let tolerance = num(a, "weight_tolerance", 0.0, 1.0, Some(0.0))?;
            let text = frg_weights::files::export_maya(&s.doc, mi, kind == "maya_json", precision, tolerance).map_err(conv)?;
            let mut out = json!({"format": kind, "mesh": mi, "layers": "evaluated", "bytes": text.len()});
            match file {
                Some(path) => {
                    args::write_atomic(&path, text.as_bytes())?;
                    out["file"] = json!(path);
                }
                None => out["text"] = json!(text),
            }
            Ok(out)
        }
        _ => Err(bad("format must be formrig, gltf, maya_xml or maya_json")),
    }
}

fn import_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "file": {"type": "string", "description": "Absolute path of a .frweights.json file or a Maya deformerWeights XML or JSON file."},
            "mesh": {"type": "integer", "description": "Engine mesh index; the first skinned mesh when absent."},
            "format": {"type": "string", "enum": ["auto", "formrig", "maya_xml", "maya_json"]},
            "vertex_match": {"type": "string", "enum": ["auto", "index", "position", "uv"], "description": "auto uses index when the vertex counts agree, else position."},
            "position_tolerance": {"type": "number", "description": "Fraction of the mesh bounding box diagonal (of the unit square for uv), default 0.001."},
            "joint_match": {"type": "array", "description": "Order of tries: name, path, namespace, order. Default name, path, namespace."},
            "missing_influence": {"type": "string", "enum": ["error", "drop", "fold_to_parent"], "description": "What to do with file influences that match no joint. Default error."},
            "normalize": {"type": "boolean", "description": "Make every row sum to one. Default true."},
            "target": {"type": "string", "enum": ["active", "base", "new_layer"], "description": "Where the weights go. Default active: the selected layer, or the base."},
            "layers": {"type": "string", "enum": ["restore", "ignore"], "description": "A FormRig file with layers brings them back (replacing the mesh layers) unless ignore. Default restore."}
        },
        "required": ["file"],
        "additionalProperties": false
    })
}

fn import(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = mesh_of(s, a)?;
    let path = args::file_path(a, "file", None)?;
    let meta = std::fs::metadata(&path).map_err(|_| CommandError::new("not_found", format!("{path} is not a file on disk")))?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(CommandError::new("bad_args", format!("{path} is not a readable weights file")));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::InvalidData => CommandError::new("io", format!("{path} is not a text weight file (FormRig JSON, Maya XML or Maya JSON)")),
        _ => CommandError::new("io", format!("{path} could not be read: {e}")),
    })?;
    let format = a.get("format").and_then(Value::as_str).unwrap_or("auto");
    let source = frg_weights::files::parse(&text, format).map_err(conv)?;
    let vertex_match = match a.get("vertex_match") {
        None | Some(Value::Null) => Match::Auto,
        Some(v) => v.as_str().and_then(Match::parse).ok_or_else(|| bad("vertex_match must be auto, index, position or uv"))?,
    };
    let missing = match a.get("missing_influence") {
        None | Some(Value::Null) => Missing::Error,
        Some(v) => v.as_str().and_then(Missing::parse).ok_or_else(|| bad("missing_influence must be error, drop or fold_to_parent"))?,
    };
    let dest = match a.get("target") {
        None | Some(Value::Null) => Dest::Active,
        Some(v) => v.as_str().and_then(Dest::parse).ok_or_else(|| bad("target must be active, base or new_layer"))?,
    };
    let joint_match: Vec<String> = match a.get("joint_match") {
        None | Some(Value::Null) => vec!["name".into(), "path".into(), "namespace".into()],
        Some(v) => v
            .as_array()
            .ok_or_else(|| bad("joint_match must be an array"))?
            .iter()
            .map(|x| x.as_str().filter(|t| ["name", "path", "namespace", "order"].contains(t)).map(str::to_string).ok_or_else(|| bad("joint_match holds name, path, namespace or order")))
            .collect::<Result<_, _>>()?,
    };
    let restore_layers = match a.get("layers").and_then(Value::as_str) {
        None | Some("restore") => true,
        Some("ignore") => false,
        Some(_) => return Err(bad("layers must be restore or ignore")),
    };
    let opts = Options { mesh: mi, vertex_match, tolerance: num(a, "position_tolerance", 0.0, 1.0, Some(0.001))?, joint_match, missing, normalize: flag(a, "normalize", true)?, dest, restore_layers };
    let mut doc = s.doc.clone();
    let rep = frg_weights::files::import(&mut doc, &source, &opts).map_err(conv)?;
    doc.dirty = true;
    doc.rig.provisional_skin = false;
    s.replace("Import Weights", doc);
    let mut out = summary_of(s);
    out["layers"] = frg_weights::stack::describe(&s.doc, mi);
    out["import"] = json!({
        "format": rep.kind,
        "vertex_match": rep.vertex_match,
        "matched": rep.matched,
        "unmatched": rep.unmatched,
        "unmatched_vertices": rep.unmatched_vertices,
        "influences_matched": rep.influences_matched,
        "influences_missing": rep.influences_missing,
        "influences_folded": rep.influences_folded,
        "layers_restored": rep.layers,
        "blend_mask": rep.blend,
        "warnings": rep.warnings,
    });
    Ok(out)
}

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command { id: "weights.export", mcp: "weights_export", group: Group::Skin, label: "Export Weights", description: "Write the skin weights of one mesh: a FormRig weights file (the evaluated weights, or the base with every layer, mask and blend mask) or a GLB with the evaluated weights. Read only on the model. An existing file is refused unless overwrite is true.", keys: &[], hints: DESTROY, schema: export_schema, run: export },
        Command { id: "weights.import", mcp: "weights_import", group: Group::Skin, label: "Import Weights", description: "Read skin weights from a FormRig weights file or a Maya deformerWeights XML or JSON file onto a mesh, matching vertices by index, position or uv and joints by name, path or order. Unmatched vertices keep their weights and are listed. One undo step.", keys: &[], hints: WRITE, schema: import_schema, run: import },
    ]
}
