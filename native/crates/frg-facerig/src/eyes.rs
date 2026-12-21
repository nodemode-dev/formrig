use std::collections::BTreeMap;
use std::sync::OnceLock;

use frg_core::{Clip, Document, MorphTrack, Track};
use frg_face::{EyeMotion, EyeSettings, EYE_CHANNELS};
use glam::{Mat4, Quat, Vec3};
use serde_json::{json, Value};

const CHANNELS: &str = include_str!("../data/eye_channels.json");
const LEFT: [&str; 6] = ["lefteye", "leye", "eyel", "eyeleft", "lefteyeball", "eyeballl"];
const RIGHT: [&str; 6] = ["righteye", "reye", "eyer", "eyeright", "righteyeball", "eyeballr"];

type Table = BTreeMap<String, Vec<(String, f32)>>;

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(CHANNELS).unwrap_or_default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Controls,
    Arkit,
}

impl Style {
    fn label(self) -> &'static str {
        match self {
            Style::Controls => "face rig controls",
            Style::Arkit => "ARKit shapes",
        }
    }
}

fn morph_name(style: Style, stem: &str, side: usize) -> Option<String> {
    let l = side == 0;
    match style {
        Style::Controls => Some(format!("{stem}_{}", if l { "l" } else { "r" })),
        Style::Arkit => {
            let cap = if l { "Left" } else { "Right" };
            Some(match stem {
                "lid_close" => format!("eyeBlink{cap}"),
                "lid_widen" => format!("eyeWide{cap}"),
                "lid_tense" => format!("eyeSquint{cap}"),
                "brow_down" => format!("browDown{cap}"),
                "cheek_lift" => format!("cheekSquint{cap}"),
                "eye_up" => format!("eyeLookUp{cap}"),
                "eye_down" => format!("eyeLookDown{cap}"),
                "eye_left" => (if l { "eyeLookOutLeft" } else { "eyeLookInRight" }).to_string(),
                "eye_right" => (if l { "eyeLookInLeft" } else { "eyeLookOutRight" }).to_string(),
                _ => return None,
            })
        }
    }
}

fn is_look(stem: &str) -> bool {
    stem.starts_with("eye_")
}

#[derive(Debug, Clone)]
pub struct MeshWiring {
    pub mesh: usize,
    pub style: Style,
    pub entries: [Vec<(usize, usize, f32)>; 2],
    pub names: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Wiring {
    pub joints: [Option<usize>; 2],
    pub meshes: Vec<MeshWiring>,
    pub warnings: Vec<String>,
}

fn tokens(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_lowercase().replace(['_', '.', '-', ' '], "")
}

fn eye_joint(doc: &Document, wants: &[&str]) -> Option<usize> {
    let sk = doc.skeleton.as_ref()?;
    wants.iter().find_map(|w| sk.joints.iter().position(|j| tokens(&j.name) == *w))
}

pub fn wiring(doc: &Document) -> Wiring {
    let joints = [eye_joint(doc, &LEFT), eye_joint(doc, &RIGHT)];
    let mut warnings = Vec::new();
    let mut meshes = Vec::new();
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        let index: BTreeMap<&str, usize> = mesh.morphs.iter().enumerate().map(|(i, m)| (m.name.as_str(), i)).collect();
        for style in [Style::Controls, Style::Arkit] {
            let mut entries: [Vec<(usize, usize, f32)>; 2] = [Vec::new(), Vec::new()];
            let mut names = Vec::new();
            for (k, channel) in EYE_CHANNELS.iter().enumerate() {
                for (stem, w) in table().get(*channel).map_or(&[][..], |v| v.as_slice()) {
                    if style == Style::Arkit && is_look(stem) && joints.iter().all(Option::is_some) {
                        continue;
                    }
                    for (side, list) in entries.iter_mut().enumerate() {
                        if let Some(name) = morph_name(style, stem, side) {
                            if let Some(&i) = index.get(name.as_str()) {
                                list.push((k, i, *w));
                                if !names.contains(&name) {
                                    names.push(name);
                                }
                            }
                        }
                    }
                }
            }
            if !names.is_empty() {
                meshes.push(MeshWiring { mesh: mi, style, entries, names });
                break;
            }
        }
    }
    if joints.iter().all(Option::is_none) {
        warnings.push("no eye joints were found (names such as leftEye, l_eye); the eyes will not turn".into());
    } else if joints.iter().any(Option::is_none) {
        warnings.push("only one eye joint was found; the other eye will not turn".into());
    }
    if meshes.is_empty() {
        warnings.push("no mesh has lid shapes the eye channels drive (lid_close_l or eyeBlinkLeft); only the eye joints move".into());
    }
    Wiring { joints, meshes, warnings }
}

pub fn target(doc: &Document) -> Value {
    let w = wiring(doc);
    let name = |j: Option<usize>| j.and_then(|j| doc.skeleton.as_ref().map(|s| s.joints[j].name.clone()));
    let ready = w.joints.iter().any(Option::is_some) || !w.meshes.is_empty();
    json!({
        "ready": ready,
        "joints": {"left": name(w.joints[0]), "right": name(w.joints[1])},
        "meshes": w.meshes.iter().map(|m| json!({"mesh": m.mesh, "name": doc.meshes[m.mesh].name, "style": m.style.label(), "morphs": m.names})).collect::<Vec<_>>(),
        "channels": EYE_CHANNELS,
        "settings": settings_json(&EyeSettings::default()),
        "warnings": w.warnings,
    })
}

pub fn settings_json(s: &EyeSettings) -> Value {
    serde_json::to_value(s).unwrap_or(Value::Null)
}

pub fn settings_from(over: &Value) -> Result<EyeSettings, String> {
    let mut base = settings_json(&EyeSettings::default());
    let Some(given) = over.as_object() else {
        return if over.is_null() { Ok(EyeSettings::default()) } else { Err("settings must be an object".into()) };
    };
    let map = base.as_object_mut().ok_or("settings could not be read")?;
    for (k, v) in given {
        if !map.contains_key(k) {
            let known: Vec<&str> = map.keys().map(String::as_str).collect();
            return Err(format!("no eye setting {k} (known: {})", known.join(", ")));
        }
        map.insert(k.clone(), v.clone());
    }
    serde_json::from_value(base).map_err(|e| format!("eye settings: {e}"))
}

pub struct Options {
    pub name: String,
    pub seed: u64,
    pub seconds: f32,
    pub fps: f32,
    pub settings: EyeSettings,
    pub target: Option<Vec3>,
}

pub struct Built {
    pub clip: Clip,
    pub report: Value,
}

fn bind_rotation(doc: &Document, joint: usize) -> Quat {
    let sk = doc.skeleton.as_ref();
    let m = sk.map_or(Mat4::IDENTITY, |s| Mat4::from_cols_array(&s.joints[joint].inverse_bind).inverse());
    m.to_scale_rotation_translation().1.normalize()
}

fn rest_local(doc: &Document, joint: usize) -> Quat {
    let q = doc.skeleton.as_ref().and_then(|s| doc.nodes.get(s.joints[joint].node)).map_or(Quat::IDENTITY, |n| Quat::from_array(n.rotation));
    if q.length_squared() > 0.0 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

pub fn build(doc: &Document, o: &Options) -> Result<Built, String> {
    let w = wiring(doc);
    if w.joints.iter().all(Option::is_none) && w.meshes.is_empty() {
        return Err("this character has no eye joints and no lid shapes to drive; build the face first (face.build) or import a character with eyes".into());
    }
    let frames = (o.seconds * o.fps).round().max(1.0) as usize;
    let dt = 1.0 / o.fps as f64;
    let mut gen = EyeMotion::new(o.seed, o.settings);
    if let Some(p) = o.target {
        let sk = doc.skeleton.as_ref().ok_or("the model has no skeleton")?;
        let world = doc.world_matrices();
        let unit = doc.units.metres_per_unit;
        let at = |j: Option<usize>| j.map(|j| world.get(sk.joints[j].node).map_or(Vec3::ZERO, |m| m.w_axis.truncate() * unit));
        let (Some(l), Some(r)) = (at(w.joints[0]), at(w.joints[1])) else { return Err("following a point needs both eye joints".into()) };
        gen.follow((p * unit).to_array(), [l.to_array(), r.to_array()]);
    }
    let mut times = Vec::with_capacity(frames + 1);
    let mut eyes = Vec::with_capacity(frames + 1);
    for i in 0..=frames {
        let f = gen.advance(if i == 0 { 0.0 } else { dt });
        times.push(i as f32 / o.fps);
        eyes.push(f);
    }
    let duration = *times.last().unwrap_or(&0.0);

    let sk = doc.skeleton.as_ref();
    let mut tracks = Vec::new();
    let mut moved = Vec::new();
    for side in 0..2 {
        let Some(j) = w.joints[side] else { continue };
        let (rest, bind) = (rest_local(doc, j), bind_rotation(doc, j));
        let mut previous: Option<Quat> = None;
        let mut rotations = Vec::with_capacity(times.len());
        for f in &eyes {
            let e = &f.eyes[side];
            let world = Quat::from_rotation_y(e.yaw.to_radians()) * Quat::from_rotation_x(-e.pitch.to_radians());
            let mut q = (rest * bind.inverse() * world * bind).normalize();
            if previous.is_some_and(|p| p.dot(q) < 0.0) {
                q = -q;
            }
            previous = Some(q);
            rotations.push(q.to_array());
        }
        let name = sk.map_or_else(String::new, |s| s.joints[j].name.clone());
        moved.push(name.clone());
        tracks.push(Track { joint: name, times: times.clone(), rotations, translations: Vec::new() });
    }

    let mut morphs = Vec::new();
    let mut driven = Vec::new();
    for mw in &w.meshes {
        let mesh = &doc.meshes[mw.mesh];
        let mut base = mesh.morph_weights.clone();
        base.resize(mesh.morphs.len(), 0.0);
        let touched: Vec<usize> = mw.entries.iter().flatten().map(|(_, i, _)| *i).collect();
        let weights: Vec<Vec<f32>> = eyes
            .iter()
            .map(|f| {
                let mut v = base.clone();
                for i in &touched {
                    v[*i] = 0.0;
                }
                for side in 0..2 {
                    for (k, i, weight) in &mw.entries[side] {
                        v[*i] += f.eyes[side].channels[*k] * weight;
                    }
                }
                for i in &touched {
                    v[*i] = v[*i].clamp(0.0, 1.0);
                }
                v
            })
            .collect();
        driven.push(json!({"mesh": mw.mesh, "style": mw.style.label(), "morphs": mw.names.len()}));
        morphs.push(MorphTrack { mesh: mw.mesh, times: times.clone(), weights });
    }

    let blink = EYE_CHANNELS.iter().position(|c| *c == "lid_close").unwrap_or(4);
    let mut blinks = 0usize;
    let mut was = false;
    let mut peak = 0.0f32;
    let (mut pmin, mut pmax) = (f32::INFINITY, f32::NEG_INFINITY);
    for (i, f) in eyes.iter().enumerate() {
        let closed = f.eyes[0].channels[blink] > 0.5;
        if closed && !was {
            blinks += 1;
        }
        was = closed;
        for e in &f.eyes {
            pmin = pmin.min(e.pupil);
            pmax = pmax.max(e.pupil);
        }
        if i > 0 {
            let p = &eyes[i - 1];
            let d = ((f.eyes[0].yaw - p.eyes[0].yaw).powi(2) + (f.eyes[0].pitch - p.eyes[0].pitch).powi(2)).sqrt();
            peak = peak.max(d * o.fps);
        }
    }
    let minutes = (duration / 60.0).max(1e-6);
    let clip = Clip { name: o.name.clone(), source: "eyes".into(), fps: o.fps, duration, tracks, morphs, ..Clip::default() };
    let report = json!({
        "frames": frames + 1,
        "duration": duration,
        "fps": o.fps,
        "seed": o.seed,
        "following": o.target.is_some(),
        "joints": moved,
        "meshes": driven,
        "blinks": blinks,
        "blinks_per_minute": blinks as f32 / minutes,
        "peak_gaze_speed_deg_s": peak,
        "pupil_range": [pmin, pmax],
        "warnings": w.warnings,
    });
    Ok(Built { clip, report })
}
