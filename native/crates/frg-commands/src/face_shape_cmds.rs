use frg_facefit::expressions::{self, Expression, JointBind, MorphBind, PRESETS};
use frg_facefit::hybrid;
use frg_facefit::look;
use frg_facefit::mappings;
use frg_facefit::qa;
use frg_facefit::shapes;
use frg_facefit::transfer;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{no_args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn failed(m: String) -> CommandError {
    CommandError::new("face_shapes_failed", m)
}

fn maps_of(s: &Session) -> mappings::Mappings {
    mappings::from_override(s.doc.ext.get("face_mappings"))
}

fn fit_report(f: &transfer::Fitted) -> Value {
    json!({
        "meshes": f.meshes,
        "vertices": f.pos.len(),
        "triangles": f.tris.len(),
        "template_vertices": f.limit,
        "landmarks_used": f.landmarks_used,
        "neck_vertices": f.neck,
        "rms": f.rms,
        "rms_iod": f.rms / f.frame.iod,
        "max": f.max,
        "iod": f.frame.iod,
        "coverage": f.coverage,
        "transfer_covered": f.covered,
        "seconds": f.seconds,
        "warnings": f.warnings,
    })
}

fn fit(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    transfer::invalidate();
    let f = transfer::fit(&s.doc).map_err(failed)?;
    Ok(fit_report(&f))
}

fn generate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "set": {"type": "string", "enum": ["arkit", "all"], "description": "arkit: the 52 ARKit shapes. all: also the ext_ shapes and the 15 viseme_ shapes baked from the viseme table."},
            "replace": {"type": "boolean", "description": "Overwrite morphs that already have the same name. Default false."},
            "profile": {"type": "string", "enum": ["shapes", "hybrid"], "description": "shapes (default) writes every motion as a full shape and leaves the jaw bone at rest. hybrid needs the face rig: the jaw bone opens by a fitted angle and corr_jawOpen carries only the residual, so jawOpen itself is not written (one driver per motion). When the jaw cannot explain the shape the channel stays a full shape and the result says why."},
            "jaw": {
                "type": "object",
                "properties": {
                    "max_degrees": {"type": "number", "description": "Largest jaw angle searched. Default 40."},
                    "min_r2": {"type": "number", "description": "Share of the jawOpen motion the jaw must explain to be used. Default 0.6."},
                    "arc_error_limit": {"type": "number", "description": "Largest half way error against a straight blend, as a share of the mouth width. Default 0.04."},
                    "refine_pivot": {"type": "boolean", "description": "Move the jaw pivot within 10 percent of the head depth when that explains 0.05 more. Default true."},
                    "rotate_coupled": {"type": "boolean", "description": "Hybrid only: store the lower face shapes (mouthClose, jawForward and every shape with half its motion on jaw weighted vertices) turned back by the jaw, so they land where the shape profile puts them while the jaw is open. Default true."},
                    "synthetic_degrees": {"type": "number", "description": "Check aid: adds a rigid jaw opening of this many degrees to the generated jawOpen target before the fit, to see whether the fit recovers it."}
                },
                "additionalProperties": false
            },
            "tongue": {"type": "string", "enum": ["auto", "omit", "pad", "synth"], "description": "tongueOut on a head without a tongue mesh. auto (default) leaves it out when there is no tongue part, omit always leaves it out, pad writes an empty target for tools that list all 52 names, synth adds a small tongue mesh weighted to the four tongue joints with its own tongueOut target (needs face.build at standard tier or full)."},
            "look": {"type": "string", "enum": ["none", "morph"], "description": "morph writes lookUp, lookDown, lookLeft and lookRight morphs that rotate the eyeballs, for VRM look-at of type expression. Needs eyeball parts. Default none."},
            "look_degrees": {"type": "number", "description": "Eyeball rotation of a look morph at weight 1. Default 20."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn generate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let all = a.get("set").and_then(Value::as_str) == Some("all");
    let replace = a.get("replace").and_then(Value::as_bool).unwrap_or(false);
    let started = std::time::Instant::now();
    let want_hybrid = match a.get("profile").and_then(Value::as_str) {
        None | Some("shapes") => false,
        Some("hybrid") => true,
        Some(_) => return Err(bad("profile must be shapes or hybrid")),
    };
    let tongue_mode = match a.get("tongue").and_then(Value::as_str) {
        None | Some("auto") => "auto",
        Some("omit") => "omit",
        Some("pad") => "pad",
        Some("synth") => "synth",
        Some(_) => return Err(bad("tongue must be auto, omit, pad or synth")),
    };
    let want_look = match a.get("look").and_then(Value::as_str) {
        None | Some("none") => false,
        Some("morph") => true,
        Some(_) => return Err(bad("look must be none or morph")),
    };
    let ranged = |v: Option<&Value>, lo: f64, hi: f64, what: &str| -> Result<Option<f64>, CommandError> {
        match v.filter(|x| !x.is_null()) {
            None => Ok(None),
            Some(x) => x.as_f64().filter(|n| (lo..=hi).contains(n)).map(Some).ok_or_else(|| bad(format!("{what} must be a number from {lo} to {hi}"))),
        }
    };
    let look_degrees = ranged(a.get("look_degrees"), 1.0, 60.0, "look_degrees")?.unwrap_or(f64::from(look::DEFAULT_DEGREES)) as f32;
    let mut opts = hybrid::JawOptions::default();
    let mut rotate_coupled = true;
    let synthetic = ranged(a.get("jaw").and_then(|j| j.get("synthetic_degrees")), 0.5, 90.0, "synthetic_degrees")?.map(|x| x as f32);
    if let Some(j) = a.get("jaw").filter(|j| j.is_object()) {
        if let Some(x) = ranged(j.get("max_degrees"), 1.0, 90.0, "max_degrees")? {
            opts.max_degrees = x as f32;
        }
        if let Some(x) = ranged(j.get("min_r2"), 0.0, 1.0, "min_r2")? {
            opts.min_r2 = x as f32;
        }
        if let Some(x) = ranged(j.get("arc_error_limit"), 0.0001, 1.0, "arc_error_limit")? {
            opts.arc_limit = x as f32;
        }
        if let Some(x) = j.get("refine_pivot").and_then(Value::as_bool) {
            opts.refine_pivot = x;
        }
        match j.get("rotate_coupled") {
            None | Some(Value::Null) => {}
            Some(Value::Bool(x)) => rotate_coupled = *x,
            Some(_) => return Err(bad("rotate_coupled must be true or false")),
        }
    }
    let f = transfer::ensure(&s.doc).map_err(failed)?;
    let maps = maps_of(s);
    let mut set = shapes::generate(&f, all, &maps);
    let mut warnings = f.warnings.clone();
    let mut next = s.doc.clone();

    let mut tongue_mesh = Value::Null;
    let mut tongue_mode = tongue_mode;
    if tongue_mode == "synth" {
        match frg_face::synthesize_tongue(&mut next) {
            Ok(r) => tongue_mesh = r,
            Err(e) => {
                warnings.push(format!("tongue was not synthesised: {e}"));
                tongue_mode = "omit";
            }
        }
    }
    let has_tongue = frg_face::state(&next).parts.iter().any(|p| p.role == "tongue");
    let tongue_flag = match tongue_mode {
        "pad" => "padded",
        "omit" => "absent",
        "synth" => "synth",
        _ if has_tongue => "present",
        _ => "absent",
    };
    if tongue_flag == "absent" || tongue_flag == "synth" {
        if let Some(i) = set.names.iter().position(|n| n == "tongueOut") {
            set.names.remove(i);
            set.deltas.remove(i);
        }
        if replace {
            for mi in &f.meshes {
                let mesh = &mut next.meshes[*mi];
                if let Some(i) = mesh.morphs.iter().position(|m| m.name == "tongueOut" && m.positions.iter().all(|p| *p == [0.0; 3])) {
                    mesh.morphs.remove(i);
                    if i < mesh.morph_weights.len() {
                        mesh.morph_weights.remove(i);
                    }
                }
            }
        }
    } else if tongue_flag == "padded" {
        if let Some(i) = set.names.iter().position(|n| n == "tongueOut") {
            set.deltas[i].iter_mut().for_each(|d| *d = glam::Vec3::ZERO);
        }
    }
    if frg_face::state(&next).mouth.as_ref().and_then(|m| m.get("lipsPresent")).and_then(Value::as_bool) == Some(false) {
        let skipped: Vec<String> = set.names.iter().filter(|n| matches!(n.as_str(), "mouthFunnel" | "mouthPucker" | "mouthRollUpper" | "mouthRollLower")).cloned().collect();
        let keep: Vec<bool> = set.names.iter().map(|n| !skipped.contains(n)).collect();
        let mut k = 0;
        set.deltas.retain(|_| {
            k += 1;
            keep[k - 1]
        });
        set.names.retain(|n| !skipped.contains(n));
        if !skipped.is_empty() {
            warnings.push(format!("no lips were found on this mouth, so {} were not generated", skipped.join(", ")));
        }
    }

    let had_hybrid = f.meshes.iter().any(|mi| next.meshes[*mi].morphs.iter().any(|m| m.name == hybrid::RESIDUAL));
    let had_full = f.meshes.iter().any(|mi| next.meshes[*mi].morphs.iter().any(|m| m.name == hybrid::CHANNEL));
    let mut profile_used = if had_hybrid && !replace { "hybrid" } else { "shapes" };
    let mut jaw_report = Value::Null;
    let mut rotated: Vec<hybrid::Coupled> = Vec::new();
    let mut seal: Option<hybrid::Seal> = None;
    let mut jaw_pair: Option<(hybrid::Setup, hybrid::JawResult)> = None;
    if had_hybrid && !replace {
        if let Some(i) = set.names.iter().position(|n| n == hybrid::CHANNEL) {
            set.names.remove(i);
            set.deltas.remove(i);
        }
        if !want_hybrid {
            warnings.push("the document uses the hybrid profile: jawOpen was not written, pass replace true with profile shapes to switch back".into());
        }
    } else if want_hybrid {
        if had_full && !replace {
            warnings.push("jawOpen already exists as a full shape: pass replace true to switch the document to the hybrid profile".into());
        } else {
            match hybrid::setup(&next, &f) {
                Err(e) => warnings.push(format!("hybrid profile was not used: {e}")),
                Ok(setup) => match set.get(hybrid::CHANNEL).cloned() {
                    None => warnings.push("hybrid profile was not used: there is no jawOpen shape".into()),
                    Some(d) => {
                        let d = match synthetic {
                            Some(deg) => {
                                let target = hybrid::synthetic(&setup, &f, &d, deg);
                                if let Some(i) = set.names.iter().position(|n| n == hybrid::CHANNEL) {
                                    set.deltas[i] = target.clone();
                                }
                                target
                            }
                            None => d,
                        };
                        let r = hybrid::fit_jaw(&setup, &f, &d, &opts);
                        if hybrid::convert(&mut set, &r) {
                            profile_used = "hybrid";
                            if rotate_coupled {
                                (rotated, seal) = hybrid::rotate_coupled(&setup, &f, &r, &d, &mut set);
                            }
                        } else if let Some(why) = &r.reason {
                            warnings.push(format!("jawOpen stays a full shape: {why}"));
                        }
                        jaw_pair = Some((setup, r));
                    }
                },
            }
        }
    }
    if profile_used == "hybrid" {
        for mi in &f.meshes {
            let mesh = &mut next.meshes[*mi];
            if mesh.morphs.iter().any(|m| m.name == hybrid::RESIDUAL) {
                continue;
            }
            if let Some(m) = mesh.morphs.iter_mut().find(|m| m.name == hybrid::CHANNEL) {
                m.name = hybrid::RESIDUAL.to_string();
            }
        }
    } else if replace {
        for mi in &f.meshes {
            let mesh = &mut next.meshes[*mi];
            if mesh.morphs.iter().any(|m| m.name == hybrid::CHANNEL) {
                continue;
            }
            if let Some(m) = mesh.morphs.iter_mut().find(|m| m.name == hybrid::RESIDUAL) {
                m.name = hybrid::CHANNEL.to_string();
            }
        }
    }
    let written = shapes::write(&mut next, &f, &set, replace);

    let mut look_report = Value::Null;
    let mut look_written = false;
    if want_look {
        match look::write(&mut next, &f, &set, look_degrees, replace) {
            Ok(w) => {
                look_report = look::report(&w, look_degrees);
                look_written = true;
            }
            Err(e) => warnings.push(format!("look morphs were not written: {e}")),
        }
    }

    let mut channel_names = set.names.clone();
    if profile_used == "hybrid" && !channel_names.iter().any(|n| n == hybrid::RESIDUAL) {
        channel_names.push(hybrid::RESIDUAL.to_string());
    }
    let mut record = match (&jaw_pair, profile_used) {
        (Some((setup, r)), "hybrid") => hybrid::manifest(setup, r, tongue_flag, &channel_names, &rotated.iter().map(|c| c.name.clone()).collect::<Vec<_>>()),
        _ => match hybrid::load(&next).filter(|_| profile_used == "hybrid") {
            Some(mut old) => {
                old["tongue"] = json!(tongue_flag);
                old
            }
            None => hybrid::manifest_shapes(&channel_names, tongue_flag),
        },
    };
    let previous_look = hybrid::load(&s.doc).and_then(|v| v.get("look").cloned());
    if look_written {
        record["look"] = json!({"degrees": look_degrees, "morphs": look::NAMES});
    } else if let Some(l) = previous_look {
        record["look"] = l;
    }
    hybrid::store(&mut next, record.clone());

    let mut fresh = expressions::defaults(&next, &f.meshes, &maps);
    if let Some((joint, axis, angle)) = hybrid::jaw_channel(&next) {
        expressions::apply_hybrid(&mut fresh, &next, &f.meshes, &maps, &joint, axis[0], angle);
    }
    if record.get("look").is_some() {
        let all_meshes: Vec<usize> = (0..next.meshes.len()).collect();
        expressions::bind_look(&mut fresh, &next, &all_meshes);
    }
    if let Some(mi) = tongue_mesh.get("mesh").and_then(Value::as_u64).filter(|_| tongue_flag == "synth") {
        fresh.retain(|e| e.name != "tongueOut");
        fresh.push(expressions::Expression {
            name: "tongueOut".into(),
            kind: "custom".into(),
            preset: None,
            morphs: vec![expressions::MorphBind { mesh: mi as usize, name: "tongueOut".into(), weight: 1.0 }],
            joints: None,
            binary: false,
            override_blink: "none".into(),
            override_look_at: "none".into(),
            override_mouth: "none".into(),
        });
    }
    let merged = expressions::merge(expressions::load(&next), fresh);
    let count = merged.len();
    expressions::store(&mut next, &merged);
    next.dirty = true;
    s.replace("Generate Face Shapes", next);
    if let Some((_, r)) = &jaw_pair {
        jaw_report = json!({
            "channel": hybrid::CHANNEL,
            "driver": if profile_used == "hybrid" { "bone" } else { "shape" },
            "accepted": r.accepted,
            "reason": r.reason,
            "angle_degrees": r.angle,
            "fit_degrees": r.fit_angle,
            "seed_degrees": r.seed,
            "r2": r.r2,
            "r2_seed": r.r2_seed,
            "pivot": r.pivot.to_array(),
            "pivot_moved": r.pivot_moved,
            "arc_error_mm": r.arc_error * 1000.0,
            "arc_error_percent": r.arc_percent,
            "max_error_mm_at_1": r.max_error * 1000.0,
            "seconds": r.seconds,
            "rotated": rotated.iter().map(|c| json!({"name": c.name, "share": c.share, "alone_error_mm": c.alone_error * 1000.0, "with_jaw_error_mm": c.with_jaw_error * 1000.0, "naive_error_mm": c.naive_error * 1000.0})).collect::<Vec<_>>(),
            "coupled_check": seal.map(|s| json!({"neutral_gap_mm": s.neutral * 1000.0, "seal_gap_mm_shapes": s.shapes * 1000.0, "seal_gap_mm_hybrid": s.hybrid * 1000.0, "seal_gap_mm_naive": s.naive * 1000.0})),
        });
    }
    let mut out = summary_of(s);
    out["shapes"] = json!({
        "added": written.added,
        "replaced": written.replaced,
        "skipped": written.skipped,
        "expressions": count,
        "notes": set.notes,
        "fit": fit_report(&f),
        "warnings": warnings,
        "profile_used": profile_used,
        "jaw": jaw_report,
        "drivers": record["channels"].as_object().map(|c| c.iter().map(|(k, v)| (k.clone(), v["driver"].clone())).collect::<serde_json::Map<String, Value>>()),
        "tongue": tongue_flag,
        "tongue_mesh": tongue_mesh,
        "look": look_report,
        "seconds": started.elapsed().as_secs_f32(),
    });
    Ok(out)
}

fn expressions_read(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let list = expressions::load(&s.doc);
    let meshes: Vec<Value> = s.doc.meshes.iter().enumerate().filter(|(_, m)| !m.morphs.is_empty()).map(|(i, m)| json!({"mesh": i, "morphs": m.morphs.iter().map(|x| x.name.clone()).collect::<Vec<_>>()})).collect();
    Ok(json!({"expressions": expressions::to_json(&list), "presets": PRESETS, "meshes": meshes}))
}

fn mode(a: &Value, key: &str) -> Result<String, CommandError> {
    match a.get(key).and_then(Value::as_str) {
        None => Ok("none".into()),
        Some(m @ ("none" | "block" | "blend")) => Ok(m.into()),
        Some(_) => Err(bad(format!("{key} must be none, block or blend"))),
    }
}

fn set_schema() -> Value {
    let modes = json!({"type": "string", "enum": ["none", "block", "blend"]});
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "kind": {"type": "string", "enum": ["preset", "viseme", "custom", "unified"]},
            "preset": {"type": "string", "enum": PRESETS},
            "morphs": {"type": "array", "items": {"type": "object", "properties": {"mesh": {"type": "integer"}, "name": {"type": "string"}, "weight": {"type": "number"}}, "required": ["mesh", "name", "weight"]}},
            "joints": {"type": "array", "items": {"type": "object", "properties": {"joint": {"type": "string"}, "r": {"type": "array", "items": {"type": "number"}}, "t": {"type": "array", "items": {"type": "number"}}}, "required": ["joint"]}},
            "binary": {"type": "boolean"},
            "overrideBlink": modes,
            "overrideLookAt": modes,
            "overrideMouth": modes
        },
        "required": ["name", "morphs"],
        "additionalProperties": false
    })
}

fn expression_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = a.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or_else(|| bad("name must be a non-empty string"))?.to_string();
    let kind = a.get("kind").and_then(Value::as_str).unwrap_or("custom").to_string();
    if kind == "custom" && PRESETS.contains(&name.as_str()) {
        return Err(bad(format!("{name} is a VRM preset name, a custom expression may not reuse it")));
    }
    let preset = a.get("preset").and_then(Value::as_str).map(str::to_string);
    if kind == "preset" && !preset.as_deref().is_some_and(|p| PRESETS.contains(&p)) {
        return Err(bad("a preset expression needs a VRM preset name in preset"));
    }
    let mut morphs = Vec::new();
    for m in a.get("morphs").and_then(Value::as_array).ok_or_else(|| bad("morphs must be an array"))? {
        let mesh = m.get("mesh").and_then(Value::as_u64).ok_or_else(|| bad("a morph bind needs a mesh index"))? as usize;
        let mname = m.get("name").and_then(Value::as_str).ok_or_else(|| bad("a morph bind needs a name"))?;
        let weight = m.get("weight").and_then(Value::as_f64).filter(|w| w.is_finite()).ok_or_else(|| bad("a morph bind needs a weight"))? as f32;
        let have = s.doc.meshes.get(mesh).ok_or_else(|| bad(format!("mesh {mesh} does not exist")))?;
        if !have.morphs.iter().any(|x| x.name == mname) {
            return Err(CommandError::new("not_found", format!("mesh {mesh} has no morph named {mname}")));
        }
        morphs.push(MorphBind { mesh, name: mname.to_string(), weight });
    }
    let joints = match a.get("joints").and_then(Value::as_array) {
        None => None,
        Some(list) => {
            let mut out = Vec::new();
            for j in list {
                let joint = j.get("joint").and_then(Value::as_str).ok_or_else(|| bad("a joint bind needs a joint name"))?.to_string();
                if !s.doc.skeleton.as_ref().is_some_and(|k| k.joints.iter().any(|x| x.name == joint)) {
                    return Err(CommandError::new("not_found", format!("the skeleton has no joint named {joint}")));
                }
                let r = j.get("r").and_then(Value::as_array).filter(|v| v.len() == 4).map(|v| [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap_or(0.0) as f32));
                let t = j.get("t").and_then(Value::as_array).filter(|v| v.len() == 3).map(|v| [0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.0) as f32));
                out.push(JointBind { joint, r, t });
            }
            Some(out)
        }
    };
    let e = Expression {
        name: name.clone(),
        kind,
        preset,
        morphs,
        joints,
        binary: a.get("binary").and_then(Value::as_bool).unwrap_or(false),
        override_blink: mode(a, "overrideBlink")?,
        override_look_at: mode(a, "overrideLookAt")?,
        override_mouth: mode(a, "overrideMouth")?,
    };
    let mut list = expressions::load(&s.doc);
    match list.iter().position(|x| x.name == name) {
        Some(i) => list[i] = e,
        None => list.push(e),
    }
    let mut next = s.doc.clone();
    expressions::store(&mut next, &list);
    next.dirty = true;
    s.replace("Set Expression", next);
    let mut out = summary_of(s);
    out["expressions"] = expressions::to_json(&list);
    Ok(out)
}

fn remove_schema() -> Value {
    json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"], "additionalProperties": false})
}

fn expression_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = a.get("name").and_then(Value::as_str).ok_or_else(|| bad("name must be a string"))?;
    let mut list = expressions::load(&s.doc);
    let before = list.len();
    list.retain(|e| e.name != name);
    if list.len() == before {
        return Err(CommandError::new("not_found", format!("there is no expression named {name}")));
    }
    let mut next = s.doc.clone();
    expressions::store(&mut next, &list);
    next.dirty = true;
    s.replace("Remove Expression", next);
    let mut out = summary_of(s);
    out["expressions"] = expressions::to_json(&list);
    Ok(out)
}

fn qa_run(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let f = transfer::ensure(&s.doc).map_err(failed)?;
    let maps = maps_of(s);
    let mut names = maps.arkit.clone();
    for m in f.meshes.iter().filter_map(|i| s.doc.meshes.get(*i)) {
        for x in &m.morphs {
            if x.name.starts_with("ext_") && !names.contains(&x.name) {
                names.push(x.name.clone());
            }
        }
    }
    if !names.iter().any(|n| n == hybrid::RESIDUAL) {
        names.push(hybrid::RESIDUAL.to_string());
    }
    let mut out = qa::run(&s.doc, &f, &names);
    let record = hybrid::load(&s.doc);
    let mut double: Vec<String> = Vec::new();
    let has = |n: &str| s.doc.meshes.iter().any(|m| m.morphs.iter().any(|x| x.name == n));
    if let Some((joint, _, angle)) = hybrid::jaw_channel(&s.doc) {
        if has(hybrid::CHANNEL) && angle != 0.0 {
            double.push(format!("{} is a full shape while the {joint} bone also opens it", hybrid::CHANNEL));
        }
    } else if has(hybrid::RESIDUAL) {
        double.push(format!("{} is written but the jaw is not the driver of the document", hybrid::RESIDUAL));
    }
    let (skin_side, look_side) = look::eyeball_displacement(&s.doc);
    out["drivers"] = json!({
        "profile": record.as_ref().and_then(|r| r.get("profile")).cloned().unwrap_or(Value::Null),
        "channels": record.as_ref().and_then(|r| r.get("channels")).cloned().unwrap_or(Value::Null),
        "tongue": record.as_ref().and_then(|r| r.get("tongue")).cloned().unwrap_or(Value::Null),
        "look": record.as_ref().and_then(|r| r.get("look")).cloned().unwrap_or(Value::Null),
        "double_driven": double,
        "eyeball_displacement_max": skin_side,
        "look_morph_eyeball_displacement_max": look_side,
    });
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command { id: "face.fit", mcp: "face_fit", group: Group::Face, label: "Fit Face Template", description: "Fit the bundled ICT face template to the face skin by non-rigid ICP (Amberg 2007) started from the landmark correspondences, and cache the correspondence (target vertex to fitted template triangle and barycentric coordinates). Needs face parts and landmarks. Returns the fit residuals.", keys: &[], hints: READ, schema: no_args, run: fit },
        Command { id: "face.shapes.generate", mcp: "face_shapes_generate", group: Group::Face, label: "Generate Face Shapes", description: "Transfer the template expressions to the face skin through the fitted correspondence with local frames, region masks, seam aware delta smoothing and symmetry, write the 52 ARKit morph targets (set all adds ext_ and viseme_ shapes), and write the VRM preset and viseme expressions from the mappings. Existing morphs are kept unless replace is true. Fits first when no fit is cached.", keys: &[], hints: WRITE, schema: generate_schema, run: generate },
        Command { id: "face.expressions", mcp: "face_expressions", group: Group::Face, label: "Face Expressions", description: "The expressions of the document (VRM presets, visemes, custom) with morph and joint binds, plus the VRM preset names and every mesh's morph names.", keys: &[], hints: READ, schema: no_args, run: expressions_read },
        Command { id: "face.expression.set", mcp: "face_expression_set", group: Group::Face, label: "Set Expression", description: "Add or replace an expression by name from morph binds (mesh, name, weight) and optional joint binds. A custom expression may not reuse a VRM preset name.", keys: &[], hints: WRITE, schema: set_schema, run: expression_set },
        Command { id: "face.expression.remove", mcp: "face_expression_remove", group: Group::Face, label: "Remove Expression", description: "Remove an expression by name.", keys: &[], hints: WRITE, schema: remove_schema, run: expression_remove },
        Command { id: "face.qa", mcp: "face_qa", group: Group::Face, label: "Face Shape QA", description: "Per shape maximum delta, symmetry error, region leakage and fold count at weight 1, plus the lip seal (mouthClose with jawOpen) and lid closure (eyeBlink at 1) gaps and the fit residuals.", keys: &[], hints: READ, schema: no_args, run: qa_run },
    ]
}
