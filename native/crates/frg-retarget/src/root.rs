use frg_anim::world_at;
use frg_core::{Clip, Document, Track};
use glam::{Mat4, Vec3};
use serde_json::{json, Value};

use crate::chains::EXT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootMode {
    Keep,
    InPlace,
    Extract,
}

impl RootMode {
    pub fn parse(text: &str) -> Option<RootMode> {
        match text {
            "keep" => Some(RootMode::Keep),
            "in_place" => Some(RootMode::InPlace),
            "extract" => Some(RootMode::Extract),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RootCurve {
    pub fps: f32,
    pub times: Vec<f32>,
    pub offsets: Vec<[f32; 3]>,
    pub joint: Option<String>,
    pub distance: f32,
}

impl RootCurve {
    pub fn to_json(&self) -> Value {
        json!({"fps": self.fps, "joint": self.joint, "distance": self.distance, "frames": self.times.len(), "offsets": self.offsets})
    }
}

pub fn apply(doc: &Document, clip: &mut Clip, mode: RootMode) -> Result<Option<RootCurve>, String> {
    if mode == RootMode::Keep {
        return Ok(None);
    }
    let skeleton = doc.skeleton.as_ref().ok_or("the document has no skeleton")?;
    let names: Vec<String> = skeleton.joints.iter().map(|j| j.name.clone()).collect();
    let canon = crate::chains::target_canon(doc, &names);
    let hips = (0..names.len()).find(|j| canon[*j].as_deref() == Some("hips")).ok_or("the skeleton has no hips joint")?;
    let hips_node = skeleton.joints[hips].node;
    let hips_name = names[hips].clone();
    let at = clip.tracks.iter().position(|t| t.joint == hips_name && !t.translations.is_empty()).ok_or("the clip has no hips translation to take root motion from")?;
    let times = clip.tracks[at].times.clone();
    if mode == RootMode::InPlace {
        let carrier = doc.nodes[hips_node].parent.and_then(|pn| skeleton.joints.iter().position(|j| j.node == pn));
        if let Some(rj) = carrier {
            if let Some(track) = clip.tracks.iter_mut().find(|t| t.joint == names[rj] && !t.translations.is_empty()) {
                let rest = doc.nodes[skeleton.joints[rj].node].translation;
                let offsets: Vec<[f32; 3]> = track.translations.iter().map(|t| [t[0] - rest[0], 0.0, t[2] - rest[2]]).collect();
                let distance = offsets.iter().map(|o| Vec3::from(*o).length()).fold(0.0, f32::max);
                track.translations = vec![rest; track.translations.len()];
                return Ok(Some(RootCurve { fps: clip.fps, times: track.times.clone(), offsets, joint: Some(names[rj].clone()), distance }));
            }
        }
    }
    let world: Vec<Vec<Mat4>> = times.iter().map(|t| world_at(doc, Some(clip), *t)).collect::<Result<_, _>>()?;
    let parent_node = doc.nodes[hips_node].parent;
    let base = world[0][hips_node].w_axis.truncate();
    let mut offsets: Vec<[f32; 3]> = Vec::with_capacity(times.len());
    let mut translations: Vec<[f32; 3]> = Vec::with_capacity(times.len());
    for w in &world {
        let p = w[hips_node].w_axis.truncate();
        let delta = Vec3::new(p.x - base.x, 0.0, p.z - base.z);
        offsets.push(delta.to_array());
        let moved = p - delta;
        let local = parent_node.map_or(moved, |pn| w[pn].inverse().transform_point3(moved));
        translations.push(local.to_array());
    }
    let distance = offsets.iter().map(|o| Vec3::from(*o).length()).fold(0.0, f32::max);
    let mut curve = RootCurve { fps: clip.fps, times: times.clone(), offsets: offsets.clone(), joint: None, distance };
    if mode == RootMode::Extract {
        let root = parent_node.and_then(|pn| skeleton.joints.iter().position(|j| j.node == pn));
        if let Some(rj) = root {
            if clip.tracks.iter().any(|t| t.joint == names[rj] && !t.translations.is_empty()) {
                return Err(format!("{} already carries a translation track", names[rj]));
            }
            let rn = skeleton.joints[rj].node;
            let grand = doc.nodes[rn].parent;
            let rest_world = world[0][rn];
            let mut rt: Vec<[f32; 3]> = Vec::with_capacity(times.len());
            for (w, o) in world.iter().zip(&offsets) {
                let target = rest_world.w_axis.truncate() + Vec3::from(*o);
                let local = grand.map_or(target, |g| w[g].inverse().transform_point3(target));
                rt.push(local.to_array());
            }
            clip.tracks.retain(|t| t.joint != names[rj]);
            clip.tracks.push(Track { joint: names[rj].clone(), times: times.clone(), rotations: vec![doc.nodes[rn].rotation; times.len()], translations: rt });
            curve.joint = Some(names[rj].clone());
        }
    }
    clip.tracks[at].translations = translations;
    Ok(Some(curve))
}

pub fn store(doc: &mut Document, clip: &str, curve: &RootCurve) {
    let entry = doc.ext.entry(EXT.to_string()).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    if let Some(map) = entry.as_object_mut() {
        let slot = map.entry("root_motion").or_insert_with(|| json!({}));
        if let Some(m) = slot.as_object_mut() {
            m.insert(clip.to_string(), curve.to_json());
        }
    }
}
