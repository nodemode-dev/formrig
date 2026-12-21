use frg_core::{Clip, Document};
use frg_motionlib::{pack, IdleSettings, Opened, Pack, Settings, Target};
use glam::Vec3;
use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn pack_arg() -> Value {
    json!({"type": "string", "description": "Folder of the unpacked form3d-motion pack. Default: the Motion library add-on's folder in the data folder, or the folder named by FORMRIG_MOTION_PACK."})
}

fn open(a: &Value) -> Result<Pack, CommandError> {
    Pack::open(a.get("pack").and_then(Value::as_str)).map_err(|e| match &e {
        Opened::Missing(_) => CommandError::new("not_installed", e.message()),
        Opened::Broken(_) => CommandError::new("pack_invalid", e.message()),
    })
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

fn point(a: &Value, key: &str) -> Result<Option<Vec3>, CommandError> {
    let Some(v) = a.get(key).filter(|v| !v.is_null()) else { return Ok(None) };
    let list = v.as_array().filter(|l| l.len() == 3).ok_or_else(|| bad(format!("{key} must be [x, y, z] in the document's units")))?;
    let mut out = [0.0f32; 3];
    for (k, x) in list.iter().enumerate() {
        out[k] = x.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(format!("{key} must be three numbers")))? as f32;
    }
    Ok(Some(Vec3::from(out)))
}

fn need_skeleton(doc: &Document) -> Result<(), CommandError> {
    if doc.skeleton.as_ref().is_none_or(|s| s.joints.is_empty()) {
        return Err(CommandError::new("no_skeleton", "build a skeleton or import a rigged model first"));
    }
    Ok(())
}

fn library_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "query": {"type": "string", "description": "Words that every clip name must contain."},
            "category": {"type": "string", "description": "A category from this command's categories list: walk, run, idle, sit, talk, gesture, turn, react, pick, stand, other."},
            "performer": {"type": "string", "enum": ["female", "male", "unknown"]},
            "root_motion": {"type": "string", "enum": ["in_place", "ground", "full"], "description": "in_place keeps the clip on the spot, ground travels over the floor, full also travels vertically."},
            "offset": {"type": "integer", "description": "Clips to skip (default 0)."},
            "limit": {"type": "integer", "description": "Clips to return (default 60, at most 500)."},
            "pack": pack_arg()
        },
        "additionalProperties": false
    })
}

fn library(_: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let record = pack::record();
    let base = json!({"version": pack::version(), "bytes": record.get("bytes"), "clips": record.get("clips").and_then(|c| c.get("clips")), "seconds": record.get("clips").and_then(|c| c.get("seconds"))});
    let opened = match open(a) {
        Ok(p) => p,
        Err(e) if e.code == "not_installed" => {
            let mut out = base;
            out["installed"] = json!(false);
            out["message"] = json!(e.message);
            return Ok(out);
        }
        Err(e) => return Err(e),
    };
    let performer = match a.get("performer").and_then(Value::as_str) {
        Some(p) => Some(pack::performer_from(p).ok_or_else(|| bad("performer must be female, male or unknown"))?),
        None => None,
    };
    let limit = match a.get("limit").filter(|v| !v.is_null()) {
        None => 60,
        Some(v) => v.as_u64().filter(|n| (1..=500).contains(n)).ok_or_else(|| bad("limit must be a whole number from 1 to 500"))? as usize,
    };
    let filter = pack::Filter {
        query: a.get("query").and_then(Value::as_str).unwrap_or("").to_string(),
        category: a.get("category").and_then(Value::as_str).map(str::to_string),
        performer,
        root_motion: a.get("root_motion").and_then(Value::as_str).map(str::to_string),
        offset: a.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize,
        limit,
    };
    let (total, page) = opened.filtered(&filter);
    let categories: Vec<Value> = opened.index.categories().iter().map(|c| json!({"name": c, "count": opened.index.entries.iter().filter(|e| e.category == *c).count()})).collect();
    let mut out = base;
    out["installed"] = json!(true);
    out["root"] = json!(opened.root.display().to_string());
    out["total"] = json!(total);
    out["categories"] = json!(categories);
    out["items"] = Value::Array(page.iter().map(|e| pack::entry_json(e)).collect());
    out["notice"] = json!(opened.notice());
    Ok(out)
}

fn record_cmd(_: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let r = pack::record();
    let pick = |k: &str| r.get(k).cloned().unwrap_or(Value::Null);
    Ok(json!({
        "version": pick("version"),
        "tag": pick("tag"),
        "asset": pick("asset"),
        "url": pick("url"),
        "sha256": pick("sha256"),
        "bytes": pick("bytes"),
        "files": r.get("files").and_then(Value::as_object).map_or(0, |f| f.len()),
        "folder": pack::folder_name(),
        "licences": pick("licences"),
        "clips": pick("clips"),
    }))
}

fn target_schema() -> Value {
    no_args()
}

fn target(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    match Target::from_document(&s.doc) {
        Ok(t) => {
            let mut out = t.summary();
            out["stances"] = json!(frg_motionlib::stance_names());
            Ok(out)
        }
        Err(reason) => Ok(json!({"ready": false, "reason": reason, "stances": frg_motionlib::stance_names()})),
    }
}

fn retarget_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "string", "description": "Name of a library clip from motion.library."},
            "name": {"type": "string", "description": "Name of the new document clip (default: the library clip's name)."},
            "stance": {"type": "boolean", "description": "Put planted ankles exactly on the floor in the knee plane without stretching a leg (default true)."},
            "body_ik": {"type": "boolean", "description": "Draw planted ankles to their holds with the full-body IK before the stance pass (default true)."},
            "look_at": {"type": ["array", "null"], "items": {"type": "number"}, "description": "A point, [x, y, z] in the document's units, that the head looks at through the clip."},
            "root_motion": {"type": "string", "enum": ["keep", "in_place"], "description": "in_place removes the hips' horizontal travel from the new clip (default keep)."},
            "pack": pack_arg()
        },
        "required": ["clip"],
        "additionalProperties": false
    })
}

fn land(s: &mut Session, label: &str, mut next: Document, mut clip: Clip) -> Result<Value, CommandError> {
    clip.name = unique(&next, &clip.name);
    let (name, duration, fps, tracks) = (clip.name.clone(), clip.duration, clip.fps, clip.tracks.len());
    next.clips.push(clip);
    let index = next.clips.len() - 1;
    next.dirty = true;
    s.replace(label, next);
    Ok(json!({"index": index, "selected": index, "name": name, "duration": duration, "fps": fps, "tracks": tracks}))
}

fn library_retarget(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(&s.doc)?;
    let wanted = crate::args::string(a, "clip")?.to_string();
    let pack = open(a)?;
    let in_place = match a.get("root_motion").and_then(Value::as_str) {
        None | Some("keep") => false,
        Some("in_place") => true,
        Some(other) => return Err(bad(format!("root_motion must be keep or in_place, got {other}"))),
    };
    let settings = Settings { stance: a.get("stance").and_then(Value::as_bool).unwrap_or(true), body_ik: a.get("body_ik").and_then(Value::as_bool).unwrap_or(true), look_at: point(a, "look_at")?, in_place };
    let name = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&wanted).to_string();
    let (done, target) = frg_motionlib::retarget(&s.doc, &pack, &wanted, &name, &settings).map_err(|e| CommandError::new("retarget_failed", e))?;
    let mut report = done.report;
    let next = s.doc.clone();
    let landed = land(s, "Retarget Library Clip", next, done.clip)?;
    report["index"] = landed["index"].clone();
    report["selected"] = landed["selected"].clone();
    report["name"] = landed["name"].clone();
    report["duration"] = landed["duration"].clone();
    report["warnings"] = json!(target.warnings);
    Ok(report)
}

fn idle_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "stance": {"type": "string", "enum": frg_motionlib::stance_names(), "description": "The stance the idle starts from (default relaxed)."},
            "seconds": {"type": "number", "description": "Length, 2 to 60 seconds (default 12); rounded to whole frames."},
            "fps": {"type": "number", "description": "Frame rate, 10 to 120 (default 30)."},
            "seed": {"type": "integer", "description": "The same seed and settings give the same clip (default 1)."},
            "amount": {"type": "number", "description": "Size of every motion, 0 to 3 (default 1)."},
            "name": {"type": "string", "description": "Name of the new clip (default Idle)."}
        },
        "additionalProperties": false
    })
}

fn idle(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(&s.doc)?;
    let settings = IdleSettings {
        stance: a.get("stance").and_then(Value::as_str).unwrap_or("relaxed").to_string(),
        seconds: number(a, "seconds", 2.0, 60.0)?.unwrap_or(12.0) as f32,
        fps: number(a, "fps", 10.0, 120.0)?.unwrap_or(30.0) as f32,
        seed: a.get("seed").and_then(Value::as_u64).unwrap_or(1),
        amount: number(a, "amount", 0.0, 3.0)?.unwrap_or(1.0) as f32,
    };
    let name = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Idle").to_string();
    let (done, _) = frg_motionlib::idle(&s.doc, &name, &settings).map_err(|e| CommandError::new("idle_failed", e))?;
    let mut report = done.report;
    let next = s.doc.clone();
    let landed = land(s, "Procedural Idle", next, done.clip)?;
    report["index"] = landed["index"].clone();
    report["selected"] = landed["selected"].clone();
    report["name"] = landed["name"].clone();
    report["duration"] = landed["duration"].clone();
    Ok(report)
}

fn loop_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "clip": {"type": "integer", "description": "Index of a clip in the document (anim.list)."},
            "window": {"type": "integer", "description": "Frames crossfaded from the start into the end, 2 to 120 (default 8)."},
            "name": {"type": "string", "description": "Name of the new clip (default: the clip's name followed by loop)."}
        },
        "required": ["clip"],
        "additionalProperties": false
    })
}

fn loop_clip(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(&s.doc)?;
    let i = a.get("clip").and_then(Value::as_u64).ok_or_else(|| bad("clip must be a clip index"))? as usize;
    let source = s.doc.clips.get(i).ok_or_else(|| CommandError::new("bad_index", format!("there is no clip {i}")))?.clone();
    let window = number(a, "window", 2.0, 120.0)?.unwrap_or(8.0) as usize;
    let name = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("{} loop", source.name), str::to_string);
    let (done, _) = frg_motionlib::crossfade(&s.doc, &source, &name, window).map_err(|e| CommandError::new("loop_failed", e))?;
    let mut report = done.report;
    let next = s.doc.clone();
    let landed = land(s, "Loop Clip", next, done.clip)?;
    report["index"] = landed["index"].clone();
    report["selected"] = landed["selected"].clone();
    report["name"] = landed["name"].clone();
    report["source_clip"] = json!(i);
    Ok(report)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "motion.library",
            mcp: "motion_library",
            group: Group::Motion,
            label: "Motion Library",
            description: "List the clips of the motion library (the form3d-motion pack: 471 Microsoft Rocketbox clips, MIT, in walk, run, idle, sit, talk, gesture, turn, react, pick and stand categories) with a name filter, category, performer and root motion filters and paging. Returns installed, version, categories with counts, total, items (name, category, performer, root_motion, fps, frames, seconds) and the pack's notice. When the pack is not installed it returns installed false with its size; install the Motion library add-on (add-ons list) or run ./formrig motion fetch.",
            keys: &[],
            hints: READ,
            schema: library_schema,
            run: library,
        },
        Command {
            id: "motion.library.record",
            mcp: "motion_library_record",
            group: Group::Motion,
            label: "Motion Library Record",
            description: "The form3d-motion pack this build pins: version, download url, SHA-256, byte count, the folder name inside the archive, licences and clip counts. The Motion library add-on downloads exactly this archive and refuses any other.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: record_cmd,
        },
        Command {
            id: "motion.target",
            mcp: "motion_target",
            group: Group::Motion,
            label: "Motion Target",
            description: "How the open character is seen by the motion library: which of the retarget chain map's joints fill the slots (pelvis, spine, neck, head, arms, hands, fingers, legs, feet, toes, jaw, eyes), the slots still missing (the pelvis and both legs are required), the units, the floor found from the feet's skin, and warnings. Returns ready true when a clip can be retargeted, and the stance names the idle accepts.",
            keys: &[],
            hints: READ,
            schema: target_schema,
            run: target,
        },
        Command {
            id: "motion.library.retarget",
            mcp: "motion_library_retarget",
            group: Group::Motion,
            label: "Retarget Library Clip",
            description: "Retarget a library clip onto the open character as a new document clip. Rotations are carried relative to the clip's own bind by joint name through the retarget chain map, chains of different lengths are matched by length fraction, the root's travel is scaled by the ratio of the pelvis heights, foot contacts found on the source are held on the character by a full-body IK (body_ik) and a stance pass (stance) that keeps planted ankles on the floor without stretching a leg; look_at turns the head to a point. Returns index, name, duration, scale, contacts per foot as frame spans, ankle_miss_mm, plant_drift_mm, lowered_frames and warnings.",
            keys: &[],
            hints: WRITE,
            schema: retarget_schema,
            run: library_retarget,
        },
        Command {
            id: "motion.idle",
            mcp: "motion_idle",
            group: Group::Motion,
            label: "Procedural Idle",
            description: "Generate a looping idle clip for the open character from one of the built-in stances: breathing, a slow weight shift, head drift and arm sway, seeded so the same seed gives the same clip, with the feet held where the stance planted them. Returns the new clip's index and name.",
            keys: &[],
            hints: WRITE,
            schema: idle_schema,
            run: idle,
        },
        Command {
            id: "motion.loop",
            mcp: "motion_loop",
            group: Group::Motion,
            label: "Loop Clip",
            description: "Make a looping copy of a document clip: the first window frames are taken off the front and crossfaded into the end, with the hips' horizontal travel blended as velocity so a walk keeps advancing. Returns the new clip's index, name, length and the advance per cycle in metres.",
            keys: &[],
            hints: WRITE,
            schema: loop_schema,
            run: loop_clip,
        },
    ]
}
