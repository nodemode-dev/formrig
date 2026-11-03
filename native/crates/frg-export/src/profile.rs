use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const DATA: &str = include_str!("../assets/profiles.json");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Axes {
    pub axis: String,
    pub unit: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub description: String,
    pub formats: Vec<String>,
    pub format: String,
    pub axis: String,
    pub unit: String,
    pub influences: usize,
    pub influences_allowed: Vec<usize>,
    pub humanoid: String,
    pub pose: Option<String>,
    pub single_root: bool,
    pub extension: String,
    #[serde(default)]
    pub facing: Option<String>,
    #[serde(default)]
    pub root_joint: Option<String>,
    #[serde(default)]
    pub rename: Option<String>,
    #[serde(default)]
    pub name_prefix: Option<String>,
    #[serde(default)]
    pub viseme: Option<String>,
    #[serde(default)]
    pub check_eyes: bool,
    #[serde(default)]
    pub check_jaw: bool,
    #[serde(default)]
    pub height_m: Option<[f64; 2]>,
    #[serde(default)]
    pub vrm_version: Option<String>,
    #[serde(default)]
    pub route: Option<String>,
    #[serde(default)]
    pub fbx: Option<Axes>,
    #[serde(default)]
    pub free: Vec<String>,
    #[serde(default)]
    pub cites: Vec<Value>,
    #[serde(default)]
    pub unverified: Vec<String>,
}

#[derive(Deserialize)]
pub struct Visemes {
    pub slots: Vec<String>,
    pub source_prefix: String,
}

#[derive(Deserialize)]
struct File {
    humanoid_core: Vec<String>,
    visemes: Visemes,
    profiles: Vec<Profile>,
}

static FILE: LazyLock<File> = LazyLock::new(|| serde_json::from_str(DATA).expect("frg-export/assets/profiles.json is valid"));

pub fn list() -> &'static [Profile] {
    &FILE.profiles
}

pub fn find(id: &str) -> Option<&'static Profile> {
    FILE.profiles.iter().find(|p| p.id == id)
}

pub fn humanoid_core() -> &'static [String] {
    &FILE.humanoid_core
}

pub fn visemes() -> &'static Visemes {
    &FILE.visemes
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub format: String,
    pub influences: usize,
    pub axis: String,
    pub unit: String,
    pub embed_anim: bool,
    pub forward: Option<String>,
    pub force: bool,
    pub t_pose: Option<bool>,
    pub pose: String,
    pub a_degrees: f32,
}

impl Resolved {
    pub fn from_options(p: &Profile, options: &Value) -> Result<Resolved, String> {
        let text = |key: &str| options.get(key).and_then(Value::as_str);
        let format = text("format").unwrap_or(&p.format).to_string();
        if !p.formats.contains(&format) {
            return Err(format!("profile {} writes {}, not {format}", p.id, p.formats.join(" or ")));
        }
        let influences = match options.get("influences") {
            None | Some(Value::Null) => p.influences,
            Some(v) => v.as_u64().map(|x| x as usize).filter(|x| p.influences_allowed.contains(x)).ok_or_else(|| format!("influences must be one of {:?} for {}", p.influences_allowed, p.id))?,
        };
        let base = if format == "fbx" { p.fbx.clone().unwrap_or(Axes { axis: p.axis.clone(), unit: p.unit.clone() }) } else { Axes { axis: p.axis.clone(), unit: p.unit.clone() } };
        let mut axis = base.axis;
        let mut unit = base.unit;
        for (key, slot, allowed) in [("axis", &mut axis, &["y_up", "z_up"][..]), ("unit", &mut unit, &["m", "cm"][..])] {
            if let Some(v) = text(key) {
                if !allowed.contains(&v) {
                    return Err(format!("{key} must be one of {}", allowed.join(", ")));
                }
                if v != slot.as_str() {
                    if !p.free.iter().any(|f| f == key) {
                        return Err(format!("profile {} fixes {key} at {slot}", p.id));
                    }
                    *slot = v.to_string();
                }
            }
        }
        let forward = text("forward").map(str::to_string);
        if let Some(f) = &forward {
            if !["x", "-x", "y", "-y", "z", "-z"].contains(&f.as_str()) {
                return Err("forward must be one of x, -x, y, -y, z, -z".into());
            }
        }
        let embed_anim = options.get("embed_anim").and_then(Value::as_bool).unwrap_or(true);
        let force = options.get("force").and_then(Value::as_bool).unwrap_or(false);
        let t_pose = options.get("t_pose").and_then(Value::as_bool);
        for (key, allowed) in [("pose", &["auto", "t", "a", "keep"][..]), ("bake_mode", &["repose", "reorient"][..]), ("axilla", &["auto", "smooth", "fit", "ddm", "helper", "off"][..])] {
            match options.get(key) {
                None | Some(Value::Null) => {}
                Some(Value::String(s)) if allowed.contains(&s.as_str()) => {}
                Some(other) => {
                    let shown = other.as_str().map_or_else(|| other.to_string(), str::to_string);
                    return Err(format!("{key} must be one of {}, not {shown}", allowed.join(", ")));
                }
            }
        }
        if let Some(v) = options.get("axilla_iterations").filter(|v| !v.is_null()) {
            if !v.as_u64().is_some_and(|x| (1..=20).contains(&x)) {
                return Err("axilla_iterations must be a whole number from 1 to 20".into());
            }
        }
        let pose = text("pose").unwrap_or("auto").to_string();
        let a_degrees = options.get("a_degrees").and_then(Value::as_f64).map_or(crate::apose::DEFAULT_DEGREES, |v| v as f32);
        Ok(Resolved { format, influences, axis, unit, embed_anim, forward, force, t_pose, pose, a_degrees })
    }
}
