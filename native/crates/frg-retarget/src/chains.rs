use std::collections::HashMap;

use frg_anim::{canonical, detect};
use frg_core::Document;
use serde_json::{json, Value};

pub const EXT: &str = "retarget";

#[derive(Debug, Clone)]
pub struct Chain {
    pub name: String,
    pub kind: &'static str,
    pub slots: Vec<String>,
    pub joints: Vec<usize>,
    pub edited: bool,
}

pub fn canon_names(names: &[String]) -> Vec<Option<String>> {
    let conv = detect(names);
    names.iter().map(|n| canonical(n, conv)).collect()
}

pub fn target_canon(doc: &Document, names: &[String]) -> Vec<Option<String>> {
    let map = frg_convert::canonical_map(doc);
    let base = canon_names(names);
    names.iter().enumerate().map(|(i, n)| map.get(n).cloned().or_else(|| base[i].clone().filter(|c| !map.values().any(|v| v == c)))).collect()
}

fn definitions() -> Vec<(String, &'static str, Vec<String>)> {
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = vec![
        ("spine".to_string(), "spine", list(&["spine", "chest", "upperChest"])),
        ("neck".to_string(), "neck", list(&["neck"])),
        ("head".to_string(), "head", list(&["head"])),
        ("jaw".to_string(), "jaw", list(&["jaw"])),
    ];
    for side in ["left", "right"] {
        let sided = |parts: &[&str]| parts.iter().map(|p| format!("{side}{p}")).collect::<Vec<_>>();
        out.push((format!("{side}Arm"), "arm", sided(&["Shoulder", "UpperArm", "LowerArm", "Hand"])));
        out.push((format!("{side}Leg"), "leg", sided(&["UpperLeg", "LowerLeg", "Foot", "Toes"])));
        out.push((format!("{side}Eye"), "eye", sided(&["Eye"])));
        for finger in ["Thumb", "Index", "Middle", "Ring", "Little"] {
            let stages: &[&str] = if finger == "Thumb" { &["Metacarpal", "Proximal", "Distal"] } else { &["Proximal", "Intermediate", "Distal"] };
            let slots = stages.iter().map(|s| format!("{side}{finger}{s}")).collect();
            out.push((format!("{side}{finger}"), "finger", slots));
        }
    }
    out
}

pub fn chain_names() -> Vec<String> {
    let mut v: Vec<String> = definitions().into_iter().map(|d| d.0).collect();
    v.push("tail".into());
    v
}

fn index_of(canon: &[Option<String>]) -> HashMap<&str, usize> {
    let mut map = HashMap::new();
    for (i, c) in canon.iter().enumerate() {
        if let Some(c) = c {
            map.entry(c.as_str()).or_insert(i);
        }
    }
    map
}

pub fn overrides(doc: &Document) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    if let Some(map) = doc.ext.get(EXT).and_then(|v| v.get("chains")).and_then(Value::as_object) {
        for (k, v) in map {
            if let Some(list) = v.as_array() {
                out.insert(k.clone(), list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
            }
        }
    }
    out
}

pub fn disabled(doc: &Document) -> Vec<String> {
    doc.ext.get(EXT).and_then(|v| v.get("disabled")).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

pub fn set_enabled(doc: &mut Document, chain: &str, enabled: bool) -> Result<(), String> {
    if !chain_names().iter().any(|n| n == chain) {
        return Err(format!("unknown chain {chain}; chains are {}", chain_names().join(", ")));
    }
    let mut list = disabled(doc);
    list.retain(|c| c != chain);
    if !enabled {
        list.push(chain.to_string());
    }
    let entry = doc.ext.entry(EXT.to_string()).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    entry.as_object_mut().ok_or("bad retarget settings")?.insert("disabled".into(), json!(list));
    Ok(())
}

pub fn set_override(doc: &mut Document, chain: &str, joints: Option<Vec<String>>) -> Result<(), String> {
    if !chain_names().iter().any(|n| n == chain) {
        return Err(format!("unknown chain {chain}; chains are {}", chain_names().join(", ")));
    }
    if let Some(list) = &joints {
        let names: Vec<&str> = doc.skeleton.iter().flat_map(|s| s.joints.iter().map(|j| j.name.as_str())).collect();
        if let Some(bad) = list.iter().find(|j| !names.contains(&j.as_str())) {
            return Err(format!("the skeleton has no joint named {bad}"));
        }
    }
    let entry = doc.ext.entry(EXT.to_string()).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    let chains = entry.as_object_mut().ok_or("bad retarget settings")?.entry("chains").or_insert_with(|| json!({}));
    let map = chains.as_object_mut().ok_or("bad retarget chains")?;
    match joints {
        Some(list) => {
            map.insert(chain.to_string(), json!(list));
        }
        None => {
            map.remove(chain);
        }
    }
    Ok(())
}

pub fn target_chains(doc: &Document, names: &[String], canon: &[Option<String>]) -> Vec<Chain> {
    let by_canon = index_of(canon);
    let by_name: HashMap<&str, usize> = names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let edits = overrides(doc);
    let mut out = Vec::new();
    for (name, kind, slots) in definitions() {
        let (joints, edited) = match edits.get(&name) {
            Some(list) => (list.iter().filter_map(|n| by_name.get(n.as_str()).copied()).collect(), true),
            None => (slots.iter().filter_map(|s| by_canon.get(s.as_str()).copied()).collect::<Vec<_>>(), false),
        };
        out.push(Chain { name, kind, slots, joints, edited });
    }
    let off = disabled(doc);
    let tail: Vec<usize> = match edits.get("tail") {
        Some(list) => list.iter().filter_map(|n| by_name.get(n.as_str()).copied()).collect(),
        None => frg_rig::limbs(doc).into_iter().find(|l| l.kind == frg_rig::LimbKind::Tail).map(|l| l.joints).unwrap_or_default(),
    };
    out.push(Chain { name: "tail".into(), kind: "tail", slots: Vec::new(), joints: tail, edited: edits.contains_key("tail") });
    out.into_iter().map(|mut c| {
        if off.contains(&c.name) {
            c.joints.clear();
        }
        c
    }).collect()
}

pub fn source_chain(chain: &Chain, plain_names: &[String], canon: &[Option<String>], order: &[usize]) -> Vec<usize> {
    if chain.kind == "tail" {
        let mut v: Vec<usize> = order.iter().copied().filter(|j| plain_names[*j].starts_with("tail")).collect();
        v.dedup();
        return v;
    }
    let by_canon = index_of(canon);
    chain.slots.iter().filter_map(|s| by_canon.get(s.as_str()).copied()).collect()
}
