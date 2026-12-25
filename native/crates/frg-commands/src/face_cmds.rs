use frg_core::Document;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{follow, no_args, Command, CommandError, Group, Session, READ, SET, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn failed(m: String) -> CommandError {
    CommandError::new("face_failed", m)
}

fn failed_mouth(m: String) -> CommandError {
    match m.strip_prefix("mouth_manual: ") {
        Some(rest) => CommandError::new("mouth_manual", rest.to_string()),
        None => failed(m),
    }
}

fn parts(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    frg_face::classify_parts(&mut s.doc).map_err(failed)
}

fn part_set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mesh": {"type": "integer", "description": "Mesh index."},
            "component": {"type": "integer", "description": "Connected component of the mesh. Omit to set every component."},
            "role": {"type": "string", "enum": frg_face::ROLES}
        },
        "required": ["mesh", "role"],
        "additionalProperties": false
    })
}

fn part_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mesh = a.get("mesh").and_then(Value::as_u64).ok_or_else(|| bad("mesh must be an index"))? as usize;
    let role = a.get("role").and_then(Value::as_str).ok_or_else(|| bad("role must be a string"))?;
    let component = a.get("component").and_then(Value::as_u64).map(|c| c as usize);
    let mut doc = s.doc.clone();
    let report = frg_face::set_part(&mut doc, mesh, component, role).map_err(failed)?;
    s.replace("Set face part", doc);
    let mut out = summary_of(s);
    out["part"] = report;
    Ok(out)
}

fn stylized_properties() -> Value {
    json!({
        "stylized": {"type": "string", "enum": ["auto", "off", "force"], "description": "Mouth placement for cartoon, robot and flat faces: three points (both corners and the lower lip middle) from a mouth part or material when the mesh has one, else from head proportions. auto (default) switches to it only when the head has no nose relief to read; force always uses it; off is the profile method only."},
        "min_confidence": {"type": "number", "description": "A stylized mouth below this confidence is not placed; the call answers mouth_manual and the mouth is set by hand with face.landmark.set. Default 0.3."}
    })
}

fn options_of(a: &Value) -> Result<frg_face::LandmarkOptions, CommandError> {
    let stylized = match a.get("stylized").and_then(Value::as_str) {
        None | Some("auto") => frg_face::Stylized::Auto,
        Some("off") => frg_face::Stylized::Off,
        Some("force") => frg_face::Stylized::Force,
        Some(_) => return Err(bad("stylized must be auto, off or force")),
    };
    let min_confidence = match a.get("min_confidence").filter(|x| !x.is_null()) {
        None => 0.3,
        Some(x) => x.as_f64().filter(|n| (0.0..=1.0).contains(n)).ok_or_else(|| bad("min_confidence must be a number from 0 to 1"))?,
    } as f32;
    Ok(frg_face::LandmarkOptions { stylized, min_confidence })
}

fn landmarks_schema() -> Value {
    let mut props = json!({"method": {"type": "string", "enum": ["geometric"], "description": "geometric: from the face skin, the eyeball parts and the midline profile. AI landmarks come from face.landmarks.fuse."}});
    if let (Some(p), Some(e)) = (props.as_object_mut(), stylized_properties().as_object()) {
        for (k, v) in e {
            p.insert(k.clone(), v.clone());
        }
    }
    json!({"type": "object", "properties": props, "required": [], "additionalProperties": false})
}

fn landmarks(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    if a.get("method").and_then(Value::as_str).is_some_and(|m| m != "geometric") {
        return Err(bad("method must be geometric"));
    }
    let mut doc = s.doc.clone();
    if !frg_face::state(&doc).parts.iter().any(|p| p.role == "skin") {
        frg_face::classify_parts(&mut doc).map_err(failed)?;
    }
    let report = frg_face::apply_with(&mut doc, &options_of(a)?).map_err(failed_mouth)?;
    s.replace("Face landmarks", doc);
    let mut out = summary_of(s);
    out["landmarks"] = report;
    Ok(out)
}

fn landmark_set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "enum": frg_face::LANDMARKS},
            "p": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
            "mirror": {"type": "boolean", "description": "Also move the opposite side about the face midline. Default true."}
        },
        "required": ["name", "p"],
        "additionalProperties": false
    })
}

fn landmark_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let name = a.get("name").and_then(Value::as_str).ok_or_else(|| bad("name must be a string"))?;
    let p: Vec<f32> = a.get("p").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default();
    if p.len() != 3 {
        return Err(bad("p must be three numbers"));
    }
    let mirror = a.get("mirror").and_then(Value::as_bool).unwrap_or(true);
    let mut doc = s.doc.clone();
    let report = frg_face::set_landmark(&mut doc, name, [p[0], p[1], p[2]], mirror).map_err(failed)?;
    s.replace("Move face landmark", doc);
    let mut out = summary_of(s);
    out["landmark"] = report;
    Ok(out)
}

fn build_schema() -> Value {
    let mut props = json!({"tier": {"type": "string", "enum": ["core", "standard", "rich"], "description": "core: jaw and two eyes. standard adds eyelids, a 4 joint tongue and teeth. rich adds lip, mouth corner, brow, cheek and nostril joints. Default standard."}});
    if let (Some(p), Some(e)) = (props.as_object_mut(), stylized_properties().as_object()) {
        for (k, v) in e {
            p.insert(k.clone(), v.clone());
        }
    }
    json!({"type": "object", "properties": props, "required": [], "additionalProperties": false})
}

fn build(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let tier = a.get("tier").and_then(Value::as_str).unwrap_or("standard");
    let opts = options_of(a)?;
    let mut doc = s.doc.clone();
    let report = frg_face::build_with(&mut doc, tier, &opts).map_err(failed_mouth)?;
    follow::layers(&s.doc, &mut doc);
    s.replace("Build face rig", doc);
    let mut out = summary_of(s);
    out["face"] = report;
    Ok(out)
}

fn remove(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let mut doc = s.doc.clone();
    let report = frg_face::remove(&mut doc).map_err(failed)?;
    follow::layers(&s.doc, &mut doc);
    s.replace("Remove face rig", doc);
    let mut out = summary_of(s);
    out["face"] = report;
    Ok(out)
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let st = frg_face::state(&s.doc);
    let mut v = serde_json::to_value(&st).map_err(|e| failed(e.to_string()))?;
    v["landmark_names"] = json!(frg_face::LANDMARKS);
    v["built"] = json!(st.tier.is_some());
    Ok(v)
}

fn lookat_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": {"type": "string", "enum": ["bone", "expression"], "description": "bone rotates the two eye joints (default when they exist). expression returns the four VRM look weights (lookUp, lookDown, lookLeft, lookRight, 0 to 1) for a head whose eyes are look morphs; needs face.shapes.generate with look morph. Stored as the VRM look-at type."},
            "target": {"type": ["array", "null"], "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "World point the eyes aim at; null clears it."},
            "range": {"type": "object", "properties": {"yaw": {"type": "number"}, "up": {"type": "number"}, "down": {"type": "number"}}, "additionalProperties": false, "description": "Eye travel limits in degrees. Defaults 35, 25, 30."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn lookat_expression(doc: &Document, target: Option<[f32; 3]>) -> Result<Value, CommandError> {
    let st = frg_face::state(doc);
    let at = |n: &str| st.landmarks.get(n).map(|l| glam::Vec3::from(l.p));
    let mid = match (at("eye_l_center"), at("eye_r_center")) {
        (Some(l), Some(r)) => (l + r) * 0.5,
        _ => return Err(failed("the eye landmarks are missing: run face.landmarks first".into())),
    };
    let degrees = frg_facefit::look::degrees_of(doc);
    let stored = doc.ext.get("vrm").and_then(|v| v.get("lookAt"));
    let map = |key: &str| {
        let r = stored.and_then(|l| l.get(key));
        let input = r.and_then(|x| x.get("inputMaxValue")).and_then(Value::as_f64).map_or(degrees, |x| x as f32);
        let scale = r.and_then(|x| x.get("outputScale")).and_then(Value::as_f64).map_or(1.0, |x| x as f32);
        (input, scale)
    };
    let ranges = [map("rangeMapVerticalUp"), map("rangeMapVerticalDown"), map("rangeMapHorizontalOuter"), map("rangeMapHorizontalOuter")];
    let (yaw, pitch) = match target {
        None => (0.0, 0.0),
        Some(t) => {
            let d = (glam::Vec3::from(t) - mid).try_normalize().ok_or_else(|| bad("the target is at the eyes"))?;
            (d.x.atan2(d.z).to_degrees(), (-d.y).atan2((d.x * d.x + d.z * d.z).sqrt()).to_degrees())
        }
    };
    let w = frg_facefit::look::weights(yaw, pitch, ranges);
    let mut maps = serde_json::Map::new();
    for (k, key) in ["rangeMapVerticalUp", "rangeMapVerticalDown", "rangeMapHorizontalOuter"].iter().enumerate() {
        maps.insert((*key).to_string(), json!({"inputMaxValue": ranges[k].0.max(0.001), "outputScale": ranges[k].1}));
    }
    Ok(json!({
        "type": "expression",
        "expression": {"lookUp": w[0], "lookDown": w[1], "lookLeft": w[2], "lookRight": w[3]},
        "angles": {"yaw_deg": yaw, "pitch_down_deg": pitch},
        "ranges": maps,
        "target": target,
        "joints": {},
    }))
}

fn lookat(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let target = match a.get("target") {
        None | Some(Value::Null) => None,
        Some(t) => {
            let v: Vec<f32> = t.as_array().map(|l| l.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()).unwrap_or_default();
            if v.len() != 3 || v.iter().any(|x| !x.is_finite()) {
                return Err(bad("target must be three numbers or null"));
            }
            Some([v[0], v[1], v[2]])
        }
    };
    let mut doc = s.doc.clone();
    let have_eyes = doc.skeleton.as_ref().is_some_and(|k| k.joints.iter().any(|j| j.name == "leftEye") && k.joints.iter().any(|j| j.name == "rightEye"));
    let asked = match a.get("type").and_then(Value::as_str) {
        None => None,
        Some(t @ ("bone" | "expression")) => Some(t),
        Some(_) => return Err(bad("type must be bone or expression")),
    };
    let has_look = doc.meshes.iter().any(|m| m.morphs.iter().any(|x| x.name == "lookLeft"));
    let kind = asked.unwrap_or(if have_eyes || !has_look { "bone" } else { "expression" });
    if let Some(t) = asked {
        let root = doc.ext.entry("vrm".to_string()).or_insert_with(|| json!({}));
        if !root.is_object() {
            *root = json!({});
        }
        if !root.get("lookAt").is_some_and(Value::is_object) {
            root["lookAt"] = json!({});
        }
        root["lookAt"]["type"] = json!(t);
    }
    if kind == "expression" {
        let report = lookat_expression(&doc, target)?;
        let mut st = frg_face::state(&doc);
        st.lookat.target = target;
        frg_face::store(&mut doc, &st);
        s.replace("Face look-at", doc);
        return Ok(report);
    }
    if let Some(r) = a.get("range").filter(|r| r.is_object()) {
        let mut st = frg_face::state(&doc);
        let mut range = st.lookat.range.clone().unwrap_or(json!({}));
        for k in ["yaw", "up", "down"] {
            if let Some(x) = r.get(k).and_then(Value::as_f64).filter(|x| (0.0..=90.0).contains(x)) {
                range[k] = json!(x);
            }
        }
        st.lookat.range = Some(range);
        frg_face::store(&mut doc, &st);
    }
    let report = frg_face::lookat(&mut doc, target).map_err(failed)?;
    s.replace("Face look-at", doc);
    Ok(report)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "face.build",
            mcp: "face_build",
            group: Group::Face,
            label: "Build Face Rig",
            description: "Adds face joints under head and jaw (jaw, leftEye, rightEye; standard adds eyelids, a four joint tongue and teeth; rich adds lip, mouth corner, brow, cheek and nostril joints) and binds the face parts: eyeballs and teeth rigid, tongue along its chain, lids with a falloff, lips split between head and jaw at the lip seam. Weights outside the head are unchanged, sums stay exact and influence caps are kept. Lid drivers follow the eye pitch. Finds parts and landmarks first when needed; refuses a head without a face. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: build_schema,
            run: build,
        },
        Command {
            id: "face.remove",
            mcp: "face_remove",
            group: Group::Face,
            label: "Remove Face Rig",
            description: "Removes the face joints and their drivers and gives their weights back to the joints they hang from. Parts and landmarks stay. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: no_args,
            run: remove,
        },
        Command {
            id: "face.state",
            mcp: "face_state",
            group: Group::Face,
            label: "Face State",
            description: "Read only. Parts and roles, landmarks with confidence and source, the tier and joints built, and the look-at target and range.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
        Command {
            id: "face.lookat",
            mcp: "face_lookat",
            group: Group::Face,
            label: "Face Look-At",
            description: "Aims both eyes at a world point within the eye travel limits and returns the eye joint rotations as a pose.solve joints override (local rotations by joint index). The lids follow through the face drivers. A null target clears the aim.",
            keys: &[],
            hints: SET,
            schema: lookat_schema,
            run: lookat,
        },
        Command {
            id: "face.parts",
            mcp: "face_parts",
            group: Group::Face,
            label: "Find Face Parts",
            description: "Classifies the head's parts (face skin, eyeballs, teeth, tongue, lashes, brows, hair) from mesh components, names, materials and a sphere fit for eyeballs. Roles set by hand with face.part.set are kept.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: parts,
        },
        Command {
            id: "face.part.set",
            mcp: "face_part_set",
            group: Group::Face,
            label: "Set Face Part",
            description: "Sets the role of a mesh component (skin, eyeball_l, eyeball_r, teeth_upper, teeth_lower, tongue, lashes, brows, hair, other). Undoable.",
            keys: &[],
            hints: SET,
            schema: part_set_schema,
            run: part_set,
        },
        Command {
            id: "face.landmarks",
            mcp: "face_landmarks",
            group: Group::Face,
            label: "Find Face Landmarks",
            description: "Finds the face landmarks geometrically: the eye centres from the eyeball parts (or head proportions), the nose, lips, chin, jaw angles, ears and jaw hinge from the midline profile of the face skin. Landmarks you moved by hand are kept. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: landmarks_schema,
            run: landmarks,
        },
        Command {
            id: "face.landmark.set",
            mcp: "face_landmark_set",
            group: Group::Face,
            label: "Move Face Landmark",
            description: "A user correction of one landmark, mirrored about the face midline unless mirror is false. Undoable.",
            keys: &[],
            hints: SET,
            schema: landmark_set_schema,
            run: landmark_set,
        },
    ]
}
