use frg_core::Document;
use frg_weights::{Fail, Mode, Norm, Stats, Target};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, Command, CommandError, Group, Session, READ, SET, WRITE, DESTROY};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn conv(f: Fail) -> CommandError {
    CommandError::new(f.code, f.message)
}

fn uint(a: &Value, key: &str) -> Result<usize, CommandError> {
    a.get(key).and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| bad(format!("{key} must be a non-negative integer")))
}

fn num(a: &Value, key: &str, lo: f64, hi: f64, fallback: Option<f64>) -> Result<f32, CommandError> {
    let x = match a.get(key) {
        Some(v) => v.as_f64().ok_or_else(|| bad(format!("{key} must be a number")))?,
        None => fallback.ok_or_else(|| bad(format!("{key} is required")))?,
    };
    if !x.is_finite() || x < lo || x > hi {
        return Err(bad(format!("{key} must be between {lo} and {hi}")));
    }
    Ok(x as f32)
}

fn mode_of(a: &Value) -> Result<Mode, CommandError> {
    Mode::parse(args::string(a, "mode")?).ok_or_else(|| bad("mode must be replace, add, subtract, scale, smooth or sharpen"))
}

fn norm_of(a: &Value) -> Result<Norm, CommandError> {
    match a.get("normalize") {
        None => Ok(Norm::Interactive),
        Some(v) => v.as_str().and_then(Norm::parse).ok_or_else(|| bad("normalize must be interactive, post or off")),
    }
}

fn need_doc(s: &Session) -> Result<(), CommandError> {
    if s.doc.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    Ok(())
}

fn stats_json(doc: &Document, stats: &Stats) -> Value {
    let mut out = json!({"changed": stats.changed, "locks": doc.skin_locks});
    if stats.unweighted > 0 {
        out["unweighted"] = json!(stats.unweighted);
    }
    if let (Some(before), Some(after)) = (stats.symmetry_before, stats.symmetry_after) {
        out["symmetry"] = json!({"before": before, "after": after, "pairs": stats.pairs, "unmatched": stats.unmatched});
    }
    out
}

fn run(s: &mut Session, label: &str, f: impl FnOnce(&mut Document) -> Result<Stats, Fail>) -> Result<Value, CommandError> {
    need_doc(s)?;
    let mut doc = s.doc.clone();
    let stats = f(&mut doc).map_err(conv)?;
    let shown = stats_json(&doc, &stats);
    if stats.changed > 0 {
        doc.dirty = true;
        s.replace(label, doc);
    }
    let mut out = summary_of(s);
    out["weights"] = shown;
    Ok(out)
}

fn stroke_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": "integer", "description": "Skeleton joint index being painted."},
            "mode": {"type": "string", "enum": ["replace", "add", "subtract", "scale", "smooth", "sharpen"]},
            "value": {"type": "number", "description": "0..1. Target weight for replace, amount for add and subtract, multiplier for scale, strength for smooth and sharpen."},
            "meshes": {"type": "array", "description": "[{mesh, indices:[vertex], falloff:[0..1]}] one entry per engine mesh in document order; falloff defaults to 1."},
            "normalize": {"type": "string", "enum": ["interactive", "post", "off"], "description": "interactive keeps the painted value and redistributes among unlocked joints; post renormalises everything; off adds the slack to the largest."},
            "mirror": {"type": "boolean", "description": "Also paint the mirrored joint at the mirrored vertices."}
        },
        "required": ["joint", "mode", "value", "meshes"],
        "additionalProperties": false
    })
}

fn parse_targets(a: &Value) -> Result<Vec<Target>, CommandError> {
    let list = a.get("meshes").and_then(Value::as_array).ok_or_else(|| bad("meshes must be an array"))?;
    let mut out = Vec::new();
    for item in list {
        let mesh = uint(item, "mesh")?;
        let indices: Vec<u32> = item.get("indices").and_then(Value::as_array).ok_or_else(|| bad("indices must be an array"))?.iter().map(|x| x.as_u64().filter(|n| *n <= u32::MAX as u64).map(|n| n as u32).ok_or_else(|| bad("indices must be non-negative integers"))).collect::<Result<_, _>>()?;
        let falloff: Vec<f32> = match item.get("falloff") {
            None | Some(Value::Null) => Vec::new(),
            Some(v) => v.as_array().ok_or_else(|| bad("falloff must be an array"))?.iter().map(|x| x.as_f64().map(|f| f as f32).filter(|f| f.is_finite()).ok_or_else(|| bad("falloff must be numbers"))).collect::<Result<_, _>>()?,
        };
        if !falloff.is_empty() && falloff.len() != indices.len() {
            return Err(bad("falloff must have one value per index"));
        }
        out.push(Target { mesh, indices, falloff });
    }
    Ok(out)
}

fn stroke(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = uint(a, "joint")?;
    let mode = mode_of(a)?;
    let value = num(a, "value", 0.0, 1.0, None)?;
    let norm = norm_of(a)?;
    let mirror = a.get("mirror").and_then(Value::as_bool).unwrap_or(false);
    let targets = parse_targets(a)?;
    run(s, "Weight Stroke", |doc| frg_weights::stroke(doc, joint, mode, value, &targets, norm, mirror))
}

fn flood_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": "integer"},
            "mode": {"type": "string", "enum": ["replace", "add", "subtract", "scale", "smooth", "sharpen"]},
            "value": {"type": "number"},
            "mesh": {"type": "integer", "description": "Engine mesh index; every skinned mesh when absent."},
            "normalize": {"type": "string", "enum": ["interactive", "post", "off"]}
        },
        "required": ["joint", "mode", "value"],
        "additionalProperties": false
    })
}

fn flood(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = uint(a, "joint")?;
    let mode = mode_of(a)?;
    let value = num(a, "value", 0.0, 1.0, None)?;
    let norm = norm_of(a)?;
    let mesh = match a.get("mesh") {
        None | Some(Value::Null) => None,
        Some(_) => Some(uint(a, "mesh")?),
    };
    run(s, "Flood Weights", |doc| frg_weights::flood(doc, joint, mode, value, mesh, norm))
}

fn smooth_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": "integer", "description": "Smooth only this joint's channel; every joint when absent."},
            "iterations": {"type": "integer", "description": "1..50"},
            "strength": {"type": "number", "description": "0..1 blend toward the neighbour average per iteration."}
        },
        "required": ["iterations", "strength"],
        "additionalProperties": false
    })
}

fn smooth(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let iterations = num(a, "iterations", 1.0, 50.0, None)? as usize;
    let strength = num(a, "strength", 0.0, 1.0, None)?;
    let joint = match a.get("joint") {
        None | Some(Value::Null) => None,
        Some(_) => Some(uint(a, "joint")?),
    };
    run(s, "Smooth Weights", |doc| frg_weights::smooth(doc, joint, iterations, strength))
}

fn mirror_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"from": {"type": "string", "enum": ["left", "right"], "description": "The side whose weights are copied to the other side."}},
        "required": ["from"],
        "additionalProperties": false
    })
}

fn mirror(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let from_left = match args::string(a, "from")? {
        "left" => true,
        "right" => false,
        _ => return Err(bad("from must be left or right")),
    };
    run(s, "Mirror Weights", |doc| frg_weights::mirror(doc, from_left))
}

fn prune_schema() -> Value {
    json!({"type": "object", "properties": {"threshold": {"type": "number", "description": "Weights below this are removed, 0..1."}}, "required": ["threshold"], "additionalProperties": false})
}

fn prune(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let threshold = num(a, "threshold", 0.0, 1.0, None)?;
    run(s, "Prune Weights", |doc| frg_weights::prune(doc, threshold))
}

fn limit_schema() -> Value {
    json!({"type": "object", "properties": {"max": {"type": "integer", "description": "1..8 influences per vertex."}}, "required": ["max"], "additionalProperties": false})
}

fn limit(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let max = num(a, "max", 1.0, 8.0, None)? as usize;
    run(s, "Limit Influences", |doc| frg_weights::limit(doc, max))
}

fn empty_schema() -> Value {
    crate::no_args()
}

fn normalize(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    run(s, "Normalize Weights", frg_weights::normalize)
}

fn reset_schema() -> Value {
    json!({"type": "object", "properties": {"joint": {"type": "integer"}}, "required": ["joint"], "additionalProperties": false})
}

fn reset(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = uint(a, "joint")?;
    run(s, "Reset Joint Weights", |doc| frg_weights::reset(doc, joint))
}

fn lock_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"joints": {"type": "array", "description": "Joint indices."}, "locked": {"type": "boolean"}},
        "required": ["joints", "locked"],
        "additionalProperties": false
    })
}

fn lock(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    let joints: Vec<usize> = a.get("joints").and_then(Value::as_array).ok_or_else(|| bad("joints must be an array"))?.iter().map(|x| x.as_u64().map(|n| n as usize).ok_or_else(|| bad("joints must be non-negative integers"))).collect::<Result<_, _>>()?;
    let locked = a.get("locked").and_then(Value::as_bool).ok_or_else(|| bad("locked must be a boolean"))?;
    let mut doc = s.doc.clone();
    let changed = frg_weights::set_locks(&mut doc, &joints, locked).map_err(conv)?;
    let shown = json!({"changed": 0, "locks": doc.skin_locks});
    if changed {
        doc.dirty = true;
        s.replace(if locked { "Lock Joints" } else { "Unlock Joints" }, doc);
    }
    let mut out = summary_of(s);
    out["weights"] = shown;
    Ok(out)
}

fn at_schema() -> Value {
    json!({"type": "object", "properties": {"mesh": {"type": "integer"}, "vertex": {"type": "integer"}}, "required": ["mesh", "vertex"], "additionalProperties": false})
}

fn at(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let list = frg_weights::at(&s.doc, uint(a, "mesh")?, uint(a, "vertex")?).map_err(conv)?;
    let influences: Vec<Value> = list.into_iter().map(|(joint, name, weight)| json!({"joint": joint, "name": name, "weight": weight})).collect();
    Ok(json!({"influences": influences, "locks": s.doc.skin_locks}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command { id: "weights.stroke", mcp: "weights_stroke", group: Group::Skin, label: "Weight Stroke", description: "Apply one brush stroke to a joint's skin weights: the vertices and falloffs the stroke touched, with replace, add, subtract, scale, smooth or sharpen. Locked joints never change; one undo step.", keys: &[], hints: WRITE, schema: stroke_schema, run: stroke },
        Command { id: "weights.flood", mcp: "weights_flood", group: Group::Skin, label: "Flood Weights", description: "Apply a paint mode and value to a joint over a whole mesh or every skinned mesh.", keys: &[], hints: WRITE, schema: flood_schema, run: flood },
        Command { id: "weights.smooth", mcp: "weights_smooth", group: Group::Skin, label: "Smooth Weights", description: "Laplacian smoothing of skin weights over the mesh edges, for one joint or all of them.", keys: &[], hints: WRITE, schema: smooth_schema, run: smooth },
        Command { id: "weights.mirror", mcp: "weights_mirror", group: Group::Skin, label: "Mirror Weights", description: "Copy skin weights from one side of the symmetry plane to the other by position, swapping left and right joints by name. Reports the symmetry error before and after.", keys: &[], hints: WRITE, schema: mirror_schema, run: mirror },
        Command { id: "weights.prune", mcp: "weights_prune", group: Group::Skin, label: "Prune Weights", description: "Remove influences below a threshold and renormalise; every vertex keeps at least one.", keys: &[], hints: DESTROY, schema: prune_schema, run: prune },
        Command { id: "weights.limit", mcp: "weights_limit", group: Group::Skin, label: "Limit Influences", description: "Keep at most this many influences per vertex (1 to 8), dropping the smallest, and renormalise.", keys: &[], hints: DESTROY, schema: limit_schema, run: limit },
        Command { id: "weights.normalize", mcp: "weights_normalize", group: Group::Skin, label: "Normalize Weights", description: "Make every vertex's weights sum to exactly one, respecting locked joints.", keys: &[], hints: SET, schema: empty_schema, run: normalize },
        Command { id: "weights.reset", mcp: "weights_reset", group: Group::Skin, label: "Reset Joint Weights", description: "Remove one joint's weight and redistribute it to the remaining influences (to the parent joint when none remain).", keys: &[], hints: DESTROY, schema: reset_schema, run: reset },
        Command { id: "weights.lock", mcp: "weights_lock", group: Group::Skin, label: "Lock Joints", description: "Lock or unlock joints so no weights command changes their weights.", keys: &[], hints: SET, schema: lock_schema, run: lock },
        Command { id: "weights.at", mcp: "weights_at", group: Group::Skin, label: "Weights At Vertex", description: "The influences of one vertex, largest first, plus the locked joints.", keys: &[], hints: READ, schema: at_schema, run: at },
    ]
}
