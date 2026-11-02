use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn apply_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joints": {"type": "array", "description": "Joints as {name, parent: name or null, position: [x, y, z]} in world space, metres, Y up. At most 512."},
            "weights": {"type": ["object", "array", "null"], "items": {"type": "object"}, "description": "{mesh: mesh index, rows: [[vertex, joint name, weight], ...]}, or a list of such objects with different mesh indices for a model with several meshes; meshes left out get the default voxel bind. Without it the default voxel bind runs."},
            "source": {"type": "string", "description": "Adapter id the result came from."},
            "mode": {"type": "string", "enum": ["replace", "candidate"], "description": "replace builds the skeleton and skin in the live rig. candidate only stores the result in ext ai candidates. Default replace."},
            "max_influences": {"type": "integer", "enum": [4, 8], "description": "Influences kept per vertex. Default 4."},
            "candidate": {"type": "integer", "description": "Instead of joints and weights: make the stored candidate with this index the live rig."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn apply(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mode = a.get("mode").and_then(Value::as_str).unwrap_or("replace");
    let cap = match a.get("max_influences").and_then(Value::as_u64) {
        None | Some(4) => 4,
        Some(_) => 8,
    };
    let (input, mode) = match a.get("candidate").and_then(Value::as_u64) {
        Some(i) => (frg_ai::candidate_input(&s.doc, i as usize, cap).map_err(bad)?, "replace"),
        None => (frg_ai::parse(a).map_err(bad)?, mode),
    };
    let order = frg_ai::parents_first(&input.joints).map_err(bad)?;
    let mut doc = s.doc.clone();
    if mode == "candidate" {
        let index = frg_ai::add_candidate(&mut doc, &input).map_err(bad)?;
        doc.dirty = true;
        s.replace("Add AI candidate", doc);
        let mut out = summary_of(s);
        out["ai"] = json!({"mode": "candidate", "index": index, "source": input.source, "joints": input.joints.len()});
        return Ok(out);
    }
    let report = frg_ai::apply(&mut doc, &input, &order).map_err(|e| CommandError::new("ai_failed", e))?;
    s.replace("Apply AI rig", doc);
    let mut out = summary_of(s);
    let mut ai = report.json();
    ai["mode"] = json!("replace");
    ai["source"] = json!(input.source);
    out["ai"] = ai;
    Ok(out)
}

fn candidates_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"index": {"type": "integer", "description": "Also list the joints and canonical map of this candidate."}},
        "required": [],
        "additionalProperties": false
    })
}

fn candidates(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    Ok(frg_ai::summary(&s.doc, a.get("index").and_then(Value::as_u64).map(|i| i as usize)))
}

fn remove_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"index": {"type": "integer", "description": "Candidate index from ai.candidates."}},
        "required": ["index"],
        "additionalProperties": false
    })
}

fn remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let index = a.get("index").and_then(Value::as_u64).ok_or_else(|| bad("index must be a candidate index"))? as usize;
    let mut doc = s.doc.clone();
    let id = frg_ai::remove_candidate(&mut doc, index).map_err(bad)?;
    s.replace("Remove AI candidate", doc);
    let mut out = frg_ai::summary(&s.doc, None);
    out["removed"] = json!({"index": index, "id": id});
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "ai.apply",
            mcp: "ai_apply",
            group: Group::Ai,
            label: "Apply AI Rig",
            description: "Imports the result of a rigging model. Builds an editable skeleton from the joints (parents first, bones aimed at their main child, names mapped to canonical humanoid names when they allow), then binds the given weights normalised and capped to 4 or 8 influences, or runs the default voxel bind when there are none. Vertices without rows keep a voxel bind. Mode candidate stores the result in ext ai candidates without touching the live rig. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: apply_schema,
            run: apply,
        },
        Command {
            id: "ai.candidates",
            mcp: "ai_candidates",
            group: Group::Ai,
            label: "AI Candidates",
            description: "Read only. Lists the stored rig candidates with source, joint count, weight rows, canonical mapping and whether their joint names match the live skeleton.",
            keys: &[],
            hints: READ,
            schema: candidates_schema,
            run: candidates,
        },
        Command {
            id: "ai.candidate.remove",
            mcp: "ai_candidate_remove",
            group: Group::Ai,
            label: "Remove AI Candidate",
            description: "Deletes one stored candidate by index. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: remove_schema,
            run: remove,
        },
    ]
}
