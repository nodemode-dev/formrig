use frg_control::{KeyArgs, Options, Rig, Snap};
use serde_json::{json, Value};

use crate::{Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn failed(m: impl Into<String>) -> CommandError {
    CommandError::new("control_failed", m)
}

fn rig_of(s: &Session) -> Result<Rig, CommandError> {
    frg_control::load(&s.doc).ok_or_else(|| CommandError::new("no_controls", "build a control rig first (control.build)"))
}

fn name_of<'a>(a: &'a Value, key: &str) -> Result<&'a str, CommandError> {
    a.get(key).and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or_else(|| bad(format!("{key} must be a non-empty string")))
}

fn floats<const N: usize>(a: &Value, key: &str) -> Result<Option<[f32; N]>, CommandError> {
    let Some(v) = a.get(key).filter(|v| !v.is_null()) else { return Ok(None) };
    let list = v.as_array().filter(|l| l.len() == N).ok_or_else(|| bad(format!("{key} must be an array of {N} numbers")))?;
    let mut out = [0.0f32; N];
    for (i, x) in list.iter().enumerate() {
        out[i] = x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| bad(format!("{key} must hold numbers")))? as f32;
    }
    Ok(Some(out))
}

fn clip_arg<'a>(s: &'a Session, a: &Value) -> Result<Option<(&'a frg_core::Clip, f32)>, CommandError> {
    let Some(i) = a.get("clip").and_then(Value::as_u64) else { return Ok(None) };
    let clip = s.doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?;
    Ok(Some((clip, a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32)))
}

fn commit(s: &mut Session, label: &str, rig: &Rig) {
    let mut next = s.doc.clone();
    frg_control::store(&mut next, rig);
    next.dirty = true;
    s.replace(label, next);
}

fn clip_props() -> Value {
    json!({
        "clip": {"type": "integer", "description": "Clip index whose pose at `time` is the base the controls work on."},
        "time": {"type": "number", "description": "Seconds into the clip."}
    })
}

fn build_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"options": {"type": "object", "description": "fingers (bool, default true: curl, spread and fist), finger_controls (bool, default true: FK control per finger joint), ik (bool, default true), spine (\"spline\" or \"fk\"), eyes (bool, default true: an eye target and aim when eye joints exist), spline_chains (bool, default true: tail, tentacle and neck chains of 4 or more joints in creature templates get spline IK with curve controls), digitigrade (\"auto\", \"on\" or \"off\", default auto: legs with a hock, and quadruped and bird legs, use the three bone solver)."}},
        "required": [],
        "additionalProperties": false
    })
}

fn set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "description": "Control name from control.state."},
            "t": {"type": "array", "description": "Translation [x, y, z] in the control's frame, metres."},
            "r": {"type": "array", "description": "Rotation quaternion [x, y, z, w] in the control's frame."},
            "attrs": {"type": "object", "description": "Attribute values by name; numbers or booleans. pin on an IK control pins it in world space."}
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn reset_schema() -> Value {
    json!({"type": "object", "properties": {"names": {"type": "array", "description": "Control names; every control when absent."}}, "required": [], "additionalProperties": false})
}

fn snap_schema() -> Value {
    let mut props = clip_props();
    props["limb"] = json!({"type": "string", "description": "Limb id from control.state (for example arm_l, leg_r)."});
    props["to"] = json!({"type": "string", "enum": ["ik", "fk"], "description": "ik moves the IK control and pole onto the current pose and switches to IK; fk copies the current pose onto the FK controls and switches to FK."});
    json!({"type": "object", "properties": props, "required": ["limb", "to"], "additionalProperties": false})
}

fn space_schema() -> Value {
    let mut props = clip_props();
    props["name"] = json!({"type": "string", "description": "Control name."});
    props["space"] = json!({"type": "string", "description": "One of the control's spaces; its world transform is kept."});
    json!({"type": "object", "properties": props, "required": ["name", "space"], "additionalProperties": false})
}

fn key_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "integer", "description": "Clip index to key into; the last clip when absent and no name is given."},
            "name": {"type": "string", "description": "Create a new clip with this name and key into it."},
            "time": {"type": "number", "description": "Seconds."},
            "reset": {"type": "boolean", "description": "Reset the pose controls after keying (default true) because the clip now holds the pose."}
        },
        "required": ["time"],
        "additionalProperties": false
    })
}

fn layers_schema() -> Value {
    json!({"type": "object", "properties": {"layer": {"type": "string", "description": "body, arms, legs, fingers, face or tweaks."}, "visible": {"type": "boolean"}}, "required": ["layer", "visible"], "additionalProperties": false})
}

fn none_schema() -> Value {
    crate::no_args()
}

fn build(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut options = Options::default();
    if let Some(o) = a.get("options").and_then(Value::as_object) {
        for (k, v) in o {
            match (k.as_str(), v) {
                ("fingers", Value::Bool(b)) => options.fingers = *b,
                ("finger_controls", Value::Bool(b)) => options.finger_controls = *b,
                ("ik", Value::Bool(b)) => options.ik = *b,
                ("spine", Value::String(m)) if m == "spline" || m == "fk" => options.spine = m.clone(),
                ("eyes", Value::Bool(b)) => options.eyes = *b,
                ("spline_chains", Value::Bool(b)) => options.spline_chains = *b,
                ("digitigrade", Value::String(m)) if matches!(m.as_str(), "auto" | "on" | "off") => options.digitigrade = m.clone(),
                _ => return Err(bad(format!("unknown or invalid option {k}"))),
            }
        }
    }
    let previous = frg_control::load(&s.doc);
    let built = frg_control::build(&s.doc, options, previous.as_ref()).map_err(failed)?;
    commit(s, "Build Controls", &built.rig);
    let mut out = frg_control::state(&s.doc);
    out["warnings"] = json!(built.warnings);
    Ok(out)
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(frg_control::state(&s.doc))
}

fn set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = name_of(a, "name")?.to_string();
    let t = floats::<3>(a, "t")?;
    let r = floats::<4>(a, "r")?;
    let mut rig = rig_of(s)?;
    let mut plain: Vec<(String, f32)> = Vec::new();
    let mut pin: Option<bool> = None;
    if let Some(attrs) = a.get("attrs").and_then(Value::as_object) {
        for (k, v) in attrs {
            let n = match v {
                Value::Bool(b) => if *b { 1.0 } else { 0.0 },
                Value::Number(n) => n.as_f64().unwrap_or(0.0) as f32,
                _ => return Err(bad(format!("attribute {k} must be a number or boolean"))),
            };
            if k == "pin" {
                pin = Some(n > 0.5);
            } else {
                plain.push((k.clone(), n));
            }
        }
    }
    frg_control::set(&mut rig, &name, t, r, &plain).map_err(failed)?;
    if let Some(on) = pin {
        frg_control::set_pin(&s.doc, &mut rig, &name, on, None).map_err(failed)?;
    }
    commit(s, "Pose Control", &rig);
    Ok(rig.control(&name).map(frg_control::control_json).unwrap_or(Value::Null))
}

fn reset(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut rig = rig_of(s)?;
    let names: Option<Vec<String>> = match a.get("names") {
        Some(Value::Array(l)) => Some(l.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| bad("names must be strings"))).collect::<Result<_, _>>()?),
        _ => None,
    };
    let count = frg_control::reset(&mut rig, names.as_deref()).map_err(failed)?;
    commit(s, "Reset Controls", &rig);
    Ok(json!({"reset": count}))
}

fn snap(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let limb = name_of(a, "limb")?.to_string();
    let to = match name_of(a, "to")? {
        "ik" => Snap::Ik,
        "fk" => Snap::Fk,
        other => return Err(bad(format!("to must be ik or fk, got {other}"))),
    };
    let mut rig = rig_of(s)?;
    let delta = frg_control::snap(&s.doc, &mut rig, &limb, to, clip_arg(s, a)?).map_err(failed)?;
    commit(s, if to == Snap::Ik { "Snap IK to FK" } else { "Snap FK to IK" }, &rig);
    Ok(json!({"limb": limb, "to": if to == Snap::Ik { "ik" } else { "fk" }, "max_joint_delta_m": delta, "max_joint_delta_mm": delta * 1000.0}))
}

fn space(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = name_of(a, "name")?.to_string();
    let space = name_of(a, "space")?.to_string();
    let mut rig = rig_of(s)?;
    frg_control::set_space(&s.doc, &mut rig, &name, &space, clip_arg(s, a)?).map_err(failed)?;
    commit(s, "Switch Space", &rig);
    Ok(rig.control(&name).map(frg_control::control_json).unwrap_or(Value::Null))
}

fn key(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let time = a.get("time").and_then(Value::as_f64).filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad("time must be a number of seconds, zero or more"))? as f32;
    let args = KeyArgs {
        clip: a.get("clip").and_then(Value::as_u64).map(|x| x as usize),
        name: a.get("name").and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string),
        time,
        reset: a.get("reset").and_then(Value::as_bool).unwrap_or(true),
    };
    let mut next = s.doc.clone();
    let (clip, joints) = frg_control::key(&mut next, &args).map_err(failed)?;
    next.dirty = true;
    let name = next.clips[clip].name.clone();
    let duration = next.clips[clip].duration;
    s.replace("Key Pose", next);
    Ok(json!({"clip": clip, "name": name, "time": time, "duration": duration, "joints": joints}))
}

fn layers(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let layer = name_of(a, "layer")?.to_string();
    let visible = a.get("visible").and_then(Value::as_bool).ok_or_else(|| bad("visible must be a boolean"))?;
    let mut rig = rig_of(s)?;
    frg_control::set_layer(&mut rig, &layer, visible).map_err(failed)?;
    commit(s, "Control Layers", &rig);
    Ok(json!({"layers": rig.layers}))
}

fn remove(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let mut next = s.doc.clone();
    if !frg_control::clear(&mut next) {
        return Err(CommandError::new("no_controls", "the document has no control rig"));
    }
    next.dirty = true;
    s.replace("Remove Controls", next);
    Ok(json!({"removed": true}))
}

fn limb_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "limb": {"type": "string", "description": "Limb id from control.state."},
            "settings": {"type": "object", "description": "Any subset of: solver (two_bone, leg3, spline or fk), coupling_k (0 to 2, hock flexion per degree of stifle flexion), bias ([b1, b2], 0 to 4), hock_min and hock_max (degrees of hock flexion), soft_reach (0.5 to 1, share of full reach where easing starts), stretch (0 to 1), fit (fixed, stretch or blend), stretch_amount (0 to 1, blend), curve (bezier, catmull_rom or bspline), even_divisions (bool), twist_start and twist_end (degrees), twist_ease (linear, ease_in, ease_out or ease_in_out), drag (off or fabrik, tail, tentacle or neck: the last curve control drags the tip and the chain follows inside its limits), cone (degrees 1 to 180, one number or one per joint from the root, how far a bone may bend from its rest relation to the bone before it while dragging; default 25 tentacle, 20 neck and tail), twist_limit (degrees 0 to 180, number or list, default 45), up_mode (none, scene_up, vector, object or object_rotation: how the chain twist is kept toward an up direction), up_vector ([x, y, z] for vector), up_object and up_object_end (joint or control name; up points at it for object, or its up_axis for object_rotation, blended along the chain) and up_axis (x, y, z, -x, -y or -z)."}
        },
        "required": ["limb", "settings"],
        "additionalProperties": false
    })
}

fn eyes_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "convergence": {"type": "number", "description": "0 gives parallel gaze, 1 aims each eye at the target from its own position."},
            "ranges": {"type": "object", "description": "Degrees from straight ahead: inner, outer, up, down (0 to 90). Written to the VRM look at range maps."},
            "head_follow": {"type": "number", "description": "0 to 1: how far the head turns toward the target before the eyes."},
            "distance": {"type": "number", "description": "Rest distance of the eye target in front of the face, metres."},
            "enabled": {"type": "boolean"}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn piston_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "body": {"type": "string", "description": "Joint name of the cylinder part."},
            "rod": {"type": "string", "description": "Joint name of the rod part."},
            "name": {"type": "string", "description": "Piston name; derived from the body joint when absent."},
            "mode": {"type": "string", "enum": ["fixed", "stretch"], "description": "fixed turns both parts toward each other; stretch also scales the cylinder along its axis."},
            "stroke_min": {"type": "number", "description": "Shortest anchor distance, metres."},
            "stroke_max": {"type": "number", "description": "Longest anchor distance, metres."},
            "max_aim": {"type": "number", "description": "Largest swing from the mounted pose, degrees."}
        },
        "required": ["body", "rod"],
        "additionalProperties": false
    })
}

fn piston_remove_schema() -> Value {
    json!({"type": "object", "properties": {"name": {"type": "string", "description": "Piston name from control.state."}}, "required": ["name"], "additionalProperties": false})
}

fn fit_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "limb": {"type": "string", "description": "Limb id of a leg with a hock."},
            "clip": {"type": "integer", "description": "Clip index to fit from."}
        },
        "required": ["limb", "clip"],
        "additionalProperties": false
    })
}

fn limb(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let id = name_of(a, "limb")?.to_string();
    let settings = a.get("settings").filter(|v| v.is_object()).ok_or_else(|| bad("settings must be an object"))?;
    let mut rig = rig_of(s)?;
    frg_control::set_limb(&mut rig, &id, settings).map_err(failed)?;
    if let Some(rec) = rig.limb(&id) {
        for name in [&rec.settings.up_object, &rec.settings.up_object_end] {
            let known = name.is_empty() || rig.controls.iter().any(|c| &c.name == name) || s.doc.skeleton.as_ref().is_some_and(|k| k.joints.iter().any(|j| &j.name == name));
            if !known {
                return Err(failed(format!("there is no joint or control named {name}")));
            }
        }
    }
    commit(s, "Limb Settings", &rig);
    Ok(rig.limb(&id).map(frg_control::limb_json).unwrap_or(Value::Null))
}

fn eyes(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut rig = rig_of(s)?;
    let rec = frg_control::set_eyes(&mut rig, a).map_err(failed)?;
    commit(s, "Eye Aim", &rig);
    Ok(serde_json::to_value(rec).unwrap_or(Value::Null))
}

fn piston(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let amount = |k: &str| -> Result<Option<f32>, CommandError> {
        match a.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_f64().filter(|f| f.is_finite()).map(|f| Some(f as f32)).ok_or_else(|| bad(format!("{k} must be a number"))),
        }
    };
    let args = frg_control::PistonArgs {
        name: a.get("name").and_then(Value::as_str).map(str::to_string).filter(|n| !n.is_empty()),
        body: name_of(a, "body")?.to_string(),
        rod: name_of(a, "rod")?.to_string(),
        mode: a.get("mode").and_then(Value::as_str).map(str::to_string),
        stroke_min: amount("stroke_min")?,
        stroke_max: amount("stroke_max")?,
        max_aim: amount("max_aim")?,
    };
    let mut rig = rig_of(s)?;
    let rec = frg_control::set_piston(&s.doc, &mut rig, &args).map_err(failed)?;
    commit(s, "Piston", &rig);
    Ok(serde_json::to_value(rec).unwrap_or(Value::Null))
}

fn piston_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = name_of(a, "name")?.to_string();
    let mut rig = rig_of(s)?;
    frg_control::remove_piston(&mut rig, &name).map_err(failed)?;
    commit(s, "Remove Piston", &rig);
    Ok(json!({"removed": name}))
}

fn fit_coupling(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let id = name_of(a, "limb")?.to_string();
    let clip = a.get("clip").and_then(Value::as_u64).ok_or_else(|| bad("clip must be a clip index"))? as usize;
    let mut rig = rig_of(s)?;
    let fit = frg_control::fit_coupling(&s.doc, &mut rig, &id, clip).map_err(failed)?;
    commit(s, "Fit Coupling", &rig);
    Ok(json!({"limb": id, "k": fit.k, "unclamped_k": fit.raw, "rms_hock_error_deg": fit.rms_deg, "rms_all_frames_deg": fit.rms_all_deg, "saturated_frames": fit.saturated, "outlier_frames": fit.outliers, "samples": fit.samples, "stifle_range_deg": fit.stifle_range, "hock_range_deg": fit.hock_range}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "control.limb",
            mcp: "control_limb",
            group: Group::Control,
            label: "Limb Solver Settings",
            description: "Set the solver and its settings for one limb: two bone, three bone digitigrade (coupling, bias, hock limits, soft reach, stretch), spline (fit, curve, even divisions, twist with easing) or forward kinematics. Any subset of the settings; returns the limb record with its current settings. Switching a tail, tentacle or neck between spline and forward kinematics swaps its controls.",
            keys: &[],
            hints: WRITE,
            schema: limb_schema,
            run: limb,
        },
        Command {
            id: "control.eyes",
            mcp: "control_eyes",
            group: Group::Control,
            label: "Eye Aim",
            description: "Set the eye aim: convergence, the four limits in degrees (inner, outer, up, down), how far the head follows, the rest distance of the eye target and whether the aim is on. Each eye swings toward the eye target control inside its limits; the limits are also written to the VRM look at ranges. Returns the eye aim record.",
            keys: &[],
            hints: WRITE,
            schema: eyes_schema,
            run: eyes,
        },
        Command {
            id: "control.piston",
            mcp: "control_piston",
            group: Group::Control,
            label: "Add or Update Piston",
            description: "Add a piston from a body joint and a rod joint, or update the one that has them: both parts turn toward each other's pivot without rolling, with a swing limit; fixed keeps their size, stretch scales the cylinder along its axis within the stroke range. Returns the piston record.",
            keys: &[],
            hints: WRITE,
            schema: piston_schema,
            run: piston,
        },
        Command {
            id: "control.piston_remove",
            mcp: "control_piston_remove",
            group: Group::Control,
            label: "Remove Piston",
            description: "Remove a piston and its control. The joints are untouched.",
            keys: &[],
            hints: crate::DESTROY,
            schema: piston_remove_schema,
            run: piston_remove,
        },
        Command {
            id: "control.fit_coupling",
            mcp: "control_fit_coupling",
            group: Group::Control,
            label: "Fit Hock Coupling",
            description: "Fit the hock coupling of a leg from a clip: the least squares slope of hock flexion against stifle flexion, clamped to 0.25 to 1.5, stored on the limb. Frames where a flexion sits at a limit and frames far off the line (soft reach, key interpolation) are left out of the fit. Returns k, the unclamped slope, the RMS hock error in degrees over the frames used and over all frames, and how many frames were left out.",
            keys: &[],
            hints: WRITE,
            schema: fit_schema,
            run: fit_coupling,
        },
        Command {
            id: "control.build",
            mcp: "control_build",
            group: Group::Control,
            label: "Build Control Rig",
            description: "Build a control rig from the recognised limbs: master and root, hips and a spline chest, FK controls, IK with pole vectors, soft IK and stretch, IK/FK blend, foot roll with heel, ball and toe pivots, finger curl, spread and fist, neck and head follow, spaces and pinning. Controls are virtual and do not change the skeleton. Rebuilding keeps matching control values.",
            keys: &[],
            hints: WRITE,
            schema: build_schema,
            run: build,
        },
        Command {
            id: "control.state",
            mcp: "control_state",
            group: Group::Control,
            label: "Control State",
            description: "The control rig: controls with name, kind, shape, colour token, side, layer, limb, joint, space and spaces, size, default gizmo, stored t and r and attributes with value, range and default; the layers and the limb records with their solver and settings; the eye aim record and the pistons. New control kinds: eye_target (where the eyes look), spline_ctl (curve controls of a spline limb, with limb and index) and piston.",
            keys: &[],
            hints: READ,
            schema: none_schema,
            run: state,
        },
        Command {
            id: "control.set",
            mcp: "control_set",
            group: Group::Control,
            label: "Set Control",
            description: "Store a control pose: translation t and rotation r in the control's frame and attribute values. One undo step per call; live dragging uses pose.solve and calls this on release. Attribute pin on an IK control pins it in world space.",
            keys: &[],
            hints: WRITE,
            schema: set_schema,
            run: set,
        },
        Command {
            id: "control.reset",
            mcp: "control_reset",
            group: Group::Control,
            label: "Reset Controls",
            description: "Reset the pose of the named controls, or of all controls: translation, rotation and pose attributes such as curl and roll. Settings such as IK/FK blend stay.",
            keys: &["R"],
            hints: WRITE,
            schema: reset_schema,
            run: reset,
        },
        Command {
            id: "control.snap",
            mcp: "control_snap",
            group: Group::Control,
            label: "Snap IK and FK",
            description: "Snap a limb between IK and FK without a visible change. Returns the largest joint position difference over the whole skeleton.",
            keys: &[],
            hints: WRITE,
            schema: snap_schema,
            run: snap,
        },
        Command {
            id: "control.space",
            mcp: "control_space",
            group: Group::Control,
            label: "Switch Control Space",
            description: "Change the parent space of an IK, pole, hips, chest or root control; the control keeps its world transform.",
            keys: &[],
            hints: WRITE,
            schema: space_schema,
            run: space,
        },
        Command {
            id: "control.key",
            mcp: "control_key",
            group: Group::Control,
            label: "Key Pose",
            description: "Bake the solved pose of every joint into a clip at a time, creating the clip when a name is given. The pose is the clip at that time plus the stored control offsets; the controls are reset afterwards by default.",
            keys: &["K"],
            hints: WRITE,
            schema: key_schema,
            run: key,
        },
        Command {
            id: "control.layers",
            mcp: "control_layers",
            group: Group::Control,
            label: "Control Layers",
            description: "Show or hide a control layer: body, arms, legs, fingers, face, tweaks.",
            keys: &[],
            hints: WRITE,
            schema: layers_schema,
            run: layers,
        },
        Command {
            id: "control.remove",
            mcp: "control_remove",
            group: Group::Control,
            label: "Remove Control Rig",
            description: "Delete the control rig. The skeleton and the clips are untouched.",
            keys: &[],
            hints: crate::DESTROY,
            schema: none_schema,
            run: remove,
        },
    ]
}
