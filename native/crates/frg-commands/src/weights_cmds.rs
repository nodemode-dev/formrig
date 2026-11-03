use frg_core::Document;
use frg_weights::{Align, Assoc, Fail, Gradient, InpaintMode, Missing, Mode, Norm, PasteMode, PasteOpts, Pass, Pick, Split, Stats, Target, TransferOptions};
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
    let mut out = json!({"changed": stats.changed, "skipped": stats.skipped, "locks": doc.skin_locks});
    if stats.unweighted > 0 {
        out["unweighted"] = json!(stats.unweighted);
    }
    if stats.blocked > 0 {
        out["blocked"] = json!(stats.blocked);
    }
    if let Some(d) = stats.deviation {
        out["max_deviation"] = json!(d);
    }
    if stats.symmetry_before.is_none() && stats.unmatched > 0 {
        out["unmatched"] = json!(stats.unmatched);
    }
    if let (Some(before), Some(after)) = (stats.symmetry_before, stats.symmetry_after) {
        out["symmetry"] = json!({"before": before, "after": after, "pairs": stats.pairs, "unmatched": stats.unmatched});
    }
    out
}

fn run(s: &mut Session, label: &str, f: impl FnOnce(&mut Document) -> Result<Stats, Fail>) -> Result<Value, CommandError> {
    need_doc(s)?;
    let mut doc = s.doc.clone();
    let stats = frg_weights::stack::with_active(&mut doc, f).map_err(conv)?;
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

fn flag(a: &Value, key: &str, fallback: bool) -> Result<bool, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(fallback),
        Some(v) => v.as_bool().ok_or_else(|| bad(format!("{key} must be a boolean"))),
    }
}

fn mesh_opt(a: &Value, key: &str) -> Result<Option<usize>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => Ok(Some(uint(a, key)?)),
    }
}

fn vertex_list(a: &Value, key: &str) -> Result<Option<Vec<u32>>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let list = v.as_array().ok_or_else(|| bad(format!("{key} must be an array of vertex indices")))?;
            list.iter().map(|x| x.as_u64().filter(|n| *n <= u32::MAX as u64).map(|n| n as u32).ok_or_else(|| bad(format!("{key} must hold non-negative integers")))).collect::<Result<Vec<_>, _>>().map(Some)
        }
    }
}

fn pick_of(a: &Value) -> Result<Pick, CommandError> {
    Ok(Pick { mesh: mesh_opt(a, "mesh")?, vertices: vertex_list(a, "vertices")? })
}

fn joint_ref(doc: &Document, v: &Value, key: &str) -> Result<usize, CommandError> {
    if let Some(n) = v.as_u64() {
        return Ok(n as usize);
    }
    let name = v.as_str().ok_or_else(|| bad(format!("{key} must be a joint index or a joint name")))?;
    doc.skeleton.as_ref().and_then(|s| s.joints.iter().position(|j| j.name == name)).ok_or_else(|| bad(format!("no joint is named {name}")))
}

fn joint_arg(s: &Session, a: &Value, key: &str) -> Result<usize, CommandError> {
    let v = a.get(key).or_else(|| a.get("influence")).ok_or_else(|| bad(format!("{key} is required")))?;
    joint_ref(&s.doc, v, key)
}

fn point(a: &Value, key: &str, view: bool) -> Result<[f32; 3], CommandError> {
    let list = a.get(key).and_then(Value::as_array).ok_or_else(|| bad(format!("{key} must be an array of numbers")))?;
    let nums: Vec<f32> = list.iter().map(|x| x.as_f64().filter(|f| f.is_finite()).map(|f| f as f32).ok_or_else(|| bad(format!("{key} must hold numbers")))).collect::<Result<_, _>>()?;
    match (nums.len(), view) {
        (3, _) => Ok([nums[0], nums[1], nums[2]]),
        (2, true) => Ok([nums[0], nums[1], 0.0]),
        _ => Err(bad(format!("{key} must have {} numbers", if view { "2 (screen)" } else { "3" }))),
    }
}

fn pick_props() -> Value {
    json!({
        "mesh": {"type": "integer", "description": "Engine mesh index; every skinned mesh when absent and no vertices are given."},
        "vertices": {"type": "array", "description": "Vertex indices; the whole mesh when absent."},
        "respect_locks": {"type": "boolean", "description": "Default true. Locked joints keep their weights."}
    })
}

fn with_props(extra: Value, required: &[&str]) -> Value {
    let mut props = pick_props();
    if let (Some(into), Some(from)) = (props.as_object_mut(), extra.as_object()) {
        from.iter().for_each(|(k, v)| {
            into.insert(k.clone(), v.clone());
        });
    }
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn hammer_schema() -> Value {
    with_props(
        json!({
            "rings": {"type": "integer", "description": "1 to 8. Neighbour rings searched for donors, default 1."},
            "iterations": {"type": "integer", "description": "1 to 50, default 1. Passes after the first relax the selection toward its neighbours."}
        }),
        &["mesh", "vertices"],
    )
}

fn hammer(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let rings = num(a, "rings", 1.0, 8.0, Some(1.0))? as usize;
    let iterations = num(a, "iterations", 1.0, 50.0, Some(1.0))? as usize;
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Hammer Weights", |doc| frg_weights::hammer(doc, &pick, rings, iterations, respect))
}

fn move_schema() -> Value {
    with_props(
        json!({
            "source": {"description": "Joint index or name that gives up weight."},
            "targets": {"type": "array", "description": "Joint indices or names that receive it."},
            "amount": {"type": "number", "description": "0..1 fraction of the source weight moved, default 1."},
            "split": {"type": "string", "enum": ["proportional_to_existing_else_equal", "equal"]}
        }),
        &["source", "targets"],
    )
}

fn move_weights(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let source = joint_ref(&s.doc, a.get("source").ok_or_else(|| bad("source is required"))?, "source")?;
    let list = a.get("targets").and_then(Value::as_array).ok_or_else(|| bad("targets must be an array"))?;
    let targets: Vec<usize> = list.iter().map(|v| joint_ref(&s.doc, v, "targets")).collect::<Result<_, _>>()?;
    let amount = num(a, "amount", 0.0, 1.0, Some(1.0))?;
    let split = match a.get("split") {
        None | Some(Value::Null) => Split::Proportional,
        Some(v) => v.as_str().and_then(Split::parse).ok_or_else(|| bad("split must be proportional_to_existing_else_equal or equal"))?,
    };
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Move Weights", |doc| frg_weights::move_weights(doc, &pick, source, &targets, amount, split, respect))
}

fn source_meshes_schema() -> Value {
    json!({"type": "object", "properties": {"file": {"type": "string", "description": "Absolute path of the model file to list."}}, "required": ["file"], "additionalProperties": false})
}

fn source_meshes(_s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "file", None)?;
    if !std::path::Path::new(&path).is_file() {
        return Err(CommandError::new("not_found", format!("{path} is not a file on disk")));
    }
    let doc = frg_io::import_file(&path).map_err(|e| CommandError::new("import_failed", format!("{path} could not be read: {e}")))?;
    let meshes: Vec<Value> = doc.meshes.iter().enumerate().map(|(i, m)| json!({"index": i, "name": m.name, "vertices": m.vertex_count(), "skinned": m.skinned()})).collect();
    Ok(json!({"meshes": meshes}))
}

fn copy_schema() -> Value {
    with_props(json!({}), &["mesh"])
}

fn copy(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    let pick = pick_of(a)?;
    let clip = frg_weights::copy(&s.doc, &pick).map_err(conv)?;
    let rows = clip.rows.len();
    let mesh = clip.mesh;
    s.weight_clip = Some(clip);
    let mut out = summary_of(s);
    out["weights"] = json!({"changed": 0, "skipped": 0, "locks": s.doc.skin_locks});
    out["rows"] = json!(rows);
    out["mesh"] = json!(mesh);
    Ok(out)
}

fn paste_schema() -> Value {
    with_props(
        json!({
            "mode": {"type": "string", "enum": ["single_to_all", "by_index", "by_position"], "description": "Default single_to_all. by_index pastes each copied vertex's row onto the vertex with the same number; by_position onto the nearest vertex within the tolerance."},
            "row": {"type": "integer", "description": "single_to_all: which copied row, default 0."},
            "position_tolerance": {"type": "number", "description": "by_position: fraction of the target bounding box diagonal, default 0.001."},
            "missing_influence": {"type": "string", "enum": ["error", "drop_renormalize", "fold"], "description": "What to do when a copied joint is not in the skeleton. Default error."}
        }),
        &["mesh"],
    )
}

fn paste(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let mode = match a.get("mode") {
        None | Some(Value::Null) => PasteMode::SingleToAll,
        Some(v) => v.as_str().and_then(PasteMode::parse).ok_or_else(|| bad("mode must be single_to_all, by_index or by_position"))?,
    };
    let missing = match a.get("missing_influence") {
        None | Some(Value::Null) => Missing::Error,
        Some(v) => v.as_str().and_then(Missing::parse).ok_or_else(|| bad("missing_influence must be error, drop_renormalize or fold"))?,
    };
    let row = match a.get("row") {
        None | Some(Value::Null) => 0,
        Some(_) => uint(a, "row")?,
    };
    let opts = PasteOpts { mode, row, tolerance: num(a, "position_tolerance", 0.0, 1.0, Some(0.001))?, missing, respect_locks: flag(a, "respect_locks", true)? };
    let clip = s.weight_clip.clone().ok_or_else(|| CommandError::new("empty_buffer", "copy some weights first"))?;
    run(s, "Paste Weights", |doc| frg_weights::paste(doc, &clip, &pick, &opts))
}

fn transfer_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "source_mesh": {"type": "integer", "description": "Mesh index in the open document, or in source_file."},
            "target_mesh": {"type": "integer", "description": "Mesh index in the open document that receives the weights."},
            "source_file": {"type": "string", "description": "Absolute path of another file whose skin is the source."},
            "surface_association": {"type": "string", "enum": ["closest_point", "ray_cast", "closest_vertex", "uv_space"]},
            "max_distance": {"type": "number", "description": "Metres. Default 0.05 times the target bounding box diagonal."},
            "max_normal_angle": {"type": "number", "description": "Degrees, default 35."},
            "flip_normals_pass": {"type": "boolean"},
            "inpaint": {"type": "boolean", "description": "Default true. Fills unmatched vertices from the matched ones."},
            "inpaint_mode": {"type": "string", "enum": ["harmonic", "paper"], "description": "Default harmonic: each connected piece is solved on its own with non-negative cotangent weights, so filled weights stay between the matched ones, and a piece without any match takes one shared row. paper is the earlier bi-Laplacian solve, kept for comparison."},
            "uv_islands": {"type": "boolean", "description": "Default true. With uv_space: pair each target UV island with one source island, then let the 3D distance decide among overlapped candidates. False takes the nearest in 3D among all triangles that contain the UV."},
            "smooth_iterations": {"type": "integer", "description": "0..20, default 3, on unmatched vertices only."},
            "influence_association": {"type": "array", "description": "Passes in order: name, hierarchy, closest_joint, closest_bone. Default name, hierarchy, closest_joint."},
            "per_component": {"type": "boolean", "description": "Default true."},
            "align": {"type": "string", "enum": ["auto", "none", "fit", "joints"], "description": "How the source is placed on the target first. joints fits a similarity (scale, rotation, offset) through the joints that share a name; fit scales to the target height and feet; auto (default) uses joints when the two do not already coincide and the skeletons share names, else fit when heights differ by more than half."},
            "vertices": {"type": "array", "description": "Only these target vertices are written."},
            "nomatch_vertices": {"type": "array", "description": "Target vertices forced to be inpainted."},
            "list_unmatched": {"type": "boolean", "description": "Also return the target vertices that did not match."},
            "respect_locks": {"type": "boolean"}
        },
        "required": ["source_mesh", "target_mesh"],
        "additionalProperties": false
    })
}

fn transfer(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    let association = match a.get("surface_association") {
        None | Some(Value::Null) => Assoc::ClosestPoint,
        Some(v) => v.as_str().and_then(Assoc::parse).ok_or_else(|| bad("surface_association must be closest_point, ray_cast, closest_vertex or uv_space"))?,
    };
    let passes: Vec<Pass> = match a.get("influence_association") {
        None | Some(Value::Null) => vec![Pass::Name, Pass::Hierarchy, Pass::ClosestJoint],
        Some(v) => v.as_array().ok_or_else(|| bad("influence_association must be an array"))?.iter().map(|x| x.as_str().and_then(Pass::parse).ok_or_else(|| bad("influence_association holds name, hierarchy, closest_joint or closest_bone"))).collect::<Result<_, _>>()?,
    };
    let align = match a.get("align") {
        None | Some(Value::Null) => Align::Auto,
        Some(v) => v.as_str().and_then(Align::parse).ok_or_else(|| bad("align must be auto, none, fit or joints"))?,
    };
    let max_distance = match a.get("max_distance") {
        None | Some(Value::Null) => None,
        Some(_) => Some(num(a, "max_distance", 1e-9, 1e6, None)?),
    };
    let opts = TransferOptions {
        source_mesh: uint(a, "source_mesh")?,
        target_mesh: uint(a, "target_mesh")?,
        association,
        max_distance,
        distance_fraction: 0.05,
        max_normal_angle: num(a, "max_normal_angle", 1.0, 180.0, Some(35.0))?,
        flip_normals_pass: flag(a, "flip_normals_pass", false)?,
        inpaint: flag(a, "inpaint", true)?,
        inpaint_mode: match a.get("inpaint_mode") {
            None | Some(Value::Null) => InpaintMode::Harmonic,
            Some(v) => v.as_str().and_then(InpaintMode::parse).ok_or_else(|| bad("inpaint_mode must be harmonic or paper"))?,
        },
        uv_islands: flag(a, "uv_islands", true)?,
        smooth_iterations: num(a, "smooth_iterations", 0.0, 20.0, Some(3.0))? as usize,
        passes,
        per_component: flag(a, "per_component", true)?,
        respect_locks: flag(a, "respect_locks", true)?,
        align,
        vertices: vertex_list(a, "vertices")?,
        nomatch: vertex_list(a, "nomatch_vertices")?.unwrap_or_default(),
    };
    let (source, same) = match a.get("source_file") {
        None | Some(Value::Null) => (s.doc.clone(), true),
        Some(_) => {
            let path = args::file_path(a, "source_file", None)?;
            if !std::path::Path::new(&path).exists() {
                return Err(CommandError::new("not_found", format!("{path} does not exist")));
            }
            (frg_io::import_file(&path).map_err(|e| CommandError::new("import_failed", e))?, false)
        }
    };
    let mut doc = s.doc.clone();
    let (stats, report) = frg_weights::stack::with_active(&mut doc, |d| frg_weights::transfer(d, &source, same, &opts)).map_err(conv)?;
    let shown = stats_json(&doc, &stats);
    if stats.changed > 0 {
        doc.dirty = true;
        s.replace("Transfer Weights", doc);
    }
    let mut out = summary_of(s);
    out["weights"] = shown;
    out["matched_fraction"] = json!(report.matched_fraction);
    out["matched"] = json!(report.matched);
    out["vertices"] = json!(report.vertices);
    out["inpainted"] = json!(report.inpainted);
    out["fallback"] = json!(report.fallback);
    out["components"] = json!(report.components);
    out["orphan_components"] = json!(report.orphan_components);
    out["min_before_clamp"] = json!(report.min_before_clamp);
    out["max_distance"] = json!(report.max_distance);
    out["aligned"] = json!(report.aligned);
    out["aligned_scale"] = json!(report.aligned_scale);
    out["unmapped"] = json!(report.unmapped);
    out["warnings"] = json!(report.warnings);
    out["inpaint_mode"] = json!(report.inpaint_mode);
    out["low_confidence_components"] = json!(report.low_confidence);
    out["component_report"] = json!(report.components_detail.iter().take(40).map(|c| json!({"vertices": c.vertices, "matched": c.matched, "unknown": c.unknown, "min_before_clamp": c.min_before_clamp, "rigid": c.rigid})).collect::<Vec<_>>());
    if let Some(uv) = &report.uv {
        out["uv"] = json!({"source_islands": uv.source_islands, "target_islands": uv.target_islands, "paired": uv.paired, "mirrored_islands": uv.mirrored_islands, "overlapped_islands": uv.overlapped_islands, "target_mirrored_islands": uv.target_mirrored_islands, "ambiguous": uv.ambiguous, "unmatched": uv.unmatched, "rejected_far": uv.rejected_far, "overlap_decided": uv.overlap_decided});
    }
    out["influence_map"] = json!(report.map.iter().map(|m| json!({"source": m.source, "target": m.target, "pass": m.pass})).collect::<Vec<_>>());
    if flag(a, "list_unmatched", false)? {
        out["unmatched_vertices"] = json!(report.unmatched_vertices);
    }
    Ok(out)
}

fn gradient_schema() -> Value {
    with_props(
        json!({
            "joint": {"description": "Joint index or name that is painted."},
            "point_a": {"type": "array", "description": "Start: 3 numbers in object space, or 2 in screen space (with view)."},
            "point_b": {"type": "array", "description": "End, same space as point_a."},
            "type": {"type": "string", "enum": ["linear", "radial"]},
            "value": {"type": "number", "description": "0..1 weight at point_a, default 1."},
            "strength": {"type": "number", "description": "0..1 mix with the existing weights, default 1."},
            "space": {"type": "string", "enum": ["screen", "object"]},
            "view": {"type": "array", "description": "16 numbers, column-major view-projection matrix; needed for screen space."}
        }),
        &["joint", "point_a", "point_b"],
    )
}

fn gradient(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let joint = joint_arg(s, a, "joint")?;
    let view = match a.get("view") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let list = v.as_array().filter(|l| l.len() == 16).ok_or_else(|| bad("view must hold 16 numbers"))?;
            let mut m = [0f32; 16];
            for (k, x) in list.iter().enumerate() {
                m[k] = x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| bad("view must hold numbers"))? as f32;
            }
            Some(m)
        }
    };
    match a.get("space").and_then(Value::as_str) {
        Some("screen") if view.is_none() => return Err(bad("screen space needs a view matrix")),
        Some("object") => {}
        Some("screen") | None => {}
        Some(_) => return Err(bad("space must be screen or object")),
    }
    let view = if a.get("space").and_then(Value::as_str) == Some("object") { None } else { view };
    let radial = match a.get("type").and_then(Value::as_str) {
        None | Some("linear") => false,
        Some("radial") => true,
        Some(_) => return Err(bad("type must be linear or radial")),
    };
    let g = Gradient {
        joint,
        a: point(a, "point_a", view.is_some())?,
        b: point(a, "point_b", view.is_some())?,
        radial,
        value: num(a, "value", 0.0, 1.0, Some(1.0))?,
        strength: num(a, "strength", 0.0, 1.0, Some(1.0))?,
        view,
    };
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Weight Gradient", |doc| frg_weights::gradient(doc, &pick, &g, respect))
}

fn invert_schema() -> Value {
    with_props(json!({"joint": {"description": "Joint index or name."}, "add_weights": {"type": "boolean", "description": "Also give weight 1 to vertices that had none."}}), &["joint"])
}

fn invert(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let joint = joint_arg(s, a, "joint")?;
    let add = flag(a, "add_weights", false)?;
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Invert Weights", |doc| frg_weights::invert(doc, &pick, joint, add, respect))
}

fn levels_schema() -> Value {
    with_props(json!({"joint": {"description": "Joint index or name."}, "offset": {"type": "number", "description": "-1..1, default 0."}, "gain": {"type": "number", "description": "0..16, default 1."}}), &["joint"])
}

fn levels(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let joint = joint_arg(s, a, "joint")?;
    let offset = num(a, "offset", -1.0, 1.0, Some(0.0))?;
    let gain = num(a, "gain", 0.0, 16.0, Some(1.0))?;
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Weight Levels", |doc| frg_weights::levels(doc, &pick, joint, offset, gain, respect))
}

fn quantize_schema() -> Value {
    with_props(json!({"joint": {"description": "Joint index or name; every joint when absent or \"all\"."}, "steps": {"type": "integer", "description": "2..100, default 5."}}), &[])
}

fn quantize(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let pick = pick_of(a)?;
    let joint = match a.get("joint").or_else(|| a.get("influence")) {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) if t == "all" => None,
        Some(v) => Some(joint_ref(&s.doc, v, "joint")?),
    };
    let steps = num(a, "steps", 2.0, 100.0, Some(5.0))? as usize;
    let respect = flag(a, "respect_locks", true)?;
    run(s, "Quantize Weights", |doc| frg_weights::quantize(doc, &pick, joint, steps, respect))
}

pub(crate) fn commands() -> Vec<Command> {
    let mut list = vec![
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
        Command { id: "weights.hammer", mcp: "weights_hammer", group: Group::Skin, label: "Hammer Weights", description: "Give the selected vertices the weights of their unselected neighbours (uniform average), filling larger selections from the border inward. Locked joints keep their weights; one undo step.", keys: &[], hints: WRITE, schema: hammer_schema, run: hammer },
        Command { id: "weights.move", mcp: "weights_move", group: Group::Skin, label: "Move Weights", description: "Move weight from one joint to one or more target joints on the chosen vertices, split in proportion to what the targets already hold or equally. Locked targets receive nothing; one undo step.", keys: &[], hints: WRITE, schema: move_schema, run: move_weights },
        Command { id: "weights.source_meshes", mcp: "weights_source_meshes", group: Group::Skin, label: "List Source Meshes", description: "The meshes of a model file on disk (index, name, vertices, skinned), in the order weights.transfer uses for source_mesh. The file is read, not opened.", keys: &[], hints: READ, schema: source_meshes_schema, run: source_meshes },
        Command { id: "weights.copy",mcp: "weights_copy", group: Group::Skin, label: "Copy Weights", description: "Store the weights of the chosen vertices (with their positions) in the engine session for a later paste. Changes nothing in the document.", keys: &[], hints: READ, schema: copy_schema, run: copy },
        Command { id: "weights.paste", mcp: "weights_paste", group: Group::Skin, label: "Paste Weights", description: "Paste the copied weights onto vertices: one row to all, by vertex number, or onto the nearest vertex by position. A copied joint missing from the skeleton is an error unless told to drop or fold it. One undo step.", keys: &[], hints: WRITE, schema: paste_schema, run: paste },
        Command { id: "weights.transfer", mcp: "weights_transfer", group: Group::Skin, label: "Transfer Weights", description: "Transfer skin weights from a source mesh (this document or another file) to a target mesh by closest point, then inpaint what did not match with a cotangent Laplacian solve per connected component. Influences match by name, hierarchy, then closest joint. Reports the matched fraction and the influence map; one undo step.", keys: &[], hints: WRITE, schema: transfer_schema, run: transfer },
        Command { id: "weights.gradient", mcp: "weights_gradient", group: Group::Skin, label: "Weight Gradient", description: "Apply a linear or radial weight gradient for one joint between two points, mixed with the existing weights by strength. Locked joints are untouched; one undo step.", keys: &[], hints: WRITE, schema: gradient_schema, run: gradient },
        Command { id: "weights.invert", mcp: "weights_invert", group: Group::Skin, label: "Invert Weights", description: "Replace one joint's weight by one minus the weight on the chosen vertices; the other joints rescale so every row still sums to one. One undo step.", keys: &[], hints: WRITE, schema: invert_schema, run: invert },
        Command { id: "weights.levels", mcp: "weights_levels", group: Group::Skin, label: "Weight Levels", description: "Apply gain and offset to one joint's weights, clamped to 0..1, on the chosen vertices; other joints rescale to keep rows at one. One undo step.", keys: &[], hints: WRITE, schema: levels_schema, run: levels },
        Command { id: "weights.quantize", mcp: "weights_quantize", group: Group::Skin, label: "Quantize Weights", description: "Round one joint's weights (or every joint's) to a number of steps between 0 and 1. With every joint the rows are renormalised afterwards and the largest deviation from the steps is reported. One undo step.", keys: &[], hints: WRITE, schema: quantize_schema, run: quantize },
    ];
    list.extend(layers::commands());
    list.extend(files::commands());
    list
}

mod files;
mod layers;
