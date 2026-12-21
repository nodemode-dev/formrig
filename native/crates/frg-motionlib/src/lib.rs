pub mod pack;
pub mod target;

use frg_core::{Clip as CoreClip, Document};
use frg_motion::{BodyIk, Contacts, IdleOptions, Options, Report};
use glam::Vec3;
use serde_json::{json, Value};

pub use pack::{Filter, Opened, Pack};
pub use target::{name_map, Target};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub stance: bool,
    pub body_ik: bool,
    pub look_at: Option<Vec3>,
    pub in_place: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { stance: true, body_ik: true, look_at: None, in_place: false }
    }
}

#[derive(Debug, Clone)]
pub struct Done {
    pub clip: CoreClip,
    pub report: Value,
}

fn spans(list: &[(usize, usize)]) -> Value {
    Value::Array(list.iter().map(|(a, b)| json!([a, b])).collect())
}

fn report_json(r: &Report, frames: usize) -> Value {
    json!({
        "scale": r.scale,
        "source_pelvis_m": r.source_height,
        "target_pelvis_m": r.target_height,
        "contacts": {"left": spans(&r.contacts[0]), "right": spans(&r.contacts[1])},
        "ankle_miss_mm": r.miss * 1000.0,
        "plant_drift_mm": r.drift * 1000.0,
        "lowered_frames": r.lowered_frames,
        "slots": r.slots,
        "frames": frames,
    })
}

pub fn retarget(doc: &Document, pack: &Pack, entry: &str, name: &str, settings: &Settings) -> Result<(Done, Target), String> {
    let target = Target::from_document(doc)?;
    if !target.missing.is_empty() {
        return Err(format!("the chain map has no joint for {}; set them in Retarget first", target.missing.join(", ")));
    }
    let entry = pack.entry(entry)?;
    let source = pack.clip(entry)?;
    let options = Options { contacts: Contacts::default(), body_ik: settings.body_ik.then(BodyIk::default), stance: settings.stance, look_at: settings.look_at.map(|p| target.goal(p)) };
    let mut done = frg_motion::retarget(&source, pack.map_of(entry)?, &target.skeleton, &target.map, &options)?;
    if settings.in_place {
        let root = done.clip.root();
        if let Some(track) = done.clip.translations.iter_mut().find(|m| m.joint == root) {
            if let Some(start) = track.frames.first().copied() {
                for v in track.frames.iter_mut() {
                    v.x = start.x;
                    v.z = start.z;
                }
            }
        }
    }
    let frames = done.clip.frames;
    let clip = target.to_core(&done.clip, name, &format!("library:{}", entry.name));
    let mut report = report_json(&done.report, frames);
    report["source"] = json!({"name": entry.name, "category": entry.category, "frames": entry.frames, "seconds": entry.seconds, "root_motion": entry.root_motion.as_str()});
    Ok((Done { clip, report }, target))
}

#[derive(Debug, Clone, PartialEq)]
pub struct IdleSettings {
    pub stance: String,
    pub seconds: f32,
    pub fps: f32,
    pub seed: u64,
    pub amount: f32,
}

pub fn stance_names() -> Vec<String> {
    frg_pose::Library::builtin().names().into_iter().map(str::to_string).collect()
}

pub fn idle(doc: &Document, name: &str, s: &IdleSettings) -> Result<(Done, Target), String> {
    let target = Target::from_document(doc)?;
    let library = frg_pose::Library::builtin();
    if library.get(&s.stance).is_none() {
        return Err(format!("there is no stance named {}; stances are {}", s.stance, library.names().join(", ")));
    }
    let options = IdleOptions { seed: s.seed, seconds: s.seconds, fps: s.fps, amount: s.amount, stance: s.stance.clone() };
    let made = frg_motion::idle(&target.skeleton, &library, &options)?;
    let frames = made.frames;
    let clip = target.to_core(&made, name, &format!("idle:{}:{}", s.stance, s.seed));
    let report = json!({"stance": s.stance, "seed": s.seed, "seconds": s.seconds, "fps": s.fps, "amount": s.amount, "frames": frames});
    Ok((Done { clip, report }, target))
}

pub fn crossfade(doc: &Document, source: &CoreClip, name: &str, window: usize) -> Result<(Done, Target), String> {
    let target = Target::from_document(doc)?;
    let clip = target.from_core(source)?;
    let looped = frg_motion::crossfade(&clip, window)?;
    let frames = looped.frames;
    let travel = looped.travel();
    let out = target.to_core(&looped, name, &format!("loop:{}", source.name));
    let report = json!({"window": window, "frames": frames, "seconds": out.duration, "travel_m": [travel.x, travel.z]});
    Ok((Done { clip: out, report }, target))
}
