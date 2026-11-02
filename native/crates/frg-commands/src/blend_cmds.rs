use frg_blend::Fail;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{Command, CommandError, Group, Session, READ, WRITE};

fn conv(f: Fail) -> CommandError {
    CommandError::new(f.code, f.message)
}

fn compare_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "a": {"description": "live, geometric or a candidate index. Default live."},
            "b": {"description": "live, geometric or a candidate index."},
            "report": {"type": "boolean", "description": "Include the skin.report scores of both. Default true."}
        },
        "required": ["b"],
        "additionalProperties": false
    })
}

fn compare(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    frg_blend::compare(&s.doc, a).map_err(conv)
}

fn blend_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "from": {"description": "A candidate index, or geometric for a fresh voxel bind computed on the fly."},
            "regions": {
                "type": "array",
                "description": "Where to mix the source into the live weights.",
                "items": {
                    "type": "object",
                    "properties": {
                        "limb": {"description": "A limb name from the rig limbs, or a list of them."},
                        "joints": {"type": "array", "description": "Joint indices or names."},
                        "vertices": {"type": "array", "items": {"type": "integer"}},
                        "mesh": {"type": "integer", "description": "Mesh of a vertices region. Default the first mesh the source covers."},
                        "descendants": {"type": "boolean", "description": "Also take every joint below the limb or joints, for example the fingers of an arm. Default false."}
                    },
                    "additionalProperties": false
                }
            },
            "amount": {"type": "number", "description": "0 keeps the live weights, 1 takes the source. Default 1."},
            "falloff": {"type": "integer", "description": "Mesh rings over which the mix fades out at region borders, 0 to 32. Default 6."}
        },
        "required": ["from", "regions"],
        "additionalProperties": false
    })
}

fn blend(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut doc = s.doc.clone();
    let (report, changed) = frg_blend::blend(&mut doc, a).map_err(conv)?;
    if changed {
        doc.dirty = true;
        s.replace("Blend skin", doc);
    }
    let mut out = summary_of(s);
    out["blend"] = report;
    Ok(out)
}

fn snapshot_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mesh": {"type": "integer", "description": "Mesh whose weights to keep. Default the largest skinned mesh."},
            "source": {"type": "string", "description": "Label stored with the candidate. Default snapshot."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn snapshot(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mesh = a.get("mesh").and_then(Value::as_u64).map(|m| m as usize);
    let source = a.get("source").and_then(Value::as_str).unwrap_or("snapshot");
    let mut doc = s.doc.clone();
    let out = frg_blend::snapshot(&mut doc, mesh, source).map_err(conv)?;
    doc.dirty = true;
    s.replace("Keep skin as candidate", doc);
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "skin.compare",
            mcp: "skin_compare",
            group: Group::Skin,
            label: "Compare Skin",
            description: "Read only. Compares two weight sources, live, geometric (a fresh voxel bind computed on the fly) or a stored candidate. Returns the largest weight difference per limb group, the percent of vertices whose dominant joint agrees, and the skin.report scores of both.",
            keys: &[],
            hints: READ,
            schema: compare_schema,
            run: compare,
        },
        Command {
            id: "skin.blend",
            mcp: "skin_blend",
            group: Group::Skin,
            label: "Blend Skin",
            description: "Mixes the weights of a candidate, or of a fresh geometric bind, into the live weights inside limbs, joints or vertices, fading out smoothly at the region borders. Candidate joints are mapped by name, then canonical name, and unmatched joints fold into their nearest mapped ancestor. Weights stay exactly normalised, the influence cap holds and locked joints keep their weights. One undo step. Returns the border smoothness, per region change and the checks.",
            keys: &[],
            hints: WRITE,
            schema: blend_schema,
            run: blend,
        },
        Command {
            id: "skin.snapshot",
            mcp: "skin_snapshot",
            group: Group::Skin,
            label: "Keep Skin As Candidate",
            description: "Stores the current skin weights of one mesh as a candidate (joints plus sparse weights) so they can be compared and blended after a rebind. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: snapshot_schema,
            run: snapshot,
        },
    ]
}
