use frg_core::{Document, Source, Template, TemplateKind};
use glam::Vec3;
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, follow, no_args, Command, CommandError, Group, Session, READ, SET, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn uint(a: &Value, key: &str) -> Result<usize, CommandError> {
    a.get(key).and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| bad(format!("{key} must be a non-negative integer")))
}

fn vec3(a: &Value, key: &str) -> Result<[f32; 3], CommandError> {
    let list = a.get(key).and_then(Value::as_array).ok_or_else(|| bad(format!("{key} must be [x, y, z]")))?;
    let v: Vec<f32> = list.iter().filter_map(Value::as_f64).map(|x| x as f32).collect();
    if v.len() != 3 || !v.iter().all(|x| x.is_finite()) {
        return Err(bad(format!("{key} must be three finite numbers")));
    }
    Ok([v[0], v[1], v[2]])
}

fn flag(a: &Value, key: &str, fallback: bool) -> bool {
    a.get(key).and_then(Value::as_bool).unwrap_or(fallback)
}

fn need_mesh(s: &Session) -> Result<(), CommandError> {
    if s.doc.meshes.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    Ok(())
}

fn need_template(s: &Session) -> Result<(), CommandError> {
    need_mesh(s)?;
    if s.doc.rig.template.is_none() {
        return Err(CommandError::new("no_template", "choose a template first"));
    }
    Ok(())
}

fn need_skeleton(s: &Session) -> Result<(), CommandError> {
    if s.doc.skeleton.as_ref().is_none_or(|k| k.joints.is_empty()) {
        return Err(CommandError::new("no_skeleton", "build or import a skeleton first"));
    }
    Ok(())
}

fn joint_index(s: &Session, name: &str) -> Option<usize> {
    s.doc.skeleton.as_ref()?.joints.iter().position(|j| j.name == name)
}

fn joint_named(s: &Session, index: usize) -> Option<String> {
    s.doc.skeleton.as_ref()?.joints.get(index).map(|j| j.name.clone())
}

fn name_taken(name: &str) -> CommandError {
    CommandError::new("bad_joint", format!("another joint is already named {name}; joint names must be unique"))
}

fn commit(s: &mut Session, label: &str, mut doc: Document) {
    doc.dirty = true;
    s.replace(label, doc);
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(s.doc.rig.state())
}

fn template_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": {"type": "string", "enum": ["humanoid", "quadruped", "bird", "multileg", "tentacle", "prop", "mechanical"], "description": "Rig template."},
            "fingers": {"type": "integer", "description": "Finger level of detail for humanoids: 0 none, 1 mitten, 3 thumb, index and one group, 5 full hand."},
            "spine": {"type": "integer", "description": "Spine joint count, 1 to 64."},
            "neck": {"type": "integer", "description": "Neck joint count, 1 to 4."},
            "tail": {"type": "integer", "description": "Tail joint count, 0 to 32."},
            "face": {"type": "boolean", "description": "Add the face markers and eye and jaw joints."},
            "digitigrade": {"type": "boolean", "description": "Quadruped: hind legs walk on the toes with a hock (three segments plus paw); off gives plantigrade hind feet."},
            "legs": {"type": "integer", "description": "Multileg: leg pairs along the body, 2 to 8. Mechanical: piston count."},
            "segments": {"type": "integer", "description": "Multileg: segments per leg, 3 or 4. Tentacle: segments, 2 to 64. Mechanical: rigid parts. Prop: sockets."},
            "ears": {"type": "boolean", "description": "Quadruped: add ear joints and markers."},
            "jaw": {"type": "boolean", "description": "Quadruped and bird: add a jaw joint and marker."}
        },
        "required": ["kind"],
        "additionalProperties": false
    })
}

fn template(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_mesh(s)?;
    let kind = TemplateKind::parse(args::string(a, "kind")?).ok_or_else(|| bad("unknown template kind"))?;
    let prev = s.doc.rig.template.filter(|t| t.kind == kind);
    let pick = |key: &str, keep: Option<u8>, fallback: u8| a.get(key).and_then(Value::as_u64).map(|x| x.min(255) as u8).or(keep).unwrap_or(fallback);
    let truth = |key: &str, keep: Option<bool>, fallback: bool| a.get(key).and_then(Value::as_bool).or(keep).unwrap_or(fallback);
    let (neck, tail, legs, segments) = match kind {
        TemplateKind::Quadruped => (2, 6, 0, 0),
        TemplateKind::Bird => (5, 1, 0, 0),
        TemplateKind::Multileg => (1, 0, 3, 3),
        TemplateKind::Tentacle => (1, 0, 0, 8),
        TemplateKind::Mechanical => (1, 0, 0, 3),
        TemplateKind::Prop => (1, 0, 0, 2),
        TemplateKind::Humanoid => (1, 0, 0, 0),
    };
    let t = Template {
        kind,
        fingers: pick("fingers", prev.map(|t| t.fingers), if kind == TemplateKind::Humanoid { 5 } else { 0 }),
        spine: pick("spine", prev.map(|t| t.spine), 3),
        neck: pick("neck", prev.map(|t| t.neck), neck),
        tail: pick("tail", prev.map(|t| t.tail), tail),
        face: truth("face", prev.map(|t| t.face), false),
        digitigrade: truth("digitigrade", prev.map(|t| t.digitigrade), kind == TemplateKind::Quadruped),
        legs: pick("legs", prev.map(|t| t.legs), legs),
        segments: pick("segments", prev.map(|t| t.segments), segments),
        ears: truth("ears", prev.map(|t| t.ears), false),
        jaw: truth("jaw", prev.map(|t| t.jaw), matches!(kind, TemplateKind::Quadruped | TemplateKind::Bird)),
    };
    let mut doc = s.doc.clone();
    frg_rig::apply_template(&mut doc.rig, t);
    commit(s, "Rig template", doc);
    Ok(s.doc.rig.state())
}

fn marker_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "Marker id from rig.state."},
            "position": {"type": ["array", "null"], "description": "[x, y, z] in metres, or null to clear."},
            "mirror": {"type": "boolean", "description": "Also move or skip the mirrored marker. Default true."},
            "skip": {"type": "boolean", "description": "Mark the limb of this marker absent (true) or present (false). A skipped marker is not required and rig.build leaves its joints out."}
        },
        "required": ["id"],
        "additionalProperties": false
    })
}

fn snap_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"id": {"type": "string", "description": "Centre marker id from rig.state."}},
        "required": ["id"],
        "additionalProperties": false
    })
}

fn snap(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_template(s)?;
    let id = args::string(a, "id")?.to_string();
    let mut doc = s.doc.clone();
    let m = doc.rig.marker(&id).ok_or_else(|| CommandError::new("not_found", format!("no marker named {id}")))?;
    if m.mirror.is_some() {
        return Err(bad("only centre markers snap to the symmetry plane"));
    }
    let p = m.position.ok_or_else(|| CommandError::new("no_position", format!("marker {id} has no position")))?;
    let (normal, centre) = frg_rig::symmetry(&doc.rig, Some(&id));
    let snapped = frg_rig::mirror_point(Vec3::from(p), normal, centre).lerp(Vec3::from(p), 0.5).to_array();
    if let Some(m) = doc.rig.markers.iter_mut().find(|m| m.id == id) {
        m.position = Some(snapped);
        m.source = Source::User;
    }
    commit(s, "Snap marker", doc);
    Ok(s.doc.rig.state())
}

fn limbs(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let names: Vec<&str> = s.doc.skeleton.iter().flat_map(|k| k.joints.iter().map(|j| j.name.as_str())).collect();
    let list: Vec<Value> = frg_rig::limbs(&s.doc)
        .into_iter()
        .map(|l| {
            let digitigrade = frg_rig::digitigrade(&l);
            json!({
                "kind": format!("{:?}", l.kind).to_lowercase(),
                "side": l.side.as_str(),
                "name": l.name,
                "digitigrade": digitigrade,
                "joints": l.joints,
                "joint_names": l.joints.iter().map(|j| names.get(*j).copied().unwrap_or("")).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({"limbs": list}))
}

fn marker(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_template(s)?;
    let id = args::string(a, "id")?.to_string();
    let mirror = flag(a, "mirror", true);
    let mut doc = s.doc.clone();
    let partner = doc.rig.marker(&id).ok_or_else(|| CommandError::new("not_found", format!("no marker named {id}")))?.mirror.clone();
    if let Some(skip) = a.get("skip").and_then(Value::as_bool) {
        for key in std::iter::once(id.clone()).chain(partner.clone().filter(|_| mirror)) {
            if let Some(m) = doc.rig.markers.iter_mut().find(|m| m.id == key) {
                m.skip = skip;
            }
        }
        if a.get("position").is_none() {
            commit(s, "Skip marker", doc);
            return Ok(s.doc.rig.state());
        }
    }
    if a.get("position").is_none() {
        return Err(bad("position or skip is required"));
    }
    let place =if a.get("position").is_some_and(Value::is_null) { None } else { Some(vec3(a, "position")?) };
    let plane = frg_rig::symmetry(&doc.rig, Some(&id));
    let set = |doc: &mut Document, key: &str, pos: Option<[f32; 3]>| {
        if let Some(m) = doc.rig.markers.iter_mut().find(|m| m.id == key) {
            m.position = pos;
            m.source = Source::User;
        }
    };
    set(&mut doc, &id, place);
    if let (true, Some(other)) = (mirror, partner) {
        let mirrored = place.map(|p| frg_rig::mirror_point(Vec3::from(p), plane.0, plane.1).to_array());
        set(&mut doc, &other, mirrored);
    }
    commit(s, "Move marker", doc);
    Ok(s.doc.rig.state())
}

fn only_missing_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"only_missing": {"type": "boolean", "description": "Only fill markers that have no position. User placed markers are never overwritten."}},
        "required": [],
        "additionalProperties": false
    })
}

fn guess(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_template(s)?;
    let (rig, confidence) = frg_rig::guess(&s.doc, flag(a, "only_missing", false)).map_err(|e| CommandError::new("guess_failed", e))?;
    let mut doc = s.doc.clone();
    doc.rig = rig;
    commit(s, "Guess markers", doc);
    let mut out = s.doc.rig.state();
    let map: serde_json::Map<String, Value> = confidence.into_iter().map(|(k, v)| (k, json!((v * 1000.0).round() / 1000.0))).collect();
    out["confidence"] = Value::Object(map);
    Ok(out)
}

fn side_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"from": {"type": "string", "enum": ["left", "right"], "description": "Side to copy from."}},
        "required": ["from"],
        "additionalProperties": false
    })
}

fn symmetrize(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_template(s)?;
    let from = args::string(a, "from")?;
    let want = if from == "left" { frg_core::Side::Left } else { frg_core::Side::Right };
    let mut doc = s.doc.clone();
    let plane = frg_rig::symmetry(&doc.rig, None);
    let copies: Vec<(String, [f32; 3], Source)> = doc
        .rig
        .markers
        .iter()
        .filter(|m| m.side == want)
        .filter_map(|m| Some((m.mirror.clone()?, frg_rig::mirror_point(Vec3::from(m.position?), plane.0, plane.1).to_array(), m.source)))
        .collect();
    for (id, pos, source) in copies {
        if let Some(m) = doc.rig.markers.iter_mut().find(|m| m.id == id) {
            m.position = Some(pos);
            m.source = source;
        }
    }
    commit(s, "Symmetrize markers", doc);
    Ok(s.doc.rig.state())
}

fn build_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "bind": {"type": "string", "enum": ["provisional", "none"], "description": "provisional binds every vertex rigidly to its nearest bone; none leaves the mesh unskinned."},
            "replace_skin": {"type": "boolean", "description": "Replace a skin that did not come from a provisional bind."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn build(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_template(s)?;
    let provisional = a.get("bind").and_then(Value::as_str) != Some("none");
    let mut doc = s.doc.clone();
    frg_rig::build(&mut doc, provisional, flag(a, "replace_skin", false)).map_err(|(code, m)| CommandError::new(code, m))?;
    doc.skin_locks.clear();
    doc.ext.remove(follow::LAYERS);
    follow::clips(&s.doc, &mut doc);
    commit(s, "Build skeleton", doc);
    Ok(summary_of(s))
}

fn index_schema(extra: Value, required: &[&str]) -> Value {
    let mut props = json!({"index": {"type": "integer", "description": "Joint index in the skeleton."}});
    if let (Some(p), Some(e)) = (props.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            p.insert(k.clone(), v.clone());
        }
    }
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn move_schema() -> Value {
    index_schema(
        json!({"position": {"type": "array", "description": "[x, y, z] world position in metres."}, "mirror": {"type": "boolean", "description": "Also move the mirrored joint. Default true."}}),
        &["index", "position"],
    )
}

fn joint_move(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    frg_rig::joint_move(&mut doc, uint(a, "index")?, vec3(a, "position")?, flag(a, "mirror", true)).map_err(|e| CommandError::new("bad_joint", e))?;
    follow::clips(&s.doc, &mut doc);
    commit(s, "Move joint", doc);
    Ok(summary_of(s))
}

fn add_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "parent": {"type": "integer", "description": "Parent joint index."},
            "name": {"type": "string", "description": "New joint name."},
            "position": {"type": "array", "description": "[x, y, z] world position in metres."}
        },
        "required": ["parent", "name", "position"],
        "additionalProperties": false
    })
}

fn joint_add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    let name = args::string(a, "name")?.trim().to_string();
    if name.is_empty() {
        return Err(bad("name must not be empty"));
    }
    if joint_index(s, &name).is_some() {
        return Err(name_taken(&name));
    }
    frg_rig::joint_add(&mut doc, uint(a, "parent")?, &name, vec3(a, "position")?).map_err(|e| CommandError::new("bad_joint", e))?;
    commit(s, "Add joint", doc);
    Ok(summary_of(s))
}

fn remove_schema() -> Value {
    index_schema(json!({}), &["index"])
}

fn joint_remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    let index = uint(a, "index")?;
    frg_rig::joint_remove(&mut doc, index).map_err(|e| CommandError::new("bad_joint", e))?;
    doc.skin_locks = doc.skin_locks.iter().filter(|j| **j != index).map(|j| if *j > index { j - 1 } else { *j }).collect();
    follow::layers_without(&s.doc, &mut doc, index);
    follow::clips(&s.doc, &mut doc);
    commit(s, "Remove joint", doc);
    Ok(summary_of(s))
}

fn rename_schema() -> Value {
    index_schema(json!({"name": {"type": "string", "description": "New joint name."}}), &["index", "name"])
}

fn joint_rename(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    let (index, name) = (uint(a, "index")?, args::string(a, "name")?.trim());
    let old = joint_named(s, index);
    if joint_index(s, name).is_some_and(|i| i != index) {
        return Err(name_taken(name));
    }
    frg_rig::joint_rename(&mut doc, index, name).map_err(|e| CommandError::new("bad_joint", e))?;
    if let Some(old) = old.filter(|n| joint_index(s, n) == Some(index)) {
        frg_convert::rename_joint(&mut doc, &old, name);
    }
    commit(s, "Rename joint", doc);
    Ok(summary_of(s))
}

fn reparent_schema() -> Value {
    index_schema(json!({"parent": {"type": "integer", "description": "New parent joint index."}}), &["index", "parent"])
}

fn joint_reparent(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    frg_rig::joint_reparent(&mut doc, uint(a, "index")?, uint(a, "parent")?).map_err(|e| CommandError::new("bad_joint", e))?;
    follow::clips(&s.doc, &mut doc);
    commit(s, "Reparent joint", doc);
    Ok(summary_of(s))
}

fn mirror(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mut doc = s.doc.clone();
    frg_rig::mirror_joints(&mut doc, args::string(a, "from")? == "left").map_err(|e| CommandError::new("bad_joint", e))?;
    follow::clips(&s.doc, &mut doc);
    commit(s, "Mirror joints", doc);
    Ok(summary_of(s))
}

fn roll_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"mode": {"type": "string", "enum": ["auto", "world_up", "plane"], "description": "auto uses the limb plane for limbs and world up elsewhere."}},
        "required": ["mode"],
        "additionalProperties": false
    })
}

fn roll(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let mode = match args::string(a, "mode")? {
        "world_up" => frg_rig::RollMode::WorldUp,
        "plane" => frg_rig::RollMode::Plane,
        _ => frg_rig::RollMode::Auto,
    };
    let mut doc = s.doc.clone();
    frg_rig::roll(&mut doc, mode).map_err(|e| CommandError::new("bad_joint", e))?;
    follow::clips(&s.doc, &mut doc);
    commit(s, "Roll joints", doc);
    Ok(summary_of(s))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "rig.template",
            mcp: "rig_template",
            group: Group::Rig,
            label: "Choose Rig Template",
            description: "Choose the rig template (humanoid, quadruped, bird, multileg, tentacle, prop, mechanical) with finger level, spine, neck and tail counts and the face option. Fills the marker list and keeps positions of markers that stay. Returns rig.state.",
            keys: &[],
            hints: WRITE,
            schema: template_schema,
            run: template,
        },
        Command {
            id: "rig.state",
            mcp: "rig_state",
            group: Group::Rig,
            label: "Rig State",
            description: "The rig template, stage, markers (position, side, mirror partner, required, source) and whether the skin is provisional.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
        Command {
            id: "rig.marker",
            mcp: "rig_marker",
            group: Group::Rig,
            label: "Place Marker",
            description: "Set or clear a marker position (metres, Y up). With mirror the partner marker is placed across the symmetry plane. Returns rig.state.",
            keys: &[],
            hints: SET,
            schema: marker_schema,
            run: marker,
        },
        Command {
            id: "rig.snap",
            mcp: "rig_snap",
            group: Group::Rig,
            label: "Snap Marker To Centre",
            description: "Move a centre marker onto the symmetry plane (the plane through the left and right pairs). Returns rig.state.",
            keys: &[],
            hints: SET,
            schema: snap_schema,
            run: snap,
        },
        Command {
            id: "rig.limbs",
            mcp: "rig_limbs",
            group: Group::Rig,
            label: "List Limbs",
            description: "The limbs of the current skeleton recognised by name and topology: kind, side, name, digitigrade flag and joint indices root to tip.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: limbs,
        },
        Command {
            id: "rig.guess",
            mcp: "rig_guess",
            group: Group::Rig,
            label: "Guess Markers",
            description: "Place markers from the mesh geometry with a confidence per marker (0 to 1). Humanoid is measured from cross sections; quadruped and bird are best effort. Never overwrites user placed markers. Returns rig.state plus confidence.",
            keys: &[],
            hints: WRITE,
            schema: only_missing_schema,
            run: guess,
        },
        Command {
            id: "rig.symmetrize",
            mcp: "rig_symmetrize",
            group: Group::Rig,
            label: "Symmetrize Markers",
            description: "Copy the markers of one side onto the other across the symmetry plane. Returns rig.state.",
            keys: &[],
            hints: WRITE,
            schema: side_schema,
            run: symmetrize,
        },
        Command {
            id: "rig.build",
            mcp: "rig_build",
            group: Group::Rig,
            label: "Build Skeleton",
            description: "Build the skeleton from the markers with canonical joint names. bind provisional skins every vertex rigidly to its nearest bone. A mesh that already has a real skin needs replace_skin, otherwise the error is has_skin. Returns doc.summary.",
            keys: &[],
            hints: WRITE,
            schema: build_schema,
            run: build,
        },
        Command {
            id: "rig.joint.move",
            mcp: "rig_joint_move",
            group: Group::Rig,
            label: "Move Joint",
            description: "Move a joint to a world position, aiming its parent bone at it. With mirror the counterpart joint moves across the symmetry plane. Returns doc.summary.",
            keys: &[],
            hints: SET,
            schema: move_schema,
            run: joint_move,
        },
        Command {
            id: "rig.joint.add",
            mcp: "rig_joint_add",
            group: Group::Rig,
            label: "Add Joint",
            description: "Add a joint under a parent at a world position. Returns doc.summary.",
            keys: &[],
            hints: WRITE,
            schema: add_schema,
            run: joint_add,
        },
        Command {
            id: "rig.joint.remove",
            mcp: "rig_joint_remove",
            group: Group::Rig,
            label: "Remove Joint",
            description: "Remove a joint; its children move to its parent and its skin weights go to the parent. Returns doc.summary.",
            keys: &[],
            hints: WRITE,
            schema: remove_schema,
            run: joint_remove,
        },
        Command {
            id: "rig.joint.rename",
            mcp: "rig_joint_rename",
            group: Group::Rig,
            label: "Rename Joint",
            description: "Rename a joint. Clips, controls, drivers, springs and retarget chains that use it follow. A name another joint has is refused with bad_joint. Returns doc.summary.",
            keys: &[],
            hints: SET,
            schema: rename_schema,
            run: joint_rename,
        },
        Command {
            id: "rig.joint.reparent",
            mcp: "rig_joint_reparent",
            group: Group::Rig,
            label: "Reparent Joint",
            description: "Move a joint under another joint, keeping its world position. Returns doc.summary.",
            keys: &[],
            hints: SET,
            schema: reparent_schema,
            run: joint_reparent,
        },
        Command {
            id: "rig.mirror",
            mcp: "rig_mirror",
            group: Group::Rig,
            label: "Mirror Joints",
            description: "Mirror the joints of one side onto their counterparts on the other side (matched by left/right name). Returns doc.summary.",
            keys: &[],
            hints: WRITE,
            schema: side_schema,
            run: mirror,
        },
        Command {
            id: "rig.roll",
            mcp: "rig_roll",
            group: Group::Rig,
            label: "Recompute Roll",
            description: "Recompute joint orientation: auto (limb plane for limbs, world up elsewhere), world_up or plane. Returns doc.summary.",
            keys: &[],
            hints: WRITE,
            schema: roll_schema,
            run: roll,
        },
    ]
}
