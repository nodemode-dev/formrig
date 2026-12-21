use std::collections::BTreeMap;

use frg_core::{Clip, Document};
use frg_facerig::eyes::{self, Options};
use frg_facerig::rig::{self, Source, Spec};
use glam::Vec3;
use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn unique(doc: &Document, name: &str) -> String {
    if !doc.clips.iter().any(|c| c.name == name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} {n}")).find(|c| !doc.clips.iter().any(|x| x.name == *c)).unwrap_or_else(|| name.to_string())
}

fn number(a: &Value, key: &str, lo: f64, hi: f64) -> Result<Option<f64>, CommandError> {
    match a.get(key).filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => v.as_f64().filter(|x| x.is_finite() && (lo..=hi).contains(x)).map(Some).ok_or_else(|| bad(format!("{key} must be a number from {lo} to {hi}"))),
    }
}

fn named_values(v: &Value, what: &str) -> Result<BTreeMap<String, f32>, CommandError> {
    let map = v.as_object().ok_or_else(|| bad(format!("{what} must be an object of name to number")))?;
    map.iter().map(|(k, x)| x.as_f64().filter(|n| n.is_finite()).map(|n| (k.clone(), n as f32)).ok_or_else(|| bad(format!("{what}.{k} must be a number")))).collect()
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(rig::describe(&s.doc))
}

fn set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "pose": {"type": "string", "description": "A built-in expression: one of the names face.rig.state lists under poses (smile, surprise, kiss and so on)."},
            "values": {"type": "object", "additionalProperties": {"type": "number"}, "description": "Control values by id, 0 to 1 (brow_inner_up_l, lid_close_r, jaw_open); opposed pairs such as mouth_corner_up and mouth_corner_down net out."},
            "capture": {"type": "object", "properties": {"scheme": {"type": "string", "enum": ["arkit", "facs"]}, "values": {"type": "object", "additionalProperties": {"type": "number"}}}, "required": ["scheme", "values"], "additionalProperties": false, "description": "Values read from a face tracker: the 52 ARKit names (jawOpen, eyeBlinkLeft) or FACS action units (AU12, AU12L), turned into controls."},
            "reset": {"type": "boolean", "description": "Set every control to 0."},
            "mirror": {"type": "boolean", "description": "Swap the character's left and right in what is given (for a capture whose sides are the image's)."},
            "amount": {"type": "number", "description": "Scale what is given, 0 to 4 (default 1); the result is clamped to 0..1 per control."},
            "replace": {"type": "boolean", "description": "true (default): controls not given go to 0. false: what is given is added to the current values."}
        },
        "additionalProperties": false
    })
}

fn set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let given = ["pose", "values", "capture", "reset"].iter().filter(|k| a.get(**k).is_some_and(|v| !v.is_null() && *v != json!(false))).count();
    if given != 1 {
        return Err(bad("give exactly one of pose, values, capture or reset"));
    }
    let source = if let Some(p) = a.get("pose").and_then(Value::as_str) {
        Source::Pose(p.to_string())
    } else if let Some(v) = a.get("values").filter(|v| !v.is_null()) {
        Source::Values(named_values(v, "values")?)
    } else if let Some(c) = a.get("capture").filter(|v| !v.is_null()) {
        let scheme = c.get("scheme").and_then(Value::as_str).ok_or_else(|| bad("capture.scheme must be arkit or facs"))?.to_string();
        Source::Capture { scheme, values: named_values(c.get("values").unwrap_or(&Value::Null), "capture.values")? }
    } else {
        Source::Reset
    };
    let spec = Spec {
        source,
        mirror: a.get("mirror").and_then(Value::as_bool).unwrap_or(false),
        amount: number(a, "amount", 0.0, 4.0)?.unwrap_or(1.0) as f32,
        replace: a.get("replace").and_then(Value::as_bool).unwrap_or(true),
    };
    let mut next = s.doc.clone();
    let code = if rig::found(&next).is_empty() { "no_face_rig" } else { "bad_args" };
    let done = rig::apply(&mut next, &spec).map_err(|e| CommandError::new(code, e))?;
    next.dirty = true;
    s.replace("Face Controls", next);
    let nonzero: BTreeMap<&String, &f32> = done.values.iter().filter(|(_, v)| **v > 0.0).collect();
    Ok(json!({"meshes": done.meshes, "set": done.set, "values": nonzero, "unmapped": done.unmapped, "absent": done.absent}))
}

fn target(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(eyes::target(&s.doc))
}

fn motion_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "seconds": {"type": "number", "description": "Length, 1 to 600 seconds (default 10)."},
            "fps": {"type": "number", "description": "Frame rate, 10 to 120 (default 30)."},
            "seed": {"type": "integer", "description": "The same seed and settings give the same clip (default 1)."},
            "name": {"type": "string", "description": "Name of the new clip (default Eye motion)."},
            "target": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "A point [x, y, z] in the document's units that the eyes follow with catch-up saccades and pursuit, instead of idle fixations. The head is taken as upright facing +Z."},
            "settings": {"type": "object", "description": "Any of the generator's settings; face.eyes.target lists them with their defaults. Angles are degrees (yaw toward the character's left, pitch up), times are seconds: direction, range, fixation, look_away, look_away_chance, look_away_size, scatter, micro_interval, micro_size, micro_decay, drift, blink_gap, blink_mean, blink_max, double_blink, partial_blink, gaze_blink, widen, relax, squint, cheek, pupil, hippus."}
        },
        "additionalProperties": false
    })
}

fn point(a: &Value, key: &str) -> Result<Option<Vec3>, CommandError> {
    let Some(v) = a.get(key).filter(|v| !v.is_null()) else { return Ok(None) };
    let list = v.as_array().filter(|l| l.len() == 3).ok_or_else(|| bad(format!("{key} must be [x, y, z]")))?;
    let mut out = [0.0f32; 3];
    for (k, x) in list.iter().enumerate() {
        out[k] = x.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(format!("{key} must be three numbers")))? as f32;
    }
    Ok(Some(Vec3::from(out)))
}

fn motion(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let settings = eyes::settings_from(a.get("settings").unwrap_or(&Value::Null)).map_err(bad)?;
    let base = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Eye motion");
    let options = Options {
        name: unique(&s.doc, base),
        seed: a.get("seed").and_then(Value::as_u64).unwrap_or(1),
        seconds: number(a, "seconds", 1.0, 600.0)?.unwrap_or(10.0) as f32,
        fps: number(a, "fps", 10.0, 120.0)?.unwrap_or(30.0) as f32,
        settings,
        target: point(a, "target")?,
    };
    let built = eyes::build(&s.doc, &options).map_err(|e| CommandError::new("eyes_failed", e))?;
    let mut next = s.doc.clone();
    let clip: Clip = built.clip;
    let (name, duration) = (clip.name.clone(), clip.duration);
    next.clips.push(clip);
    let index = next.clips.len() - 1;
    next.dirty = true;
    s.replace("Eye Motion", next);
    let mut report = built.report;
    report["index"] = json!(index);
    report["selected"] = json!(index);
    report["name"] = json!(name);
    report["clip_duration"] = json!(duration);
    Ok(report)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "face.rig.state",
            mcp: "face_rig_state",
            group: Group::Face,
            label: "Face Rig State",
            description: "The face rig controls on the open character: the 72 controls (brow, lids, gaze, cheek, nose, lips, mouth, chin and jaw, left and right) that are present as morph targets and their current weights, grouped, with the built-in expression poses and the capture schemes (arkit, facs). A character made in FormFabric or FormCharacter carries the controls as morph targets named by control id; others report ready false.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
        Command {
            id: "face.rig.set",
            mcp: "face_rig_set",
            group: Group::Face,
            label: "Set Face Controls",
            description: "Set the face rig's controls on every mesh that has them, as one undo step: a built-in pose, control values by id, values from a face tracker in ARKit or FACS naming, or a reset to neutral. Opposed pairs (corner up and down, look left and right, puff and hollow, shifts) net out and each control is clamped to 0..1. Returns the controls now above zero, what the capture naming could not map and any control the character lacks.",
            keys: &[],
            hints: WRITE,
            schema: set_schema,
            run: set,
        },
        Command {
            id: "face.eyes.target",
            mcp: "face_eyes_target",
            group: Group::Face,
            label: "Eye Motion Target",
            description: "What the eye motion generator can drive on the open character: the left and right eye joints it found, each mesh with lid and look shapes (the face rig's lid_close_l style or ARKit eyeBlinkLeft style) and the shapes used, the twelve channels, the generator's settings with their defaults and warnings. Returns ready true when a clip can be made.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: target,
        },
        Command {
            id: "face.eyes.motion",
            mcp: "face_eyes_motion",
            group: Group::Face,
            label: "Eye Motion",
            description: "Generate an eye motion clip for the open character from a seeded generator with no clock: fixations and look-aways joined by saccades, micro-saccades, drift, blinks apart from the gaze (double and partial blinks, a fast closing and slower opening), lids that follow vertical gaze, a lagging lower-lid squeeze and pupil oscillation, or with target a follow mode with catch-up saccades and pursuit. Each eye turns its joint (yaw, pitch) and drives its lid, look, cheek and squint channels as morph weights. The same seed and settings give the same clip. Returns the new clip's index and name, frames, joints and meshes driven, blinks per minute, peak gaze speed and the pupil range (the pupil is not driven).",
            keys: &[],
            hints: WRITE,
            schema: motion_schema,
            run: motion,
        },
    ]
}
