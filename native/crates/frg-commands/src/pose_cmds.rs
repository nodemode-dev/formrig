use std::collections::HashMap;
use std::time::Instant;

use frg_control::{Input, Over};
use glam::Quat;
use serde_json::{json, Value};

use crate::{Command, CommandError, Group, Session, READ};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn six(x: f32) -> Value {
    json!((x as f64 * 1e6).round() / 1e6)
}

fn mat(m: &glam::Mat4) -> Value {
    Value::Array(m.to_cols_array().iter().map(|x| six(*x)).collect())
}

fn nums(v: &Value, key: &str, n: usize) -> Result<Option<Vec<f32>>, CommandError> {
    let Some(x) = v.get(key).filter(|x| !x.is_null()) else { return Ok(None) };
    let list = x.as_array().filter(|l| l.len() == n).ok_or_else(|| bad(format!("{key} must be an array of {n} numbers")))?;
    list.iter().map(|f| f.as_f64().filter(|f| f.is_finite()).map(|f| f as f32).ok_or_else(|| bad(format!("{key} must hold numbers")))).collect::<Result<Vec<f32>, _>>().map(Some)
}

fn overrides(a: &Value) -> Result<HashMap<String, Over>, CommandError> {
    let mut out = HashMap::new();
    let Some(map) = a.get("controls").and_then(Value::as_object) else { return Ok(out) };
    for (name, v) in map {
        let mut o = Over::default();
        if let Some(t) = nums(v, "t", 3)? {
            o.t = Some([t[0], t[1], t[2]]);
        }
        if let Some(r) = nums(v, "r", 4)? {
            o.r = Some([r[0], r[1], r[2], r[3]]);
        }
        if let Some(attrs) = v.get("attrs").and_then(Value::as_object) {
            for (k, x) in attrs {
                match x {
                    Value::Number(n) => o.attrs.push((k.clone(), n.as_f64().unwrap_or(0.0) as f32)),
                    Value::Bool(b) => o.attrs.push((k.clone(), if *b { 1.0 } else { 0.0 })),
                    Value::String(s) if k == "space" => o.space = Some(s.clone()),
                    _ => {}
                }
            }
        }
        out.insert(name.clone(), o);
    }
    Ok(out)
}

fn solve_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "controls": {"type": "object", "description": "Control name to {t, r, attrs} overriding the stored values for this call only."},
            "clip": {"type": "integer", "description": "Clip index sampled as the base pose."},
            "time": {"type": "number", "description": "Seconds into the clip."},
            "joints": {"type": "object", "description": "Joint index to {r: [x, y, z, w]}: a direct local rotation applied after the control rig."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn solve(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let started = Instant::now();
    let doc = &s.doc;
    let over = overrides(a)?;
    let clip = match a.get("clip").and_then(Value::as_u64) {
        Some(i) => {
            let c = doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?;
            Some((c, a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32))
        }
        None => None,
    };
    let mut joints: Vec<(usize, Quat)> = Vec::new();
    if let Some(map) = a.get("joints").and_then(Value::as_object) {
        for (k, v) in map {
            let i: usize = k.parse().map_err(|_| bad(format!("joint key {k} is not an index")))?;
            let r = nums(v, "r", 4)?.ok_or_else(|| bad("a joint override needs r"))?;
            joints.push((i, frg_control::quat_of([r[0], r[1], r[2], r[3]])));
        }
    }
    let rig = frg_control::load(doc);
    let solved = frg_control::solve(doc, rig.as_ref(), &Input { over: &over, clip, joints: &joints }).map_err(|e| CommandError::new("pose_failed", e))?;
    let mut locals = solved.locals.clone();
    let morphs = frg_drive::apply(doc, &mut locals);
    let worlds = frg_control::world_from_locals(&solved.pose, &solved.nodes, &locals);
    let joint_list: Vec<Value> = locals.iter().zip(&worlds).enumerate().map(|(i, (l, w))| json!({"index": i, "local": mat(l), "world": mat(w)})).collect();
    let morph_list: Vec<Value> = morphs.iter().enumerate().filter(|(_, w)| !w.is_empty()).map(|(i, w)| json!({"mesh": i, "weights": w.iter().map(|x| six(*x)).collect::<Vec<_>>()})).collect();
    let control_list: Vec<Value> = solved.controls.iter().map(|c| json!({"name": c.name, "world": mat(&c.world), "frame": mat(&c.frame)})).collect();
    Ok(json!({"joints": joint_list, "morphs": morph_list, "controls": control_list, "seconds": started.elapsed().as_secs_f64()}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![Command {
        id: "pose.solve",
        mcp: "pose_solve",
        group: Group::Control,
        label: "Solve Pose",
        description: "Evaluate the live pose: sample a clip, solve the control rig with stored values and optional per-call overrides, apply direct joint rotations, then the drivers. Returns local and world matrices per joint (node-local for the viewer bones), morph weights per mesh and the world matrix and zero-pose frame of every control. Read only; the window calls it every animation frame while dragging.",
        keys: &[],
        hints: READ,
        schema: solve_schema,
        run: solve,
    }]
}
