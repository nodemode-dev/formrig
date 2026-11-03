use std::collections::HashMap;

use frg_control::{Input, Over};
use glam::Quat;
use serde_json::{json, Value};

use crate::{Command, CommandError, Group, Session, READ};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn b64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

fn u32s(v: &[u32]) -> String {
    b64(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())
}

fn f32s(v: &[f32]) -> String {
    b64(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())
}

fn grid(v: &[[f32; 3]]) -> String {
    b64(&v.iter().flat_map(|p| p.iter().flat_map(|x| x.to_le_bytes())).collect::<Vec<u8>>())
}

fn mesh_arg(s: &Session, a: &Value) -> Result<usize, CommandError> {
    let i = a.get("mesh").and_then(Value::as_u64).ok_or_else(|| bad("mesh must be a mesh index"))? as usize;
    let mesh = s.doc.meshes.get(i).ok_or_else(|| CommandError::new("bad_index", format!("there is no mesh {i}")))?;
    if !mesh.skinned() {
        return Err(CommandError::new("not_skinned", format!("mesh {i} carries no skin weights; bind first")));
    }
    Ok(i)
}

fn settings(a: &Value) -> Result<(usize, f32), CommandError> {
    let iterations = match a.get("iterations").filter(|v| !v.is_null()) {
        None => 10,
        Some(v) => v.as_u64().ok_or_else(|| bad("iterations must be between 1 and 60"))?,
    };
    if !(1..=60).contains(&iterations) {
        return Err(bad("iterations must be between 1 and 60"));
    }
    let step = match a.get("step").filter(|v| !v.is_null()) {
        None => 0.5,
        Some(v) => v.as_f64().ok_or_else(|| bad("step must be above 0 and at most 1"))?,
    };
    if !(step > 0.0 && step <= 1.0) {
        return Err(bad("step must be above 0 and at most 1"));
    }
    Ok((iterations as usize, step as f32))
}

fn pack_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mesh": {"type": "integer", "description": "Mesh index."},
            "iterations": {"type": "integer", "description": "Smoothing iterations, default 10."},
            "step": {"type": "number", "description": "Smoothing step above 0 and at most 1, default 0.5."}
        },
        "required": ["mesh"],
        "additionalProperties": false
    })
}

fn pack(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = mesh_arg(s, a)?;
    let (iterations, step) = settings(a)?;
    let mesh = &s.doc.meshes[mi];
    let joints = frg_drive::Skel::new(&s.doc).map_or(usize::MAX, |k| k.len());
    let p = frg_drive::preview::pack(mesh, joints, iterations, step);
    Ok(json!({
        "mesh": mi,
        "vertices": mesh.positions.len(),
        "welds": p.welds,
        "iterations": iterations,
        "step": step,
        "encoding": "base64 little endian; u32 for rep, nbr_off, nbr, tri_off, tri; f32 for smoothed, delta, normal, omega; tri_off and tri are empty",
        "rep": u32s(&p.rep),
        "nbr_off": u32s(&p.nbr_off),
        "nbr": u32s(&p.nbr),
        "tri_off": u32s(&[]),
        "tri": u32s(&[]),
        "smoothed": f32s(&p.smoothed),
        "delta": f32s(&p.delta),
        "normal": f32s(&p.normal),
        "omega_keep": p.keep,
        "omega_rows": p.rows,
        "omega": f32s(&p.omega),
    }))
}

fn evaluate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mesh": {"type": "integer", "description": "Mesh index."},
            "method": {"type": "string", "enum": ["lbs", "dqs", "blended", "delta_mush"]},
            "iterations": {"type": "integer", "description": "Delta mush smoothing iterations, default 10."},
            "step": {"type": "number", "description": "Delta mush smoothing step, default 0.5."},
            "clip": {"type": "integer", "description": "Clip index sampled as the base pose."},
            "time": {"type": "number", "description": "Seconds into the clip."},
            "joints": {"type": "object", "description": "Joint index to {r: [x, y, z, w]}: a direct local rotation applied after the control rig."},
            "compare": {"type": "boolean", "description": "With delta_mush, also report the largest distance to the bake routine, which keeps every bone of a vertex."},
            "morph_weights": {"type": "array", "items": {"type": "number"}, "description": "One weight for each morph target of the mesh, used instead of the weights the clip and drivers give. Morph targets move the vertices before skinning."}
        },
        "required": ["mesh", "method"],
        "additionalProperties": false
    })
}

fn rotations(a: &Value) -> Result<Vec<(usize, Quat)>, CommandError> {
    let mut out = Vec::new();
    let Some(map) = a.get("joints").and_then(Value::as_object) else { return Ok(out) };
    for (k, v) in map {
        let i: usize = k.parse().map_err(|_| bad(format!("joint key {k} is not an index")))?;
        let r = v.get("r").and_then(Value::as_array).filter(|l| l.len() == 4).ok_or_else(|| bad("a joint override needs r with four numbers"))?;
        let q: Vec<f32> = r.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect();
        out.push((i, frg_control::quat_of([q[0], q[1], q[2], q[3]])));
    }
    Ok(out)
}

fn evaluate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = mesh_arg(s, a)?;
    let method = a.get("method").and_then(Value::as_str).ok_or_else(|| bad("method is required"))?;
    let (iterations, step) = settings(a)?;
    let doc = &s.doc;
    let clip = match a.get("clip").and_then(Value::as_u64) {
        Some(i) => {
            let c = doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?;
            Some((c, a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32))
        }
        None => None,
    };
    let joints = rotations(a)?;
    let over: HashMap<String, Over> = HashMap::new();
    let rig = frg_control::load(doc);
    let solved = frg_control::solve(doc, rig.as_ref(), &Input { over: &over, clip, joints: &joints }).map_err(|e| CommandError::new("pose_failed", e))?;
    let mut locals = solved.locals.clone();
    let morphs = frg_drive::apply(doc, &mut locals);
    let mut weights = morphs.get(mi).cloned().unwrap_or_default();
    if let Some(list) = a.get("morph_weights").filter(|v| !v.is_null()) {
        let count = doc.meshes[mi].morphs.len();
        let given: Vec<f32> = list.as_array().filter(|l| l.len() == count && l.iter().all(Value::is_number)).map(|l| l.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()).ok_or_else(|| bad(format!("morph_weights needs {count} numbers, one for each morph target of mesh {mi}")))?;
        weights = given;
    }
    let compare = a.get("compare").and_then(Value::as_bool).unwrap_or(false);
    let req = frg_drive::preview::Request { mesh: mi, method, iterations, step, compare };
    let out = frg_drive::preview::evaluate(doc, &locals, &weights, &req).map_err(|e| CommandError::new("evaluate_failed", e))?;
    Ok(json!({
        "mesh": mi,
        "method": method,
        "vertices": out.positions.len(),
        "encoding": "base64 little endian f32, three per vertex",
        "positions": grid(&out.positions),
        "normals": grid(&out.normals),
        "engine_diff": out.engine_diff,
        "morph_count": weights.iter().filter(|w| **w != 0.0).count(),
        "pivot_near_ties": out.near_ties.len(),
        "pivot_near_tie_vertices": u32s(&out.near_ties),
    }))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "deform.preview_pack",
            mcp: "deform_preview_pack",
            group: Group::Drive,
            label: "Deform Preview Pack",
            description: "Return what the window needs to preview delta mush on the graphics card: the welded vertex map, neighbour lists, rest-smoothed positions, the rest detail of every vertex, and for each welded vertex the smoothing matrices of its strongest bones (omega, 11 numbers per bone: bone index and 10 matrix numbers), built by the same routine as the bake. Arrays are base64 little endian. Read only.",
            keys: &[],
            hints: READ,
            schema: pack_schema,
            run: pack,
        },
        Command {
            id: "deform.evaluate",
            mcp: "deform_evaluate",
            group: Group::Drive,
            label: "Evaluate Deformation",
            description: "Pose the model as pose.solve does and return the posed positions and normals of one mesh by linear blend, dual quaternion or delta mush, for checking the window preview against the engine. Arrays are base64 little endian f32. Read only.",
            keys: &[],
            hints: READ,
            schema: evaluate_schema,
            run: evaluate,
        },
    ]
}
