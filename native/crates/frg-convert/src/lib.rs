use std::collections::BTreeMap;

use frg_core::Document;
use serde_json::Value;

mod apply;
mod detect;
pub mod tables;
mod topo;

pub use apply::{clear_map, detection_json, preserve, rename, rename_joint, set_map};
pub use detect::{detect, Detection, JointMap, Unmapped};

pub const KEY: &str = "convert";

pub fn canonical_slots() -> Vec<String> {
    tables::slots().to_vec()
}

pub fn canonical_map(doc: &Document) -> BTreeMap<String, String> {
    let stored = doc.ext.get(KEY);
    let mut map: BTreeMap<String, String> = match stored.and_then(|v| v.get("map")).and_then(Value::as_object) {
        Some(m) => m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect(),
        None => detect(doc).joints.into_iter().map(|j| (j.joint, j.canonical)).collect(),
    };
    if let Some(user) = stored.and_then(|v| v.get("user")).and_then(Value::as_object) {
        for (joint, v) in user {
            match v.as_str() {
                Some(c) => {
                    map.retain(|_, x| x != c);
                    map.insert(joint.clone(), c.to_string());
                }
                None => {
                    map.remove(joint);
                }
            }
        }
    }
    if let Some(sk) = doc.skeleton.as_ref() {
        let present: std::collections::HashSet<&str> = sk.joints.iter().map(|j| j.name.as_str()).collect();
        map.retain(|k, _| present.contains(k.as_str()));
    }
    map
}
