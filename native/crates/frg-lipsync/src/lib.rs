pub mod basic;
pub mod clip;
pub mod map;
pub mod wav;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub start: f32,
    pub end: f32,
    pub value: String,
}

pub const EXT_KEY: &str = "lipsync";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub clip: usize,
    #[serde(default)]
    pub name: String,
    pub audio: String,
    #[serde(default)]
    pub offset: f32,
    pub source: String,
    pub cues: Vec<Cue>,
}

pub fn tracks(doc: &frg_core::Document) -> Vec<Track> {
    doc.ext.get(EXT_KEY).and_then(|v| v.get("tracks")).and_then(|t| serde_json::from_value(t.clone()).ok()).unwrap_or_default()
}

pub fn store(doc: &mut frg_core::Document, list: &[Track]) {
    if list.is_empty() {
        doc.ext.remove(EXT_KEY);
    } else {
        doc.ext.insert(EXT_KEY.into(), serde_json::json!({"tracks": list}));
    }
}
