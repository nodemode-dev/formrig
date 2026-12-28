use std::collections::{BTreeMap, HashMap, HashSet};

use frg_core::Document;
use serde_json::{json, Map, Value};

use crate::{canonical_map, detect, tables, KEY};

const NAME_KEYS: [&str; 15] = ["joint", "joints", "space", "spaces", "default_space", "before_pin", "next", "parent", "center", "toes", "tip", "attach", "created", "helper", "helpers"];
const SPACE_KEYS: [&str; 4] = ["space", "spaces", "default_space", "before_pin"];
const SPACE_WORDS: [&str; 7] = ["master", "root", "hips", "chest", "head", "ik", "world"];

fn joint_names(doc: &Document) -> Vec<String> {
    doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default()
}

fn stored_object(doc: &Document) -> Map<String, Value> {
    doc.ext.get(KEY).and_then(Value::as_object).cloned().unwrap_or_default()
}

pub fn detection_json(doc: &Document) -> Value {
    let det = detect(doc);
    let effective = canonical_map(doc);
    let by_joint: HashMap<&str, &crate::JointMap> = det.joints.iter().map(|j| (j.joint.as_str(), j)).collect();
    let kinds: HashMap<&str, &'static str> = det.unmapped.iter().map(|u| (u.joint.as_str(), u.kind)).collect();
    let mut joints = Vec::new();
    let mut unmapped = Vec::new();
    for (i, name) in joint_names(doc).iter().enumerate() {
        match effective.get(name) {
            Some(c) => {
                let (conf, via) = match by_joint.get(name.as_str()) {
                    Some(d) if &d.canonical == c => (d.confidence, d.via),
                    _ => (1.0, "map"),
                };
                joints.push(json!({"index": i, "joint": name, "canonical": c, "confidence": (conf * 1000.0).round() / 1000.0, "via": via}));
            }
            None => unmapped.push(json!({"index": i, "joint": name, "kind": kinds.get(name.as_str()).copied().unwrap_or("unknown")})),
        }
    }
    let missing: Vec<&str> = tables::required().iter().copied().filter(|s| !effective.values().any(|v| v == s)).collect();
    let stored = doc.ext.get(KEY).map(|v| json!({"mode": v.get("mode"), "convention": v.get("convention"), "has_map": v.get("map").is_some(), "user": v.get("user").and_then(Value::as_object).map_or(0, Map::len)}));
    json!({
        "convention": det.convention,
        "status": det.status,
        "label": det.label,
        "confidence": (det.confidence * 1000.0).round() / 1000.0,
        "scores": det.scores.iter().take(5).map(|(id, s)| json!({"convention": id, "score": (s * 1000.0).round() / 1000.0})).collect::<Vec<_>>(),
        "joint_count": det.joint_count,
        "mapped": joints.len(),
        "unmapped_count": unmapped.len(),
        "joints": joints,
        "unmapped": unmapped,
        "missing": missing,
        "stored": stored,
    })
}

fn write_state(doc: &mut Document, mode: &str, convention: &str, confidence: f32, map: &BTreeMap<String, String>, user: Value) {
    doc.ext.insert(KEY.to_string(), json!({"version": 1, "mode": mode, "convention": convention, "confidence": (confidence * 1000.0).round() / 1000.0, "map": map, "user": user}));
}

pub fn preserve(doc: &mut Document) -> Result<Value, String> {
    if joint_names(doc).is_empty() {
        return Err("the document has no skeleton".into());
    }
    let det = detect(doc);
    let user = stored_object(doc).remove("user").unwrap_or_else(|| json!({}));
    let map = canonical_map(doc);
    write_state(doc, "preserve", &det.convention, det.confidence, &map, user);
    Ok(json!({"mode": "preserve", "convention": det.convention, "confidence": det.confidence, "mapped": map.len(), "renamed": 0}))
}

fn rewrite(v: &mut Value, ren: &HashMap<String, String>, key: Option<&str>) {
    match v {
        Value::Object(m) => {
            for (k, child) in m.iter_mut() {
                rewrite(child, ren, Some(k));
            }
        }
        Value::Array(a) => {
            for e in a {
                rewrite(e, ren, key);
            }
        }
        Value::String(s) => {
            let Some(k) = key else { return };
            if !NAME_KEYS.contains(&k) || (SPACE_KEYS.contains(&k) && SPACE_WORDS.contains(&s.as_str())) {
                return;
            }
            if let Some(n) = ren.get(s.as_str()) {
                *s = n.clone();
            }
        }
        _ => {}
    }
}

fn swap(v: Option<&mut Value>, ren: &HashMap<String, String>) {
    match v {
        Some(Value::String(s)) => {
            if let Some(n) = ren.get(s.as_str()) {
                *s = n.clone();
            }
        }
        Some(Value::Array(a)) => a.iter_mut().for_each(|e| swap(Some(e), ren)),
        _ => {}
    }
}

fn rename_references(doc: &mut Document, ren: &HashMap<String, String>) {
    for clip in doc.clips.iter_mut() {
        for joint in clip.tracks.iter_mut().map(|t| &mut t.joint).chain(clip.scales.iter_mut().map(|t| &mut t.joint)) {
            if let Some(n) = ren.get(joint.as_str()) {
                *joint = n.clone();
            }
        }
    }
    for (k, v) in doc.ext.iter_mut() {
        if k != KEY && k != "ai" {
            rewrite(v, ren, None);
        }
    }
    if let Some(control) = doc.ext.get_mut("control") {
        for key in ["left", "right", "head"] {
            swap(control.get_mut("eyes").and_then(|e| e.get_mut(key)), ren);
        }
        for piston in control.get_mut("pistons").and_then(Value::as_array_mut).into_iter().flatten() {
            for key in ["body", "rod"] {
                swap(piston.get_mut(key), ren);
            }
        }
        for limb in control.get_mut("limbs").and_then(Value::as_array_mut).into_iter().flatten() {
            for key in ["up_object", "up_object_end"] {
                swap(limb.get_mut("settings").and_then(|s| s.get_mut(key)), ren);
            }
        }
    }
    if let Some(chains) = doc.ext.get_mut("retarget").and_then(|r| r.get_mut("chains")).and_then(Value::as_object_mut) {
        chains.values_mut().for_each(|list| swap(Some(list), ren));
    }
}

pub fn rename_joint(doc: &mut Document, old: &str, new: &str) {
    if old == new {
        return;
    }
    rename_references(doc, &HashMap::from([(old.to_string(), new.to_string())]));
    for part in ["map", "user"] {
        if let Some(names) = doc.ext.get_mut(KEY).and_then(|v| v.get_mut(part)).and_then(Value::as_object_mut) {
            if let Some(slot) = names.remove(old) {
                names.insert(new.to_string(), slot);
            }
        }
    }
}

pub fn rename(doc: &mut Document, target: &str) -> Result<Value, String> {
    let id = if target == "formrig" { "vrm" } else { target };
    let table = tables::table(id).ok_or_else(|| format!("unknown target convention {target}"))?;
    let names = joint_names(doc);
    if names.is_empty() {
        return Err("the document has no skeleton".into());
    }
    let from = detect(doc);
    let map = canonical_map(doc);
    let mut plan: Vec<(String, String, String)> = Vec::new();
    for name in &names {
        if let Some(c) = map.get(name) {
            if let Some(new) = tables::name_for(table, c) {
                if &new != name {
                    plan.push((name.clone(), new, c.clone()));
                }
            }
        }
    }
    let moving: HashSet<&str> = plan.iter().map(|p| p.0.as_str()).collect();
    let staying: HashSet<&str> = names.iter().map(String::as_str).filter(|n| !moving.contains(n)).collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for p in &plan {
        *count.entry(p.1.as_str()).or_default() += 1;
    }
    let mut ren: HashMap<String, String> = HashMap::new();
    let mut skipped = Vec::new();
    for (old, new, c) in &plan {
        if staying.contains(new.as_str()) || count.get(new.as_str()).copied().unwrap_or(0) > 1 {
            skipped.push(json!({"joint": old, "wanted": new, "canonical": c, "reason": "the new name is already used"}));
        } else {
            ren.insert(old.clone(), new.clone());
        }
    }
    if let Some(sk) = doc.skeleton.as_mut() {
        for j in sk.joints.iter_mut() {
            if let Some(n) = ren.get(&j.name) {
                if let Some(node) = doc.nodes.get_mut(j.node) {
                    node.name = n.clone();
                }
                j.name = n.clone();
            }
        }
    }
    rename_references(doc, &ren);
    let user = stored_object(doc).remove("user").unwrap_or_else(|| json!({}));
    let user = match user {
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (ren.get(&k).cloned().unwrap_or(k), v)).collect()),
        other => other,
    };
    let new_map: BTreeMap<String, String> = map.into_iter().map(|(k, v)| (ren.get(&k).cloned().unwrap_or(k), v)).collect();
    write_state(doc, "rename", id, 1.0, &new_map, user);
    Ok(json!({"mode": "rename", "from": from.convention, "target": id, "renamed": ren.len(), "skipped": skipped, "mapped": new_map.len()}))
}

pub fn set_map(doc: &mut Document, joint: &str, canonical: Option<&str>) -> Result<Value, String> {
    if !joint_names(doc).iter().any(|n| n == joint) {
        return Err(format!("no joint named {joint}"));
    }
    if let Some(c) = canonical {
        if !tables::is_slot(c) {
            return Err(format!("{c} is not a canonical humanoid name"));
        }
    }
    let before = canonical_map(doc);
    let displaced = canonical.and_then(|c| before.iter().find(|(j, v)| v.as_str() == c && j.as_str() != joint).map(|(j, _)| j.clone()));
    let mut obj = stored_object(doc);
    if obj.is_empty() {
        obj.insert("version".into(), json!(1));
        obj.insert("mode".into(), json!("auto"));
    }
    let mut user = obj.get("user").and_then(Value::as_object).cloned().unwrap_or_default();
    user.insert(joint.to_string(), canonical.map_or(Value::Null, |c| json!(c)));
    if let Some(d) = &displaced {
        user.insert(d.clone(), Value::Null);
    }
    obj.insert("user".into(), Value::Object(user));
    doc.ext.insert(KEY.to_string(), Value::Object(obj));
    Ok(json!({"joint": joint, "canonical": canonical, "displaced": displaced, "mapped": canonical_map(doc).len()}))
}

pub fn clear_map(doc: &mut Document, joint: Option<&str>) -> Result<Value, String> {
    match joint {
        None => {
            let had = doc.ext.remove(KEY).is_some();
            Ok(json!({"cleared": had, "mapped": canonical_map(doc).len()}))
        }
        Some(j) => set_map(doc, j, None),
    }
}
