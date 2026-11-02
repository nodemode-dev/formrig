use frg_facefit::expressions::{self, Expression, JointBind, MorphBind, PRESETS};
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
            "profile": {"type": "string", "enum": ["shapes", "hybrid"], "description": "shapes writes every motion as a shape. hybrid is not implemented and writes shapes."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn generate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let all = a.get("set").and_then(Value::as_str) == Some("all");
    let replace = a.get("replace").and_then(Value::as_bool).unwrap_or(false);
    let started = std::time::Instant::now();
    let f = transfer::ensure(&s.doc).map_err(failed)?;
    let maps = maps_of(s);
    let set = shapes::generate(&f, all, &maps);
    let mut next = s.doc.clone();
    let written = shapes::write(&mut next, &f, &set, replace);
    let fresh = expressions::defaults(&next, &f.meshes, &maps);
    let merged = expressions::merge(expressions::load(&next), fresh);
    let count = merged.len();
    expressions::store(&mut next, &merged);
    next.dirty = true;
    s.replace("Generate Face Shapes", next);
    let mut warnings = f.warnings.clone();
    if a.get("profile").and_then(Value::as_str) == Some("hybrid") {
        warnings.push("hybrid profile is not implemented, shapes were written".into());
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
    Ok(qa::run(&s.doc, &f, &names))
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
