use frg_anim::Motion;
use frg_core::Document;
use frg_retarget::{Options, PoseMode, RootMode};
use serde_json::{json, Value};

use crate::{args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

pub(crate) fn options_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "contact": {"type": "string", "enum": ["basic", "hysteresis"], "description": "hysteresis: a foot plants below the speed threshold and unplants above 1.5 times it, so no toggling on a steady foot (default basic)."},
            "twist": {"type": "string", "enum": ["auto", "off"], "description": "auto: twist joints between the main joints of a limb get their share of the segment twist after the solve (default auto)."},
            "quadruped": {"type": "string", "enum": ["auto", "off"], "description": "auto: a skeleton with no biped leg chains plants its front and hind legs from the limb reader, hind legs of four joints with the three bone solver (default auto)."},
            "ground_speed": {"type": "number", "description": "Metres per second of forward ground travel added to an in place source (a treadmill walk or run) before the stances are found, so its feet can be planted. 0 or absent leaves the source as it is."},
            "stride": {"type": ["object", "null"], "description": "Stride warp of the planted feet: forwards, splay, sideways (metres), alpha 0 to 1 (identity at 1, 1, 0, 1), travel (default true) scales the hips travel with the stride.", "properties": {"forwards": {"type": "number"}, "splay": {"type": "number"}, "sideways": {"type": "number"}, "alpha": {"type": "number"}, "travel": {"type": "boolean"}}, "additionalProperties": false},
            "feet": {"type": "string", "enum": ["plant", "off"], "description": "plant detects stance frames and solves leg IK so planted feet do not slide (default plant)."},
            "root_motion": {"type": "string", "enum": ["keep", "in_place", "extract"], "description": "keep the hips travel, remove it, or remove it and store it as a root curve (default keep)."},
            "scale": {"description": "auto (leg length ratio) or a number multiplying the root travel and height."},
            "pose": {"type": "string", "enum": ["auto", "t", "a"], "description": "auto aligns each target rest bone to the source rest direction; t or a forces the arms of both rigs to a T or A reference first."},
            "fps": {"type": "number", "description": "Resample the source to this rate first (default: the source rate)."}
        },
        "additionalProperties": false
    })
}

fn source_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "integer", "description": "Index of a clip in the document (anim.list)."},
            "path": {"type": "string", "description": "Absolute path of an FBX, BVH, or AMC/ASF motion."},
            "asf": {"type": "string"},
            "amc": {"type": "string"},
            "fps": {"type": "number", "description": "AMC source rate."}
        },
        "additionalProperties": false
    })
}

fn retarget_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"source": source_schema(), "name": {"type": "string", "description": "Name of the new clip."}, "options": options_schema()},
        "required": ["source"],
        "additionalProperties": false
    })
}

fn batch_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"paths": {"type": "array", "items": {"type": "string"}, "description": "Absolute paths of motion files."}, "options": options_schema()},
        "required": ["paths"],
        "additionalProperties": false
    })
}

fn pose_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"source": source_schema(), "time": {"type": "number", "description": "Seconds into the source."}},
        "required": ["source"],
        "additionalProperties": false
    })
}

fn chain_set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "chain": {"type": "string", "description": "Chain name from anim.retarget.chains."},
            "joints": {"type": ["array", "null"], "items": {"type": "string"}, "description": "Target joint names root to tip; null resets the chain to the automatic mapping."},
            "enabled": {"type": "boolean", "description": "false leaves the chain out of the transfer."}
        },
        "required": ["chain"],
        "additionalProperties": false
    })
}

fn root_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"clip": {"type": "integer"}, "mode": {"type": "string", "enum": ["keep", "in_place", "extract"]}},
        "required": ["clip", "mode"],
        "additionalProperties": false
    })
}

pub(crate) fn parse_options(a: &Value) -> Result<Options, CommandError> {
    let mut o = Options::default();
    let Some(v) = a.get("options").filter(|v| !v.is_null()) else { return Ok(o) };
    if let Some(c) = v.get("contact").and_then(Value::as_str) {
        o.contact = match c {
            "basic" => frg_retarget::Contact::Basic,
            "hysteresis" => frg_retarget::Contact::Hysteresis,
            other => return Err(bad(format!("contact must be basic or hysteresis, got {other}"))),
        };
    }
    for (key, slot) in [("twist", &mut o.twist), ("quadruped", &mut o.quadruped)] {
        if let Some(raw) = v.get(key).filter(|x| !x.is_null()) {
            let t = raw.as_str().ok_or_else(|| bad(format!("{key} must be auto or off")))?;
            *slot = match t {
                "auto" => true,
                "off" => false,
                other => return Err(bad(format!("{key} must be auto or off, got {other}"))),
            };
        }
    }
    if let Some(g) = v.get("ground_speed").filter(|x| !x.is_null()) {
        let x = g.as_f64().filter(|x| x.is_finite() && *x >= 0.0 && *x <= 30.0).ok_or_else(|| bad("ground_speed must be a number of metres per second from 0 to 30"))?;
        o.ground_speed = Some(x as f32);
    }
    if let Some(s) = v.get("stride").filter(|s| s.is_object()) {
        let mut st = frg_retarget::Stride::default();
        let num = |k: &str, d: f32| s.get(k).and_then(Value::as_f64).map_or(d, |x| x as f32);
        st.forwards = num("forwards", st.forwards);
        st.splay = num("splay", st.splay);
        st.sideways = num("sideways", st.sideways);
        st.alpha = num("alpha", st.alpha);
        if !(0.0..=1.0).contains(&st.alpha) {
            return Err(bad("stride alpha must be between 0 and 1"));
        }
        st.travel = s.get("travel").and_then(Value::as_bool).unwrap_or(true);
        if st.forwards <= 0.0 || st.splay < 0.0 {
            return Err(bad("stride forwards must be above 0 and splay must not be negative"));
        }
        o.stride = Some(st);
    }
    if let Some(f) = v.get("feet").and_then(Value::as_str) {
        o.feet = match f {
            "plant" => true,
            "off" => false,
            other => return Err(bad(format!("feet must be plant or off, got {other}"))),
        };
    }
    if let Some(r) = v.get("root_motion").and_then(Value::as_str) {
        o.root = RootMode::parse(r).ok_or_else(|| bad(format!("root_motion must be keep, in_place or extract, got {r}")))?;
    }
    match v.get("scale") {
        Some(Value::Number(n)) => o.scale = n.as_f64().map(|x| x as f32),
        Some(Value::String(s)) if s == "auto" => {}
        Some(Value::Null) | None => {}
        Some(_) => return Err(bad("scale must be auto or a number")),
    }
    if let Some(p) = v.get("pose").and_then(Value::as_str) {
        o.pose = match p {
            "auto" => PoseMode::Auto,
            "t" => PoseMode::T,
            "a" => PoseMode::A,
            other => return Err(bad(format!("pose must be auto, t or a, got {other}"))),
        };
    }
    o.fps = v.get("fps").and_then(Value::as_f64).map(|x| x as f32);
    Ok(o)
}

fn load(doc: &Document, src: &Value) -> Result<(Vec<Motion>, Option<usize>), CommandError> {
    if let Some(i) = src.get("clip").and_then(Value::as_u64) {
        let clip = doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?;
        let m = frg_retarget::motion_from_clip(doc, clip).map_err(|e| CommandError::new("retarget_failed", e))?;
        return Ok((vec![m], Some(i as usize)));
    }
    let path = args::file_path(src, "path", None)?;
    if !std::path::Path::new(&path).exists() {
        return Err(CommandError::new("not_found", format!("{path} does not exist")));
    }
    let companion = ["asf", "amc"].iter().find_map(|k| src.get(*k).and_then(Value::as_str)).map(str::to_string);
    let fps = src.get("fps").and_then(Value::as_f64).map(|v| v as f32);
    let motions = frg_io::import_motions_with(&path, companion.as_deref(), fps).map_err(|e| CommandError::new("import_failed", e))?;
    Ok((motions, None))
}

fn unique(doc: &Document, name: &str) -> String {
    if !doc.clips.iter().any(|c| c.name == name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} {n}")).find(|c| !doc.clips.iter().any(|x| x.name == *c)).unwrap_or_else(|| name.to_string())
}

fn add_motion(next: &mut Document, motion: &Motion, opts: &Options, name: Option<&str>) -> Result<Value, CommandError> {
    let done = frg_retarget::retarget(next, motion, opts).map_err(|e| CommandError::new("retarget_failed", e))?;
    let mut clip = done.clip;
    clip.name = unique(next, name.unwrap_or(&clip.name));
    if let Some(curve) = &done.root {
        if curve.joint.is_none() {
            frg_retarget::store_root_motion(next, &clip.name, curve);
        }
    }
    next.clips.push(clip);
    let index = next.clips.len() - 1;
    let mut report = done.report.to_json();
    report["index"] = json!(index);
    report["name"] = json!(next.clips[index].name);
    if let Some(curve) = &done.root {
        report["root_motion"] = json!({"joint": curve.joint, "distance": curve.distance, "frames": curve.times.len()});
    }
    Ok(report)
}

fn retarget(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let opts = parse_options(a)?;
    let src = a.get("source").ok_or_else(|| bad("source is required"))?;
    if s.doc.skeleton.is_none() {
        return Err(CommandError::new("no_skeleton", "build a skeleton or import a rigged model first"));
    }
    let (motions, source_clip) = load(&s.doc, src)?;
    let name = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty());
    let mut next = s.doc.clone();
    let mut reports = Vec::new();
    for (k, m) in motions.iter().enumerate() {
        let label = match (name, k) {
            (Some(n), 0) => Some(n.to_string()),
            (Some(n), k) => Some(format!("{n} {}", k + 1)),
            _ => None,
        };
        reports.push(add_motion(&mut next, m, &opts, label.as_deref())?);
    }
    next.dirty = true;
    s.replace("Retarget Clip", next);
    let mut out = reports.first().cloned().unwrap_or(Value::Null);
    out["source_clip"] = json!(source_clip);
    out["selected"] = out["index"].clone();
    out["clips"] = Value::Array(reports.iter().map(|r| json!({"index": r["index"], "name": r["name"]})).collect());
    Ok(out)
}

fn batch(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let opts = parse_options(a)?;
    let paths = a.get("paths").and_then(Value::as_array).ok_or_else(|| bad("paths must be an array"))?;
    if s.doc.skeleton.is_none() {
        return Err(CommandError::new("no_skeleton", "build a skeleton or import a rigged model first"));
    }
    let mut next = s.doc.clone();
    let (mut added, mut failed) = (Vec::new(), Vec::new());
    for p in paths {
        let src = json!({"path": p});
        let one = load(&next, &src).and_then(|(motions, _)| {
            let mut rows = Vec::new();
            for m in &motions {
                rows.push(add_motion(&mut next, m, &opts, None)?);
            }
            Ok(rows)
        });
        match one {
            Ok(rows) => {
                for r in rows {
                    added.push(json!({"path": p, "index": r["index"], "name": r["name"], "mapped": r["mapped"], "stats": r["stats"], "slide_mm": r["slide_mm"]}));
                }
            }
            Err(e) => failed.push(json!({"path": p, "error": e.message})),
        }
    }
    if !added.is_empty() {
        next.dirty = true;
        s.replace("Retarget Batch", next);
    }
    Ok(json!({"added": added, "failed": failed, "selected": added.last().map(|r| r["index"].clone())}))
}

fn chains(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let views = frg_retarget::chain_views(&s.doc).map_err(|e| CommandError::new("no_skeleton", e))?;
    Ok(json!({"chains": views.iter().map(|c| json!({"name": c.name, "kind": c.kind, "source": c.source, "target": c.target, "enabled": c.enabled, "edited": c.edited})).collect::<Vec<_>>()}))
}

fn chain_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let chain = args::string(a, "chain")?.to_string();
    let mut next = s.doc.clone();
    if a.get("joints").is_some() {
        let joints = match a.get("joints") {
            Some(Value::Array(list)) => Some(list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()),
            _ => None,
        };
        frg_retarget::set_override(&mut next, &chain, joints).map_err(bad)?;
    }
    if let Some(on) = a.get("enabled").and_then(Value::as_bool) {
        frg_retarget::set_enabled(&mut next, &chain, on).map_err(bad)?;
    }
    next.dirty = true;
    s.replace("Set Retarget Chain", next);
    chains(s, a)
}

fn source_pose(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let src = a.get("source").ok_or_else(|| bad("source is required"))?;
    let (motions, _) = load(&s.doc, src)?;
    let m = motions.first().ok_or_else(|| CommandError::new("import_failed", "the source has no motion"))?;
    let time = a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let joints = frg_retarget::source_pose(m, time);
    Ok(json!({"fps": m.fps, "frames": m.frames, "duration": m.frames.saturating_sub(1) as f32 / m.fps.max(1.0), "joints": joints.iter().map(|(n, p, pos)| json!({"name": n, "parent": p, "position": pos})).collect::<Vec<_>>()}))
}

fn root_motion(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let i = a.get("clip").and_then(Value::as_u64).ok_or_else(|| bad("clip must be a clip index"))? as usize;
    let mode = RootMode::parse(args::string(a, "mode")?).ok_or_else(|| bad("mode must be keep, in_place or extract"))?;
    if i >= s.doc.clips.len() {
        return Err(CommandError::new("bad_index", format!("there is no clip {i}")));
    }
    let mut next = s.doc.clone();
    let mut clip = next.clips[i].clone();
    let curve = frg_retarget::apply_root_motion(&next, &mut clip, mode).map_err(|e| CommandError::new("root_motion_failed", e))?;
    if let Some(c) = &curve {
        if c.joint.is_none() && mode == RootMode::Extract {
            frg_retarget::store_root_motion(&mut next, &clip.name, c);
        }
    }
    next.clips[i] = clip;
    if curve.is_some() {
        next.dirty = true;
        s.replace("Root Motion", next);
    }
    Ok(json!({"mode": args::string(a, "mode")?, "clip": i, "root": curve.map(|c| json!({"joint": c.joint, "distance": c.distance, "frames": c.times.len(), "stored": if mode != RootMode::Extract { "none" } else if c.joint.is_some() { "joint" } else { "ext" }}))}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "anim.retarget",
            mcp: "anim_retarget",
            group: Group::Anim,
            label: "Retarget Clip",
            description: "Chain retarget a motion onto the current skeleton. Source is a document clip ({clip}) or a file ({path}: FBX, BVH, AMC with ASF). Chains (spine, neck, head, arms, legs, fingers, tail) are mapped by canonical names, rest poses are aligned per chain, rotations are transferred as world frame deltas, hips travel and height are scaled by the leg length ratio, and with feet plant the stance frames (height and speed thresholds on the source) hold their position through two bone leg IK with a pelvis drop. Options: feet plant|off, root_motion keep|in_place|extract, scale auto|number, pose auto|t|a, fps. More options: contact basic|hysteresis, twist auto|off (twist joints between limb joints get their share of the segment twist, upper segments 1 - t and lower segments t), quadruped auto|off (front and hind legs of a creature skeleton are planted, four joint hind legs with the three bone solver), stride {forwards, splay, sideways, alpha, travel} (identity at 1, 1, 0, 1). Returns the new clip index (selected), source_clip, mapped counts, chains, scale, stats.foot_slide in mm per foot (keys left and right, or leftFront, leftHind and so on) for the source, before planting and after planting, and contact, twist, legs and stride summaries.",
            keys: &[],
            hints: WRITE,
            schema: retarget_schema,
            run: retarget,
        },
        Command {
            id: "anim.retarget.batch",
            mcp: "anim_retarget_batch",
            group: Group::Anim,
            label: "Retarget Batch",
            description: "Retarget several motion files onto the current skeleton in one undo step. Returns added clips and the files that failed.",
            keys: &[],
            hints: WRITE,
            schema: batch_schema,
            run: batch,
        },
        Command {
            id: "anim.retarget.chains",
            mcp: "anim_retarget_chains",
            group: Group::Anim,
            label: "Retarget Chains",
            description: "The chain map of the current skeleton: per chain the expected source slots (canonical names), the target joints, whether it is enabled and whether it was edited.",
            keys: &[],
            hints: READ,
            schema: crate::no_args,
            run: chains,
        },
        Command {
            id: "anim.retarget.chain.set",
            mcp: "anim_retarget_chain_set",
            group: Group::Anim,
            label: "Set Retarget Chain",
            description: "Replace the target joints of a chain (root to tip), reset it with joints null, or enable or disable it. Stored in ext retarget. Returns the chain map.",
            keys: &[],
            hints: WRITE,
            schema: chain_set_schema,
            run: chain_set,
        },
        Command {
            id: "anim.retarget.source_pose",
            mcp: "anim_retarget_source_pose",
            group: Group::Anim,
            label: "Source Pose",
            description: "World joint positions (source units) with parent indices of a retarget source at a time, for drawing a source ghost. Source is {clip} or {path}.",
            keys: &[],
            hints: READ,
            schema: pose_schema,
            run: source_pose,
        },
        Command {
            id: "anim.root_motion",
            mcp: "anim_root_motion",
            group: Group::Anim,
            label: "Root Motion",
            description: "Remove (in_place) or extract the horizontal hips travel of a clip. Extract writes the travel to a root joint above the hips when the skeleton has one, otherwise to ext retarget root_motion. keep changes nothing.",
            keys: &[],
            hints: WRITE,
            schema: root_schema,
            run: root_motion,
        },
    ]
}
