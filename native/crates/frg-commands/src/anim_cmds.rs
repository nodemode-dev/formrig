use frg_core::{Clip, Document};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, no_args, Command, CommandError, Group, Session, READ, WRITE};

fn list_of(doc: &Document) -> Vec<Value> {
    doc.clips
        .iter()
        .enumerate()
        .map(|(index, c)| json!({"index": index, "name": c.name, "source": c.source, "fps": c.fps, "duration": c.duration, "tracks": c.tracks.len()}))
        .collect()
}

fn with_clips(s: &Session) -> Value {
    let mut out = summary_of(s);
    out["clips"] = Value::Array(list_of(&s.doc));
    out
}

fn unique(doc: &Document, name: &str) -> String {
    if !doc.clips.iter().any(|c| c.name == name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} {n}")).find(|c| !doc.clips.iter().any(|x| x.name == *c)).unwrap_or_else(|| name.to_string())
}

pub(crate) fn separate_names(doc: &mut Document) {
    for i in 1..doc.clips.len() {
        let name = doc.clips[i].name.clone();
        if doc.clips[..i].iter().any(|c| c.name == name) {
            doc.clips[i].name = unique(doc, &name);
        }
    }
}

fn index_arg(s: &Session, a: &Value) -> Result<usize, CommandError> {
    let i = a.get("index").and_then(Value::as_u64).ok_or_else(|| CommandError::new("bad_args", "index must be a non-negative integer"))? as usize;
    if i >= s.doc.clips.len() {
        return Err(CommandError::new("bad_index", format!("there is no clip {i}; the document has {}", s.doc.clips.len())));
    }
    Ok(i)
}

fn import_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "Absolute path of an FBX with animation, a BVH file, an AMC motion (its ASF skeleton is looked up beside it) or an ASF skeleton (then give amc)."},
            "asf": {"type": "string", "description": "Absolute path of the ASF skeleton for an AMC path, when it is not beside it."},
            "amc": {"type": "string", "description": "Absolute path of the AMC motion for an ASF path."},
            "fps": {"type": "number", "description": "Source frame rate of an AMC motion (default 120, the CMU rate); the clip is resampled to 30."},
            "plant": {"type": "boolean", "description": "Use the chain retargeter with foot planting so stance feet do not slide (default true). false uses the plain joint by joint transfer."},
            "options": crate::retarget_cmds::options_schema()
        },
        "required": ["path"],
        "additionalProperties": false
    })
}

fn index_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"index": {"type": "integer", "description": "Clip index from anim.list."}},
        "required": ["index"],
        "additionalProperties": false
    })
}

fn rename_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"index": {"type": "integer", "description": "Clip index from anim.list."}, "name": {"type": "string", "description": "New clip name."}},
        "required": ["index", "name"],
        "additionalProperties": false
    })
}

fn pose_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "integer", "description": "Clip index; the rest pose when absent."},
            "time": {"type": "number", "description": "Seconds into the clip."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn import(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "path", None)?;
    if !std::path::Path::new(&path).exists() {
        return Err(CommandError::new("not_found", format!("{path} does not exist")));
    }
    if s.doc.skeleton.is_none() {
        return Err(CommandError::new("no_skeleton", "build a skeleton (rig.build) or import a rigged model before importing a clip"));
    }
    let mut companion: Option<String> = None;
    for key in ["asf", "amc"] {
        if a.get(key).is_some_and(|v| !v.is_null()) {
            let other = args::file_path(a, key, None)?;
            if !std::path::Path::new(&other).exists() {
                return Err(CommandError::new("not_found", format!("{other} does not exist")));
            }
            companion = Some(other);
        }
    }
    let fps = a.get("fps").and_then(Value::as_f64).map(|v| v as f32);
    let motions = frg_io::import_motions_with(&path, companion.as_deref(), fps).map_err(|e| CommandError::new("import_failed", e))?;
    let plant = a.get("plant").and_then(Value::as_bool).unwrap_or(true);
    let opts = crate::retarget_cmds::parse_options(a)?;
    let mut next = s.doc.clone();
    let mut mapped = 0;
    let mut unmapped: Vec<String> = Vec::new();
    let mut method = "legacy";
    let mut stats = Value::Null;
    for (k, motion) in motions.iter().enumerate() {
        let planted = if plant { frg_retarget::retarget(&next, motion, &opts).ok() } else { None };
        let (mut clip, m, u): (Clip, usize, Vec<String>) = match planted {
            Some(done) => {
                if k == 0 {
                    method = if done.report.planted { "plant" } else { "transfer" };
                    let json = done.report.to_json();
                    stats = json!({"foot_slide": json["stats"]["foot_slide"], "slide_mm": json["slide_mm"], "pelvis_drop_mm": json["pelvis_drop_mm"], "scale": json["scale"], "contact": json["contact"], "twist": json["twist"], "legs": json["legs"], "stride": json["stride"]});
                }
                (done.clip, done.report.mapped, done.report.unmapped)
            }
            None => {
                let done = frg_anim::retarget(&next, motion).map_err(|e| CommandError::new("retarget_failed", e))?;
                (done.clip, done.mapped, done.unmapped)
            }
        };
        clip.name = unique(&next, &clip.name);
        next.clips.push(clip);
        if k == 0 {
            mapped = m;
            unmapped = u;
        }
    }
    next.dirty = true;
    s.replace("Import Clip", next);
    Ok(json!({"clips": list_of(&s.doc), "mapped": mapped, "unmapped": unmapped, "method": method, "stats": stats}))
}

fn rom(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let clip = frg_anim::range_of_motion(&s.doc).map_err(|e| CommandError::new("rom_failed", e))?;
    let mut next = s.doc.clone();
    next.clips.retain(|c| c.name != frg_anim::ROM_NAME);
    next.clips.push(clip);
    next.dirty = true;
    s.replace("Range of Motion", next);
    Ok(with_clips(s))
}

fn list(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(json!({"clips": list_of(&s.doc)}))
}

fn remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let i = index_arg(s, a)?;
    let mut next = s.doc.clone();
    next.clips.remove(i);
    next.dirty = true;
    s.replace("Remove Clip", next);
    Ok(with_clips(s))
}

fn rename(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let i = index_arg(s, a)?;
    let name = args::string(a, "name")?.trim().to_string();
    if name.is_empty() {
        return Err(CommandError::new("bad_args", "name must not be empty"));
    }
    let mut next = s.doc.clone();
    if next.clips[i].name != name {
        let first = next.clips.iter().position(|c| c.name == next.clips[i].name) == Some(i);
        let old = std::mem::take(&mut next.clips[i].name);
        let name = unique(&next, &name);
        let mut tracks = frg_lipsync::tracks(&next);
        if first && !old.is_empty() && tracks.iter().any(|t| t.name == old) {
            tracks.iter_mut().filter(|t| t.name == old).for_each(|t| t.name = name.clone());
            frg_lipsync::store(&mut next, &tracks);
        }
        next.clips[i].name = name;
    }
    next.dirty = true;
    s.replace("Rename Clip", next);
    Ok(with_clips(s))
}

fn pose(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let clip = match a.get("clip").and_then(Value::as_u64) {
        Some(i) => Some(s.doc.clips.get(i as usize).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?),
        None => None,
    };
    let time = a.get("time").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let positions = frg_anim::joint_positions(&s.doc, clip, time).map_err(|e| CommandError::new("pose_failed", e))?;
    let names: Vec<&str> = s.doc.skeleton.iter().flat_map(|k| k.joints.iter().map(|j| j.name.as_str())).collect();
    Ok(json!({"joints": names.iter().zip(positions).map(|(n, p)| json!({"name": n, "position": p})).collect::<Vec<_>>()}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "anim.import",
            mcp: "anim_import",
            group: Group::Anim,
            label: "Import Clip",
            description: "Import an animation from an FBX (ufbx, animation only files allowed), a BVH file or a CMU style ASF skeleton with an AMC motion (an AMC path finds its ASF beside it, or give asf or amc; read at 120 fps unless fps is given, resampled to 30, lengths in metres, the clip starts at the origin with its lowest foot on the floor) and retarget it to the current skeleton with the chain retargeter (names mapped from Mixamo, Xsens, CMU and identical names, world frame rotation deltas, hips travel scaled by leg length) and foot planting unless plant is false; a skeleton the chain retargeter rejects falls back to the plain joint transfer. Returns the clip list, the mapped joint count, the unmapped source names, the method (plant, transfer or legacy) and the foot slide numbers in millimetres.",
            keys: &[],
            hints: WRITE,
            schema: import_schema,
            run: import,
        },
        Command {
            id: "anim.rom",
            mcp: "anim_rom",
            group: Group::Anim,
            label: "Range of Motion Clip",
            description: "Generate a Range of motion clip for the current skeleton: shoulder raise and forward, elbow 140, wrist 70, hip flexion 100 and abduction 45, knee 130, spine bend 30, neck turn 60 each way. Replaces an earlier one. Returns doc.summary plus the clip list.",
            keys: &[],
            hints: WRITE,
            schema: no_args,
            run: rom,
        },
        Command {
            id: "anim.list",
            mcp: "anim_list",
            group: Group::Anim,
            label: "List Clips",
            description: "The clips of the document: index, name, source, fps, duration and track count.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: list,
        },
        Command {
            id: "anim.remove",
            mcp: "anim_remove",
            group: Group::Anim,
            label: "Remove Clip",
            description: "Remove a clip by index. Returns doc.summary plus the clip list.",
            keys: &[],
            hints: WRITE,
            schema: index_schema,
            run: remove,
        },
        Command {
            id: "anim.rename",
            mcp: "anim_rename",
            group: Group::Anim,
            label: "Rename Clip",
            description: "Rename a clip by index. Returns doc.summary plus the clip list.",
            keys: &[],
            hints: WRITE,
            schema: rename_schema,
            run: rename,
        },
        Command {
            id: "anim.pose",
            mcp: "anim_pose",
            group: Group::Anim,
            label: "Sample Pose",
            description: "World positions of every skeleton joint (metres) at a time of a clip, or at rest when no clip is given.",
            keys: &[],
            hints: READ,
            schema: pose_schema,
            run: pose,
        },
    ]
}
