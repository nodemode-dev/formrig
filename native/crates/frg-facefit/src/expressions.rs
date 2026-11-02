use frg_core::Document;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::mappings::Mappings;
use crate::shapes::viseme_label;

pub const KEY: &str = "expressions";

pub const PRESETS: &[&str] = &[
    "happy", "angry", "sad", "relaxed", "surprised", "aa", "ih", "ou", "ee", "oh", "blink", "blinkLeft", "blinkRight", "lookUp", "lookDown", "lookLeft", "lookRight", "neutral",
];

fn none() -> String {
    "none".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MorphBind {
    pub mesh: usize,
    pub name: String,
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointBind {
    pub joint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<[f32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expression {
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default)]
    pub morphs: Vec<MorphBind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joints: Option<Vec<JointBind>>,
    #[serde(default)]
    pub binary: bool,
    #[serde(default = "none", rename = "overrideBlink")]
    pub override_blink: String,
    #[serde(default = "none", rename = "overrideLookAt")]
    pub override_look_at: String,
    #[serde(default = "none", rename = "overrideMouth")]
    pub override_mouth: String,
}

pub fn load(doc: &Document) -> Vec<Expression> {
    doc.ext.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

pub fn store(doc: &mut Document, list: &[Expression]) {
    if list.is_empty() {
        doc.ext.remove(KEY);
    } else {
        doc.ext.insert(KEY.to_string(), serde_json::to_value(list).unwrap_or(Value::Null));
    }
}

pub fn to_json(list: &[Expression]) -> Value {
    json!(list)
}

fn binds(doc: &Document, meshes: &[usize], weights: &std::collections::BTreeMap<String, f32>) -> Vec<MorphBind> {
    let mut out = Vec::new();
    for mi in meshes {
        let Some(mesh) = doc.meshes.get(*mi) else { continue };
        for (name, w) in weights {
            if mesh.morphs.iter().any(|m| m.name == *name) {
                out.push(MorphBind { mesh: *mi, name: name.clone(), weight: *w });
            }
        }
    }
    out
}

pub fn defaults(doc: &Document, meshes: &[usize], maps: &Mappings) -> Vec<Expression> {
    let mut out = Vec::new();
    for name in PRESETS {
        let Some(w) = maps.preset(name) else { continue };
        let emotion = matches!(*name, "happy" | "angry" | "sad" | "relaxed" | "surprised");
        out.push(Expression {
            name: (*name).to_string(),
            kind: "preset".into(),
            preset: Some((*name).to_string()),
            morphs: binds(doc, meshes, w),
            joints: None,
            binary: false,
            override_blink: if emotion { "blend".into() } else { none() },
            override_look_at: none(),
            override_mouth: if emotion { "blend".into() } else { none() },
        });
    }
    let mut keys: Vec<&String> = maps.visemes.keys().collect();
    keys.sort();
    for key in keys {
        let label = viseme_label(maps, key);
        out.push(Expression {
            name: format!("viseme_{label}"),
            kind: "viseme".into(),
            preset: None,
            morphs: binds(doc, meshes, &maps.visemes[key]),
            joints: None,
            binary: false,
            override_blink: none(),
            override_look_at: none(),
            override_mouth: none(),
        });
    }
    out
}

pub fn merge(existing: Vec<Expression>, fresh: Vec<Expression>) -> Vec<Expression> {
    let mut out: Vec<Expression> = existing.into_iter().filter(|e| e.kind == "custom" || e.kind == "unified").collect();
    let mut all = fresh;
    all.append(&mut out);
    all
}
