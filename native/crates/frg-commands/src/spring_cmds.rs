use std::collections::HashMap;

use frg_control::{Input, Over};
use frg_core::{Clip, Document};
use frg_spring::{Opts, Overrides, SetChain, Shape};
use glam::Mat4;
use serde_json::{json, Value};

use crate::{follow, no_args, Command, CommandError, Group, Session, READ, SET, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn failed(m: String) -> CommandError {
    CommandError::new("spring_failed", m)
}

fn six(x: f32) -> Value {
    json!((x as f64 * 1e6).round() / 1e6)
}

fn text<'a>(a: &'a Value, key: &str) -> Option<&'a str> {
    a.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn number(a: &Value, key: &str, lo: f64, hi: f64) -> Result<Option<f64>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let x = v.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi).ok_or_else(|| bad(format!("{key} must be a number between {lo} and {hi}")))?;
            Ok(Some(x))
        }
    }
}

fn tuning(a: &Value) -> Result<Overrides, CommandError> {
    let gravity_dir = match a.get("gravityDir") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let list: Vec<f64> = v.as_array().map(|l| l.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
            if list.len() != 3 || v.as_array().is_none_or(|l| l.len() != 3) {
                return Err(bad("gravityDir must be an array of 3 numbers"));
            }
            Some([list[0], list[1], list[2]])
        }
    };
    Ok(Overrides {
        stiffness: number(a, "stiffness", 0.0, 1000.0)?,
        drag_force: number(a, "dragForce", 0.0, 1.0)?,
        gravity_power: number(a, "gravityPower", -1000.0, 1000.0)?,
        gravity_dir,
        hit_radius: number(a, "hitRadius", 0.0, 100.0)?,
    })
}

fn tuning_properties() -> Value {
    json!({
        "stiffness": {"type": "number", "description": "Force returning the joint to its rest direction, in metres per second. 0 or more."},
        "dragForce": {"type": "number", "description": "Deceleration, 0 to 1."},
        "gravityPower": {"type": "number", "description": "Gravity strength, in metres per second."},
        "gravityDir": {"type": "array", "items": {"type": "number"}, "description": "Gravity direction, 3 numbers, default [0, -1, 0]."},
        "hitRadius": {"type": "number", "description": "Radius of the joint sphere that hits colliders, in metres."}
    })
}

fn schema_with(extra: Value, required: &[&str]) -> Value {
    let mut props = tuning_properties();
    if let (Some(p), Some(e)) = (props.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            p.insert(k.clone(), v.clone());
        }
    }
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn mutate(s: &mut Session, label: &str, f: impl FnOnce(&mut Document) -> Result<Value, String>) -> Result<Value, CommandError> {
    let mut doc = s.doc.clone();
    let mut out = f(&mut doc).map_err(failed)?;
    follow::layers(&s.doc, &mut doc);
    s.replace(label, doc);
    out["epoch"] = json!(s.epoch);
    Ok(out)
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let mut out = frg_spring::state(&s.doc);
    out["simulating"] = json!(s.spring.active());
    out["steps"] = json!(s.spring.steps());
    Ok(out)
}

fn chain_add_schema() -> Value {
    schema_with(
        json!({
            "root": {"type": "string", "description": "Joint where the chain starts (it is the first spring joint)."},
            "tip": {"type": "string", "description": "Last joint of the chain, a descendant of root. Default the end of the deepest branch."},
            "name": {"type": "string", "description": "Chain name. Default <root>_chain."}
        }),
        &["root"],
    )
}

fn chain_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let root = text(a, "root").ok_or_else(|| bad("root must be a joint name"))?;
    let tune = tuning(a)?;
    mutate(s, "Add spring chain", |doc| frg_spring::add_chain(doc, root, text(a, "tip"), text(a, "name"), &tune))
}

fn from_part_schema() -> Value {
    schema_with(
        json!({
            "mesh": {"type": "integer", "description": "Mesh index."},
            "component": {"type": "integer", "description": "Component index as skin.parts numbers them. Optional when the mesh is one piece."},
            "joints": {"type": "integer", "description": "Joints created along the part, 2 to 48. The last one only follows its parent."},
            "name": {"type": "string", "description": "Chain name and joint name prefix. Default spring_<n>."},
            "parent": {"type": "string", "description": "Joint the chain hangs from. Default the joint that already carries most of the part's weight, else the nearest one."}
        }),
        &["mesh", "joints"],
    )
}

fn from_part(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mesh = a.get("mesh").and_then(Value::as_u64).ok_or_else(|| bad("mesh must be a mesh index"))? as usize;
    let joints = a.get("joints").and_then(Value::as_u64).ok_or_else(|| bad("joints must be a count"))? as usize;
    let component = a.get("component").and_then(Value::as_u64).map(|c| c as usize);
    let tune = tuning(a)?;
    let opts = Opts { mesh, component, joints, name: text(a, "name"), parent: text(a, "parent"), tune };
    mutate(s, "Spring chain from part", |doc| frg_spring::from_part(doc, &opts))
}

fn chain_set_schema() -> Value {
    schema_with(
        json!({
            "name": {"type": "string", "description": "Chain to change."},
            "newName": {"type": "string"},
            "joint": {"type": "string", "description": "Change only this joint of the chain. Default every joint."},
            "center": {"type": ["string", "null"], "description": "Center space joint, the first joint of the chain or an ancestor of it. null clears it."},
            "colliderGroups": {"type": "array", "items": {"type": "string"}, "description": "Collider groups this chain collides with."}
        }),
        &["name"],
    )
}

fn chain_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a chain name"))?;
    let tune = tuning(a)?;
    let center = match a.get("center") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(c)) if c.is_empty() => Some(None),
        Some(Value::String(c)) => Some(Some(c.as_str())),
        Some(_) => return Err(bad("center must be a joint name or null")),
    };
    let groups = match a.get("colliderGroups") {
        None => None,
        Some(v) => Some(v.as_array().ok_or_else(|| bad("colliderGroups must be an array of names"))?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<String>>()),
    };
    let set = SetChain { name, new_name: text(a, "newName"), joint: text(a, "joint"), tune, center, groups };
    mutate(s, "Spring chain settings", |doc| frg_spring::set_chain(doc, &set))
}

fn chain_remove_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "keepJoints": {"type": "boolean", "description": "Keep the joints a part chain created. Default false: they are removed and their weights go to the joint they hung from."}
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn chain_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a chain name"))?;
    let keep = a.get("keepJoints").and_then(Value::as_bool).unwrap_or(false);
    mutate(s, "Remove spring chain", |doc| frg_spring::remove_chain(doc, name, keep))
}

fn collider_add_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": "string", "description": "Joint the collider follows."},
            "shape": {"type": "object", "description": "{\"sphere\": {\"offset\": [x, y, z], \"radius\": r}} or {\"capsule\": {\"offset\": [x, y, z], \"tail\": [x, y, z], \"radius\": r}}, offsets in the joint's local space, radius in metres."},
            "name": {"type": "string"},
            "group": {"type": "string", "description": "Collider group to join. Default manual, created and added to every chain when missing."}
        },
        "required": ["joint", "shape"],
        "additionalProperties": false
    })
}

fn collider_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = text(a, "joint").ok_or_else(|| bad("joint must be a joint name"))?;
    let shape: Shape = serde_json::from_value(a.get("shape").cloned().unwrap_or(Value::Null)).map_err(|e| bad(format!("shape is not a sphere or capsule: {e}")))?;
    mutate(s, "Add collider", |doc| frg_spring::add_collider(doc, joint, shape, text(a, "name"), text(a, "group")))
}

fn collider_remove_schema() -> Value {
    json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"], "additionalProperties": false})
}

fn collider_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a collider name"))?;
    mutate(s, "Remove collider", |doc| frg_spring::remove_collider(doc, name))
}

fn auto_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"attach": {"type": "boolean", "description": "Add the new auto groups to every chain. Default true."}},
        "required": [],
        "additionalProperties": false
    })
}

fn auto(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let attach = a.get("attach").and_then(Value::as_bool).unwrap_or(true);
    mutate(s, "Auto colliders", |doc| frg_spring::auto_colliders(doc, attach))
}

fn reset(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    s.spring.reset();
    Ok(json!({"reset": true}))
}

fn step_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "dt": {"type": "number", "description": "Seconds since the last step, default 1/60. Clamped to 0.05."},
            "locals": {"type": "array", "description": "The pose after clip, controls and drivers: one local matrix per skeleton joint, 16 numbers each column major, as an array of arrays or one flat array."},
            "clip": {"type": "integer", "description": "Without locals: clip sampled as the base pose."},
            "time": {"type": "number", "description": "Seconds into the clip."},
            "reset": {"type": "boolean", "description": "Forget the simulation state first, for a scrub or a jump."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn pose_of(doc: &Document, a: &Value) -> Result<Vec<Mat4>, CommandError> {
    let count = doc.skeleton.as_ref().map_or(0, |k| k.joints.len());
    if let Some(list) = a.get("locals").filter(|l| !l.is_null()) {
        let items = list.as_array().ok_or_else(|| bad("locals must be an array"))?;
        let flat: Vec<f32> = if items.iter().all(Value::is_array) {
            let mut all = Vec::with_capacity(items.len() * 16);
            for m in items {
                let row = m.as_array().filter(|r| r.len() == 16).ok_or_else(|| bad("each local matrix needs 16 numbers"))?;
                all.extend(row.iter().map(|x| x.as_f64().unwrap_or(f64::NAN) as f32));
            }
            all
        } else {
            items.iter().map(|x| x.as_f64().unwrap_or(f64::NAN) as f32).collect()
        };
        if flat.len() != count * 16 || flat.iter().any(|x| !x.is_finite()) {
            return Err(bad(format!("locals must hold {count} finite matrices, one per skeleton joint")));
        }
        return Ok(flat.as_chunks::<16>().0.iter().map(Mat4::from_cols_array).collect());
    }
    let clip = match a.get("clip").and_then(Value::as_u64) {
        Some(i) => {
            let c = doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?;
            Some((c, a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32))
        }
        None => None,
    };
    solved_pose(doc, frg_control::load(doc).as_ref(), clip).map_err(|e| CommandError::new("pose_failed", e))
}

fn solved_pose(doc: &Document, rig: Option<&frg_control::Rig>, clip: Option<(&Clip, f32)>) -> Result<Vec<Mat4>, String> {
    let over: HashMap<String, Over> = HashMap::new();
    let solved = frg_control::solve(doc, rig, &Input { over: &over, clip, joints: &[] })?;
    let mut locals = solved.locals;
    frg_drive::apply(doc, &mut locals);
    Ok(locals)
}

fn bake_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "integer", "description": "Index of the clip to bake over, sampled with controls and drivers as the viewport plays it. Leave it out to bake a still rest hold of seconds length."},
            "name": {"type": "string", "description": "Name of the new clip. Default <clip name> springs, or Spring hold. Must not be the name of an existing clip."},
            "seconds": {"type": "number", "description": "Without clip: length of the rest hold, 0.1 to 600. Default 2."},
            "fps": {"type": "number", "description": "Without clip: frame rate of the hold, 1 to 240. Default 30. With clip the clip's own frame rate is used."},
            "warmup": {"type": "number", "description": "Seconds the springs run on the first frame's pose before the first key, so chains start settled, 0 to 30. Default 0: they start at rest as the viewport does after a reset."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn bake(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    if frg_spring::load(&s.doc).springs.is_empty() {
        return Err(failed("there are no spring chains to bake".into()));
    }
    let source = match a.get("clip").filter(|v| !v.is_null()) {
        Some(v) => {
            let i = v.as_u64().ok_or_else(|| bad("clip must be a clip index"))? as usize;
            Some((i, s.doc.clips.get(i).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?))
        }
        None => None,
    };
    let from = source.map(|(i, _)| i);
    let warmup = number(a, "warmup", 0.0, 30.0)?.unwrap_or(0.0) as f32;
    let (duration, fps) = match source {
        Some((_, c)) => (c.duration, if c.fps > 0.0 { c.fps } else { 30.0 }),
        None => (number(a, "seconds", 0.1, 600.0)?.unwrap_or(2.0) as f32, number(a, "fps", 1.0, 240.0)?.unwrap_or(30.0) as f32),
    };
    let name = match text(a, "name") {
        Some(n) => n.to_string(),
        None => source.map_or_else(|| "Spring hold".to_string(), |(_, c)| format!("{} springs", c.name)),
    };
    if s.doc.clips.iter().any(|c| c.name == name) {
        return Err(bad(format!("a clip named {name} already exists; give another name")));
    }
    let doc = &s.doc;
    let rig = frg_control::load(doc);
    let clip = source.map(|(_, c)| c);
    let done = frg_spring::bake(doc, &frg_spring::BakeOpts { duration, fps, warmup }, |t| solved_pose(doc, rig.as_ref(), clip.map(|c| (c, t)))).map_err(failed)?;
    let mut out = match clip {
        Some(c) => c.clone(),
        None => Clip { source: "spring bake".into(), fps, duration, ..Clip::default() },
    };
    out.name = name.clone();
    let joints: Vec<String> = done.tracks.iter().map(|t| t.joint.clone()).collect();
    out.tracks.retain(|t| !joints.contains(&t.joint));
    out.tracks.extend(done.tracks);
    out.scales.retain(|t| !joints.contains(&t.joint));
    let scale_tracks = done.scales.len();
    out.scales.extend(done.scales);
    if out.fps <= 0.0 {
        out.fps = fps;
    }
    let mut next = s.doc.clone();
    next.clips.push(out);
    next.dirty = true;
    let index = next.clips.len() - 1;
    s.replace("Bake Springs", next);
    Ok(json!({"baked": {"clip": index, "name": name, "from": from, "keys": done.keys, "fps": fps, "duration": duration, "warmup": warmup, "joints": joints, "scale_tracks": scale_tracks, "steps": done.steps}, "epoch": s.epoch}))
}

fn step(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let dt = number(a, "dt", 0.0, 1000.0)?.unwrap_or(1.0 / 60.0) as f32;
    let reset = a.get("reset").and_then(Value::as_bool).unwrap_or(false);
    if !s.doc.ext.contains_key(frg_spring::KEY) {
        return Ok(json!({"joints": [], "dt": dt, "steps": s.spring.steps()}));
    }
    let pose = pose_of(&s.doc, a)?;
    let Session { doc, spring, epoch, .. } = s;
    let driven = spring.step(doc, *epoch, &pose, dt, reset).map_err(failed)?;
    let names: Vec<&str> = doc.skeleton.as_ref().map(|k| k.joints.iter().map(|j| j.name.as_str()).collect()).unwrap_or_default();
    let joints: Vec<Value> = driven
        .iter()
        .map(|d| json!({"index": d.joint, "name": names.get(d.joint).copied().unwrap_or(""), "local": d.local.to_cols_array().iter().map(|x| six(*x)).collect::<Vec<_>>(), "angle": six(d.angle), "stretch": six(d.stretch)}))
        .collect();
    let grids: Vec<Value> = spring.sideways().iter().map(|(name, now, peak, passes)| json!({"grid": name, "sideways_max_percent": six(*now), "sideways_peak_percent": six(*peak), "passes": passes})).collect();
    Ok(json!({"joints": joints, "dt": dt, "steps": spring.steps(), "grids": grids}))
}

fn physbones(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    frg_spring::physbones(&s.doc).map_err(failed)
}

fn grid_add_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "chains": {"type": "array", "items": {"type": "string"}, "description": "Spring chain names in ring order. Equal levels of neighbouring chains are linked sideways."},
            "loop": {"type": "boolean", "description": "Also link the last chain to the first (a skirt). Default false."},
            "stiffness": {"type": "number", "description": "Sideways link stiffness, 0 to 1. Default 0.8."},
            "iterations": {"type": "integer", "description": "Solver passes per level, 1 to 16. Default 4."}
        },
        "required": ["name", "chains"],
        "additionalProperties": false
    })
}

fn grid_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a grid name"))?;
    let chains: Vec<String> = a.get("chains").and_then(Value::as_array).ok_or_else(|| bad("chains must be an array of chain names"))?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let closed = a.get("loop").and_then(Value::as_bool).unwrap_or(false);
    let stiffness = number(a, "stiffness", 0.0, 1.0)?.unwrap_or(0.8);
    let iterations = number(a, "iterations", 1.0, 16.0)?.unwrap_or(4.0) as u32;
    mutate(s, "Add spring grid", |doc| frg_spring::add_grid(doc, name, &chains, closed, stiffness, iterations))
}

fn grid_from_part_schema() -> Value {
    schema_with(
        json!({
            "mesh": {"type": "integer", "description": "Mesh index."},
            "component": {"type": "integer", "description": "Component index as skin.parts numbers them."},
            "columns": {"type": "integer", "description": "Chains around the part, 3 to 48. Default 12."},
            "rows": {"type": "integer", "description": "Segments down each chain, 2 to 24. Default 5."},
            "name": {"type": "string", "description": "Grid name and chain name prefix. Default skirt."},
            "parent": {"type": "string", "description": "Joint the chains hang from. Default the joint carrying most of the part's weight."},
            "loop": {"type": "boolean", "description": "Link the last column to the first. Default true."},
            "gridStiffness": {"type": "number", "description": "Sideways link stiffness, 0 to 1. Default 0.8."}
        }),
        &["mesh"],
    )
}

fn grid_from_part(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mesh = a.get("mesh").and_then(Value::as_u64).ok_or_else(|| bad("mesh must be a mesh index"))? as usize;
    let opts = frg_spring::GridOpts {
        mesh,
        component: a.get("component").and_then(Value::as_u64).map(|c| c as usize),
        columns: number(a, "columns", 3.0, 48.0)?.unwrap_or(12.0) as usize,
        rows: number(a, "rows", 2.0, 24.0)?.unwrap_or(5.0) as usize,
        name: text(a, "name"),
        parent: text(a, "parent"),
        closed: a.get("loop").and_then(Value::as_bool).unwrap_or(true),
        stiffness: number(a, "gridStiffness", 0.0, 1.0)?,
        tune: tuning(a)?,
    };
    mutate(s, "Spring grid from part", |doc| frg_spring::grid_from_part(doc, &opts))
}

fn grid_remove_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "keepChains": {"type": "boolean", "description": "Keep the chains and joints the grid made. Default false: they are removed and their weights go back to the parent joint."}
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn grid_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a grid name"))?;
    let keep = a.get("keepChains").and_then(Value::as_bool).unwrap_or(false);
    mutate(s, "Remove spring grid", |doc| frg_spring::remove_grid(doc, name, keep))
}

fn grid_fit_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "apply": {"type": "boolean", "description": "Write the fitted stiffness and dragForce onto the column chains. Default false: report only."},
            "seconds": {"type": "number", "description": "Length of the standard motion (sway, turn, hop). Default 4."}
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn grid_fit(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a grid name"))?;
    let apply = a.get("apply").and_then(Value::as_bool).unwrap_or(false);
    let seconds = number(a, "seconds", 1.0, 20.0)?.unwrap_or(4.0) as f32;
    if apply {
        return mutate(s, "Fit spring grid", |doc| frg_spring::fit_grid(doc, name, true, seconds));
    }
    let mut doc = s.doc.clone();
    frg_spring::fit_grid(&mut doc, name, false, seconds).map_err(failed)
}

fn jiggle_add_schema() -> Value {
    schema_with(
        json!({
            "joint": {"type": "string", "description": "Joint that jiggles (a chest, belly or cheek joint)."},
            "preset": {"type": "string", "enum": frg_spring::JIGGLE_PRESETS, "description": "breast, belly, cheek or custom: starting stiffness, drag, gravity and stretch limits. Default custom."},
            "name": {"type": "string"},
            "length": {"type": "number", "description": "Length in metres of the tail joint added when the joint has no child."},
            "direction": {"type": "array", "items": {"type": "number"}, "description": "Direction of that tail joint, default continuing the bone from its parent."},
            "maxStretch": {"type": "number", "description": "Longest stretch as a fraction of the bone length."},
            "maxSquish": {"type": "number", "description": "Largest squash as a fraction of the bone length, below 1."}
        }),
        &["joint"],
    )
}

fn jiggle_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = text(a, "joint").ok_or_else(|| bad("joint must be a joint name"))?;
    let direction = match a.get("direction") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let list: Vec<f32> = v.as_array().map(|l| l.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default();
            if list.len() != 3 || list.iter().any(|x| !x.is_finite()) {
                return Err(bad("direction must be 3 numbers"));
            }
            Some([list[0], list[1], list[2]])
        }
    };
    let opts = frg_spring::JiggleOpts {
        joint,
        preset: text(a, "preset").unwrap_or("custom"),
        name: text(a, "name"),
        length: number(a, "length", 0.001, 10.0)?.map(|x| x as f32),
        direction,
        max_stretch: number(a, "maxStretch", 0.0, 10.0)?,
        max_squish: number(a, "maxSquish", 0.0, 0.99)?,
        tune: tuning(a)?,
    };
    mutate(s, "Add jiggle chain", |doc| frg_spring::add_jiggle(doc, &opts))
}

fn jiggle_remove_schema() -> Value {
    json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"], "additionalProperties": false})
}

fn jiggle_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name").ok_or_else(|| bad("name must be a jiggle chain name"))?;
    mutate(s, "Remove jiggle chain", |doc| frg_spring::remove_jiggle(doc, name))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "spring.state",
            mcp: "spring_state",
            group: Group::Motion,
            label: "Spring State",
            description: "Read only. The spring chains, colliders and collider groups stored in the document (VRMC_springBone 1.0 shape with joint names), the chains with joint indices and the chains built from a part, and whether the document is valid.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
        Command {
            id: "spring.chain.add",
            mcp: "spring_chain_add",
            group: Group::Motion,
            label: "Add Spring Chain",
            description: "Makes a spring chain from existing joints: the root, then down the deepest branch or to the tip. The last joint only marks where the chain ends, so n joints give n-1 moving joints. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: chain_add_schema,
            run: chain_add,
        },
        Command {
            id: "spring.chain.from_part",
            mcp: "spring_chain_from_part",
            group: Group::Motion,
            label: "Spring Chain From Part",
            description: "Creates a joint chain along a mesh part such as a ponytail or a tail: the root end is the one nearest the joint that already holds the part, joints sit on the centre of the part at equal surface distance, the first hangs from that joint, and the part is bound to the chain by a gradient (rigid at the root, blended along the length, the tip on the last joint). Adds the spring. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: from_part_schema,
            run: from_part,
        },
        Command {
            id: "spring.chain.set",
            mcp: "spring_chain_set",
            group: Group::Motion,
            label: "Spring Chain Settings",
            description: "Changes a chain: stiffness, dragForce, gravityPower, gravityDir and hitRadius on every joint or on one, its center space joint, its collider groups or its name. Undoable.",
            keys: &[],
            hints: SET,
            schema: chain_set_schema,
            run: chain_set,
        },
        Command {
            id: "spring.chain.remove",
            mcp: "spring_chain_remove",
            group: Group::Motion,
            label: "Remove Spring Chain",
            description: "Removes a chain. A chain made from a part also loses the joints it created and gives their weights back to the joint it hung from, unless keepJoints is set. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: chain_remove_schema,
            run: chain_remove,
        },
        Command {
            id: "spring.grid.add",
            mcp: "spring_grid_add",
            group: Group::Motion,
            label: "Add Spring Grid",
            description: "Links existing spring chains sideways: at every level the joint tips of neighbouring chains keep their rest distance (position based distance constraints, solved level by level, optionally closing the ring for a skirt). The chains stay separate springs, so a VRM export writes one chain per column. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: grid_add_schema,
            run: grid_add,
        },
        Command {
            id: "spring.grid.from_part",
            mcp: "spring_grid_from_part",
            group: Group::Motion,
            label: "Spring Grid From Part",
            description: "Builds a skirt like grid on a mesh part: columns chains of rows plus one joints around its vertical axis, hung from the joint that carries the part, binds the part to them (two columns by two rows, four influences, rigid at the waist), adds one spring per column and the sideways grid. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: grid_from_part_schema,
            run: grid_from_part,
        },
        Command {
            id: "spring.grid.remove",
            mcp: "spring_grid_remove",
            group: Group::Motion,
            label: "Remove Spring Grid",
            description: "Removes a grid and, unless keepChains is set, the chains and joints that spring.grid.from_part made, giving their weights back to the parent joint. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: grid_remove_schema,
            run: grid_remove,
        },
        Command {
            id: "spring.grid.fit",
            mcp: "spring_grid_fit",
            group: Group::Motion,
            label: "Fit Spring Grid For VRM",
            description: "Runs a standard motion (sway, turn, hop) on the grid, then finds the stiffness and dragForce at which each column, run alone as a VRM chain, follows the grid's tip path, and reports the RMS tip error per column as a share of the chain length (flagged above 10 percent) with the warning that VRM drops the sideways links. Read only unless apply is true.",
            keys: &[],
            hints: WRITE,
            schema: grid_fit_schema,
            run: grid_fit,
        },
        Command {
            id: "spring.jiggle.add",
            mcp: "spring_jiggle_add",
            group: Group::Motion,
            label: "Add Jiggle Chain",
            description: "Makes a one bone jiggle chain on a joint (breast, belly, cheek or custom preset): a short low stiffness chain with high drag, some gravity and a stretch and squash range in fractions of the bone length. A tail joint is added when the joint has no child. VRM export keeps it as a one joint rotational spring (stretch dropped); PhysBones gets Max Stretch and Max Squish. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: jiggle_add_schema,
            run: jiggle_add,
        },
        Command {
            id: "spring.jiggle.remove",
            mcp: "spring_jiggle_remove",
            group: Group::Motion,
            label: "Remove Jiggle Chain",
            description: "Removes a jiggle chain and the tail joint it added. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: jiggle_remove_schema,
            run: jiggle_remove,
        },
        Command {
            id: "spring.collider.add",
            mcp: "spring_collider_add",
            group: Group::Motion,
            label: "Add Collider",
            description: "Adds a sphere or capsule collider on a joint and puts it in a collider group (manual by default). Undoable.",
            keys: &[],
            hints: WRITE,
            schema: collider_add_schema,
            run: collider_add,
        },
        Command {
            id: "spring.collider.remove",
            mcp: "spring_collider_remove",
            group: Group::Motion,
            label: "Remove Collider",
            description: "Removes a collider and its entries in every collider group. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: collider_remove_schema,
            run: collider_remove,
        },
        Command {
            id: "spring.colliders.auto",
            mcp: "spring_colliders_auto",
            group: Group::Motion,
            label: "Auto Colliders",
            description: "Places capsule colliders on the head, neck, spine and chest joints and the upper arms, sized from the skinned body vertices that each joint carries (hair, lash, brow and fur meshes ignored). Replaces colliders named auto_*; groups auto_head, auto_body and auto_arms. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: auto_schema,
            run: auto,
        },
        Command {
            id: "spring.reset",
            mcp: "spring_reset",
            group: Group::Motion,
            label: "Reset Springs",
            description: "Forgets the simulation state (not saved), so the next step starts every chain at rest in the given pose.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: reset,
        },
        Command {
            id: "spring.step",
            mcp: "spring_step",
            group: Group::Motion,
            label: "Step Springs",
            description: "Advances the stateful spring simulation by dt (VRMC_springBone 1.0: inertia, stiffness, gravity, drag, sphere and capsule colliders, center space) from the given pose and returns the local matrices of the moving spring joints, to apply after the pose and clip. The state lives in the session and is not saved. Does not change the document.",
            keys: &[],
            hints: READ,
            schema: step_schema,
            run: step,
        },
        Command {
            id: "spring.bake",
            mcp: "spring_bake",
            group: Group::Motion,
            label: "Bake Springs",
            description: "Runs the spring simulation that spring.step runs (chains, sideways grid links, jiggle stretch and squash, colliders, center space) over a clip at the clip's frame rate, with the pose of clip, controls and drivers, and writes the moving spring joints as rotation keys (and scale keys where jiggle stretches) into a new clip: a copy of the source clip whose spring joint tracks are replaced, or a still rest hold of seconds length when no clip is given. Every exporter that writes clips then carries the secondary motion, including FBX, glTF, Unity, Unreal and Godot. The source clip is not changed. The result does not loop seamlessly: the last key is not matched to the first. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: bake_schema,
            run: bake,
        },
        Command {
            id: "spring.physbones",
            mcp: "spring_physbones",
            group: Group::Motion,
            label: "PhysBones Map",
            description: "Read only. A VRChat PhysBones parameter table for the springs and colliders: Pull, Spring, Momentum, Stiffness, Gravity, Radius, Immobile, root, endpoint, ignored transforms and colliders, with the rule used for each. The mapping is approximate.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: physbones,
        },
    ]
}
