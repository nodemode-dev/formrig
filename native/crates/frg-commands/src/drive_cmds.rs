use frg_core::Document;
use frg_drive::{Parameter, Skel, Spec};
use glam::Mat4;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn num(a: &Value, key: &str) -> Result<f64, CommandError> {
    a.get(key).and_then(Value::as_f64).filter(|x| x.is_finite()).ok_or_else(|| bad(format!("{key} must be a number")))
}

fn text<'a>(a: &'a Value, key: &str) -> Result<&'a str, CommandError> {
    a.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| bad(format!("{key} must be a non-empty string")))
}

fn joint_arg(doc: &Document, a: &Value) -> Result<usize, CommandError> {
    let skel = Skel::new(doc).ok_or_else(|| CommandError::new("no_skeleton", "the model has no skeleton"))?;
    match a.get("joint") {
        Some(Value::String(name)) => skel.find(name).ok_or_else(|| bad(format!("the skeleton has no joint named {name}"))),
        Some(v) => v.as_u64().map(|i| i as usize).filter(|i| *i < skel.len()).ok_or_else(|| bad("joint is outside the skeleton")),
        None => Err(bad("joint is required")),
    }
}

fn state_json(doc: &Document) -> Value {
    let cfg = frg_drive::load(doc);
    let morphs: Vec<Value> = doc.meshes.iter().enumerate().filter(|(_, m)| !m.morphs.is_empty()).map(|(i, m)| json!({"mesh": i, "name": m.name, "morphs": m.morphs.iter().enumerate().map(|(k, x)| json!({"index": k, "name": x.name, "weight": m.morph_weights.get(k).copied().unwrap_or(0.0)})).collect::<Vec<_>>()})).collect();
    json!({
        "parameters": cfg.parameters.iter().map(|p| json!({"name": p.name, "min": p.min, "max": p.max, "default": p.default, "value": p.current()})).collect::<Vec<_>>(),
        "drivers": cfg.drivers,
        "correctives": cfg.correctives,
        "morphs": morphs,
    })
}

fn with_state(s: &Session) -> Value {
    let mut out = summary_of(s);
    out["drive"] = state_json(&s.doc);
    out
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(state_json(&s.doc))
}

fn parameter(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name")?.to_string();
    let (min, max) = (num(a, "min")? as f32, num(a, "max")? as f32);
    if min > max {
        return Err(bad("min must not exceed max"));
    }
    let default = num(a, "default")? as f32;
    let value = a.get("value").and_then(Value::as_f64).map(|v| v as f32);
    let mut cfg = frg_drive::load(&s.doc);
    let p = Parameter { name: name.clone(), min, max, default: default.clamp(min, max), value: value.map(|v| v.clamp(min, max)) };
    match cfg.parameters.iter().position(|x| x.name == name) {
        Some(i) => cfg.parameters[i] = p,
        None => cfg.parameters.push(p),
    }
    let mut next = s.doc.clone();
    frg_drive::store(&mut next, &cfg);
    next.dirty = true;
    s.replace("Drive Parameter", next);
    Ok(with_state(s))
}

fn set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name")?;
    let value = num(a, "value")? as f32;
    let mut cfg = frg_drive::load(&s.doc);
    let p = cfg.parameters.iter_mut().find(|p| p.name == name).ok_or_else(|| CommandError::new("not_found", format!("there is no parameter {name}")))?;
    p.value = Some(value.clamp(p.min.min(p.max), p.min.max(p.max)));
    let mut next = s.doc.clone();
    frg_drive::store(&mut next, &cfg);
    next.dirty = true;
    s.replace("Set Parameter", next);
    Ok(with_state(s))
}

fn driver_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut d = a.get("driver").filter(|v| v.is_object()).cloned().ok_or_else(|| bad("driver must be an object"))?;
    let cfg = frg_drive::load(&s.doc);
    if d.get("group").and_then(Value::as_str).is_none_or(str::is_empty) {
        d["group"] = json!("user");
    }
    if d.get("id").and_then(Value::as_str).is_none_or(str::is_empty) {
        let n = (1..).find(|n| !cfg.drivers.iter().any(|x| x.id == format!("user:{n}"))).unwrap_or(1);
        d["id"] = json!(format!("user:{n}"));
    }
    let mut next = s.doc.clone();
    frg_drive::add_drivers(&mut next, vec![d]).map_err(bad)?;
    next.dirty = true;
    s.replace("Add Driver", next);
    Ok(with_state(s))
}

fn driver_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let id = text(a, "id")?;
    let mut cfg = frg_drive::load(&s.doc);
    let before = cfg.drivers.len();
    cfg.drivers.retain(|d| d.id != id);
    if cfg.drivers.len() == before {
        return Err(CommandError::new("not_found", format!("there is no driver {id}")));
    }
    let mut next = s.doc.clone();
    frg_drive::store(&mut next, &cfg);
    next.dirty = true;
    s.replace("Remove Driver", next);
    Ok(with_state(s))
}

fn generate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = joint_arg(&s.doc, a)?;
    let spec = Spec {
        joint,
        axis: text(a, "axis")?.to_string(),
        angle_deg: num(a, "angle_deg")? as f32,
        method: text(a, "method")?.to_string(),
        name: a.get("name").and_then(Value::as_str).map(str::to_string),
        toward: a.get("toward").and_then(Value::as_str).map(str::to_string),
        iterations: a.get("iterations").and_then(Value::as_u64).map_or(20, |n| n as usize),
    };
    let mut next = s.doc.clone();
    let made = frg_drive::generate(&mut next, &spec).map_err(|e| CommandError::new("corrective_failed", e))?;
    s.replace("Generate Corrective", next);
    let mut out = with_state(s);
    out["corrective"] = json!({
        "name": made.name,
        "joint": made.joint,
        "meshes": made.morphs.iter().map(|m| json!({"mesh": m.mesh, "morph": m.morph, "max_delta": m.max_delta, "affected": m.affected, "singular": m.singular})).collect::<Vec<_>>(),
    });
    Ok(out)
}

fn corrective_list(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(json!({"correctives": frg_drive::load(&s.doc).correctives}))
}

fn corrective_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = text(a, "name")?;
    let mut next = s.doc.clone();
    if !frg_drive::remove_corrective(&mut next, name) {
        return Err(CommandError::new("not_found", format!("there is no corrective {name}")));
    }
    s.replace("Remove Corrective", next);
    Ok(with_state(s))
}

fn bake(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let clip = match a.get("clip").and_then(Value::as_u64) {
        Some(i) => i as usize,
        None if s.doc.clips.len() == 1 => 0,
        None => return Err(bad("clip is required when the document has several clips")),
    };
    let mut next = s.doc.clone();
    let done = frg_drive::bake(&mut next, clip).map_err(|e| CommandError::new("bake_failed", e))?;
    s.replace("Bake Drivers", next);
    let mut out = with_state(s);
    out["baked"] = json!({"clip": clip, "keys": done.keys, "joints": done.joints, "morph_tracks": done.morph_tracks});
    Ok(out)
}

fn eval(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let doc = &s.doc;
    let skel = Skel::new(doc).ok_or_else(|| CommandError::new("no_skeleton", "the model has no skeleton"))?;
    let mut locals: Vec<Mat4> = skel.rest.clone();
    if a.get("joint").is_some() {
        let j = joint_arg(doc, a)?;
        let axis = a.get("axis").and_then(Value::as_str).unwrap_or("swing");
        let angle = a.get("angle_deg").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let toward = a.get("toward").and_then(Value::as_str);
        let turn = frg_drive::pose_rotation(&skel, j, axis, angle, toward).map_err(bad)?;
        skel.rotate(&mut locals, j, turn);
    }
    let weights = frg_drive::apply(doc, &mut locals);
    Ok(json!({"morphs": weights.iter().enumerate().map(|(i, w)| json!({"mesh": i, "weights": w})).collect::<Vec<_>>()}))
}

fn parameter_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "description": "Parameter name."},
            "min": {"type": "number"},
            "max": {"type": "number"},
            "default": {"type": "number"},
            "value": {"type": "number", "description": "Current value; the default when absent."}
        },
        "required": ["name", "min", "max", "default"],
        "additionalProperties": false
    })
}

fn set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"name": {"type": "string"}, "value": {"type": "number"}},
        "required": ["name", "value"],
        "additionalProperties": false
    })
}

fn driver_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"driver": {"type": "object", "description": "A driver: id, group (helper, corrective or user), kind (copy_rotation, joint_to_morph, joint_to_parameter, parameter_to_joint, parameter_to_morph), source, target, map, fraction, offset, combine."}},
        "required": ["driver"],
        "additionalProperties": false
    })
}

fn id_schema() -> Value {
    json!({"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"], "additionalProperties": false})
}

fn generate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": ["string", "integer"], "description": "Joint name or index that is posed."},
            "axis": {"type": "string", "enum": ["x", "y", "z", "swing"], "description": "x, y, z rotate about that axis of the parent frame; swing bends perpendicular to the bone (forward, or back for knees)."},
            "angle_deg": {"type": "number"},
            "method": {"type": "string", "enum": ["dqs", "blended", "deltamush", "volume"]},
            "name": {"type": "string"},
            "toward": {"type": "string", "enum": ["auto", "forward", "back"], "description": "Bend side for swing."},
            "iterations": {"type": "integer", "description": "Delta mush smoothing iterations, default 20."}
        },
        "required": ["joint", "axis", "angle_deg", "method"],
        "additionalProperties": false
    })
}

fn name_schema() -> Value {
    json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"], "additionalProperties": false})
}

fn bake_schema() -> Value {
    json!({"type": "object", "properties": {"clip": {"type": "integer", "description": "Clip index from anim.list."}}, "required": [], "additionalProperties": false})
}

fn eval_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": ["string", "integer"]},
            "axis": {"type": "string", "enum": ["x", "y", "z", "swing"]},
            "angle_deg": {"type": "number"},
            "toward": {"type": "string", "enum": ["auto", "forward", "back"]}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn none() -> Value {
    json!({"type": "object", "properties": {}, "required": [], "additionalProperties": false})
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command { id: "drive.state", mcp: "drive_state", group: Group::Drive, label: "Drive State", description: "Parameters with current values, drivers, correctives and the morph targets of every mesh.", keys: &[], hints: READ, schema: none, run: state },
        Command { id: "drive.parameter", mcp: "drive_parameter", group: Group::Drive, label: "Drive Parameter", description: "Add or update a named parameter with min, max, default and an optional current value. Returns doc.summary plus the drive state.", keys: &[], hints: WRITE, schema: parameter_schema, run: parameter },
        Command { id: "drive.set", mcp: "drive_set", group: Group::Drive, label: "Set Parameter", description: "Set a parameter value, clamped to its range. Returns doc.summary plus the drive state.", keys: &[], hints: WRITE, schema: set_schema, run: set },
        Command { id: "drive.driver.add", mcp: "drive_driver_add", group: Group::Drive, label: "Add Driver", description: "Add or replace a driver (by id). Joints, parameters and morph targets are checked. Group defaults to user.", keys: &[], hints: WRITE, schema: driver_schema, run: driver_add },
        Command { id: "drive.driver.remove", mcp: "drive_driver_remove", group: Group::Drive, label: "Remove Driver", description: "Remove a driver by id.", keys: &[], hints: WRITE, schema: id_schema, run: driver_remove },
        Command { id: "drive.eval", mcp: "drive_eval", group: Group::Drive, label: "Evaluate Drivers", description: "Evaluate the drivers with an optional joint rotated from rest (joint, axis, angle_deg) and return the morph weights of every mesh.", keys: &[], hints: READ, schema: eval_schema, run: eval },
        Command { id: "corrective.generate", mcp: "corrective_generate", group: Group::Drive, label: "Generate Corrective", description: "Pose a joint, compute the linear blend result and a reference result by dqs, deltamush or volume, map the difference back to rest space through each vertex's inverse blended transform and store it as a morph target, with a joint_to_morph driver mapping 0 to the angle onto 0 to 1.", keys: &[], hints: WRITE, schema: generate_schema, run: generate },
        Command { id: "corrective.list", mcp: "corrective_list", group: Group::Drive, label: "List Correctives", description: "The correctives of the document.", keys: &[], hints: READ, schema: none, run: corrective_list },
        Command { id: "corrective.remove", mcp: "corrective_remove", group: Group::Drive, label: "Remove Corrective", description: "Remove a corrective by name: its morph targets, drivers and entry.", keys: &[], hints: WRITE, schema: name_schema, run: corrective_remove },
        Command { id: "drive.bake", mcp: "drive_bake", group: Group::Drive, label: "Bake Drivers", description: "Evaluate the drivers over a clip at its frame rate and write the driven joint tracks and the morph weight tracks into the clip, so engines without drivers play the same result.", keys: &[], hints: WRITE, schema: bake_schema, run: bake },
    ]
}
