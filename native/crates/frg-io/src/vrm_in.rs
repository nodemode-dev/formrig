use std::collections::{BTreeMap, HashMap, HashSet};

use frg_core::Document;
use serde_json::{json, Map, Value};

const V0_PRESETS: [(&str, &str); 17] = [
    ("joy", "happy"),
    ("angry", "angry"),
    ("sorrow", "sad"),
    ("fun", "relaxed"),
    ("a", "aa"),
    ("i", "ih"),
    ("u", "ou"),
    ("e", "ee"),
    ("o", "oh"),
    ("blink", "blink"),
    ("blink_l", "blinkLeft"),
    ("blink_r", "blinkRight"),
    ("lookup", "lookUp"),
    ("lookdown", "lookDown"),
    ("lookleft", "lookLeft"),
    ("lookright", "lookRight"),
    ("neutral", "neutral"),
];

fn root_json(bytes: &[u8]) -> Option<Value> {
    let json: Vec<u8> = match gltf::Glb::from_slice(bytes) {
        Ok(g) => g.json.to_vec(),
        Err(_) => bytes.to_vec(),
    };
    serde_json::from_slice(&json).ok()
}

fn index(v: Option<&Value>) -> Option<usize> {
    v.and_then(Value::as_u64).map(|x| x as usize)
}

fn num(v: Option<&Value>, default: f64) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(default)
}

fn vec3(v: Option<&Value>, default: [f64; 3]) -> [f64; 3] {
    match v.and_then(Value::as_array) {
        Some(a) if a.len() == 3 => [num(a.first(), default[0]), num(a.get(1), default[1]), num(a.get(2), default[2])],
        _ => default,
    }
}

fn joint_names(doc: &Document) -> HashMap<usize, String> {
    let mut out = HashMap::new();
    if let Some(sk) = doc.skeleton.as_ref() {
        for j in &sk.joints {
            out.entry(j.node).or_insert_with(|| j.name.clone());
        }
    }
    out
}

fn below(doc: &Document, anc: usize, node: usize) -> bool {
    let mut at = node;
    for _ in 0..=doc.nodes.len() {
        match doc.nodes.get(at).and_then(|n| n.parent) {
            Some(p) if p == anc => return true,
            Some(p) => at = p,
            None => return false,
        }
    }
    false
}

fn unique(name: String, taken: &mut HashSet<String>) -> String {
    let mut out = name.clone();
    let mut k = 2;
    while !taken.insert(out.clone()) {
        out = format!("{name}_{k}");
        k += 1;
    }
    out
}

fn store_humanoid(doc: &mut Document, pairs: Vec<(String, usize)>, notes: &mut Vec<String>) {
    let names = joint_names(doc);
    let valid: HashSet<String> = crate::vrm::slots().into_iter().collect();
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut skipped = 0usize;
    for (slot, node) in pairs {
        match names.get(&node) {
            Some(joint) if valid.contains(&slot) && !map.contains_key(joint) && !map.values().any(|s| *s == slot) => {
                map.insert(joint.clone(), slot);
            }
            _ => skipped += 1,
        }
    }
    if skipped > 0 {
        notes.push(format!("{skipped} humanoid bone(s) in the file point at nodes that are not skeleton joints or repeat a bone, and were not kept"));
    }
    if !map.is_empty() && !doc.ext.contains_key("convert") {
        doc.ext.insert("convert".into(), json!({"version": 1, "mode": "preserve", "convention": "vrm", "map": map, "user": {}}));
    }
}

fn store_expressions(doc: &mut Document, list: Vec<Value>) {
    if !list.is_empty() && !doc.ext.contains_key("expressions") {
        doc.ext.insert("expressions".into(), Value::Array(list));
    }
}

fn expression(name: &str, preset: Option<&str>, binary: bool, morphs: Vec<Value>, modes: [String; 3]) -> Value {
    let mut e = Map::new();
    e.insert("name".into(), json!(name));
    e.insert("kind".into(), json!(if preset.is_some() { "preset" } else { "custom" }));
    if let Some(p) = preset {
        e.insert("preset".into(), json!(p));
    }
    e.insert("morphs".into(), Value::Array(morphs));
    e.insert("binary".into(), json!(binary));
    for (k, m) in ["overrideBlink", "overrideLookAt", "overrideMouth"].iter().zip(modes) {
        e.insert((*k).into(), json!(m));
    }
    Value::Object(e)
}

fn binds_for(doc: &Document, meshes: &[usize], target: usize, weight: f64, out: &mut Vec<Value>) -> bool {
    let mut any = false;
    for mi in meshes {
        if let Some(m) = doc.meshes.get(*mi).and_then(|m| m.morphs.get(target)) {
            out.push(json!({"mesh": mi, "name": m.name, "weight": weight.clamp(0.0, 1.0)}));
            any = true;
        }
    }
    any
}

fn read_v1(doc: &mut Document, root: &Value, notes: &mut Vec<String>) {
    let vrm = &root["extensions"]["VRMC_vrm"];
    if let Some(bones) = vrm["humanoid"]["humanBones"].as_object() {
        let pairs = bones.iter().filter_map(|(slot, b)| index(b.get("node")).map(|n| (slot.clone(), n))).collect();
        store_humanoid(doc, pairs, notes);
    }
    let mut list = Vec::new();
    let mut lost_binds = 0usize;
    let mut material_binds = 0usize;
    for (section, is_preset) in [("preset", true), ("custom", false)] {
        let Some(map) = vrm["expressions"][section].as_object() else { continue };
        for (name, def) in map {
            let mut morphs = Vec::new();
            for b in def["morphTargetBinds"].as_array().into_iter().flatten() {
                let meshes = index(b.get("node")).and_then(|n| doc.nodes.get(n)).map(|n| n.meshes.clone()).unwrap_or_default();
                let ok = index(b.get("index")).is_some_and(|t| binds_for(doc, &meshes, t, num(b.get("weight"), 0.0), &mut morphs));
                if !ok {
                    lost_binds += 1;
                }
            }
            material_binds += def["materialColorBinds"].as_array().map_or(0, Vec::len) + def["textureTransformBinds"].as_array().map_or(0, Vec::len);
            let mode = |k: &str| def[k].as_str().filter(|m| ["none", "block", "blend"].contains(m)).unwrap_or("none").to_string();
            let modes = [mode("overrideBlink"), mode("overrideLookAt"), mode("overrideMouth")];
            list.push(expression(name, is_preset.then_some(name.as_str()), def["isBinary"].as_bool().unwrap_or(false), morphs, modes));
        }
    }
    if lost_binds > 0 {
        notes.push(format!("{lost_binds} expression morph bind(s) point at a morph the model does not have and were not kept"));
    }
    if material_binds > 0 {
        notes.push(format!("{material_binds} expression material or texture bind(s) were not kept: only morph binds are read"));
    }
    store_expressions(doc, list);
    if !doc.ext.contains_key("vrm") {
        let mut kept = Map::new();
        for key in ["meta", "lookAt"] {
            if vrm[key].is_object() {
                kept.insert(key.into(), vrm[key].clone());
            }
        }
        let annotations: Vec<Value> = vrm["firstPerson"]["meshAnnotations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| Some(json!({"mesh": doc.nodes.get(index(a.get("node"))?)?.meshes.first()?, "type": a["type"]})))
            .collect();
        if !annotations.is_empty() {
            kept.insert("firstPerson".into(), json!({"annotations": annotations}));
        }
        if !kept.is_empty() {
            doc.ext.insert("vrm".into(), Value::Object(kept));
        }
    }
}

fn read_springs(doc: &mut Document, root: &Value, notes: &mut Vec<String>) {
    let Some(sb) = root["extensions"].get("VRMC_springBone") else { return };
    if doc.ext.contains_key("spring") {
        return;
    }
    let count = sb["springs"].as_array().map_or(0, Vec::len);
    match springs(doc, sb) {
        Ok(Some(cfg)) => {
            doc.ext.insert("spring".into(), cfg);
        }
        Ok(None) => {}
        Err(why) => notes.push(format!("the file's {count} spring bone chain(s) and their colliders were not kept: {why}")),
    }
}

fn springs(doc: &Document, sb: &Value) -> Result<Option<Value>, String> {
    let names = joint_names(doc);
    let joint = |n: Option<usize>, what: &str| -> Result<(usize, String), String> {
        let node = n.ok_or_else(|| format!("a {what} has no node"))?;
        names.get(&node).map(|j| (node, j.clone())).ok_or_else(|| format!("a {what} sits on node {node}, which is not a skeleton joint"))
    };
    let empty = Vec::new();
    let list = |key: &str| sb[key].as_array().unwrap_or(&empty);
    let mut colliders = Vec::new();
    let mut collider_names = Vec::new();
    let mut taken = HashSet::new();
    for (i, c) in list("colliders").iter().enumerate() {
        let (_, j) = joint(index(c.get("node")), "collider")?;
        let shape = &c["shape"];
        let out = if let Some(s) = shape.get("sphere") {
            json!({"sphere": {"offset": vec3(s.get("offset"), [0.0; 3]), "radius": num(s.get("radius"), 0.0)}})
        } else if let Some(s) = shape.get("capsule") {
            json!({"capsule": {"offset": vec3(s.get("offset"), [0.0; 3]), "tail": vec3(s.get("tail"), [0.0; 3]), "radius": num(s.get("radius"), 0.0)}})
        } else {
            return Err("a collider has no sphere or capsule shape".into());
        };
        let radius = out.as_object().and_then(|o| o.values().next()).and_then(|s| s["radius"].as_f64()).unwrap_or(0.0);
        if radius.is_nan() || radius <= 0.0 {
            return Err("a collider has a radius of zero, which the spring model does not hold".into());
        }
        let name = unique(format!("collider_{i}"), &mut taken);
        collider_names.push(name.clone());
        colliders.push(json!({"name": name, "joint": j, "shape": out}));
    }
    let mut groups = Vec::new();
    let mut group_names = Vec::new();
    for (i, g) in list("colliderGroups").iter().enumerate() {
        let mut members = Vec::new();
        for c in g["colliders"].as_array().into_iter().flatten() {
            members.push(index(Some(c)).and_then(|k| collider_names.get(k)).cloned().ok_or("a collider group names a collider that does not exist")?);
        }
        let name = unique(g["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| format!("group_{i}"), str::to_string), &mut taken);
        group_names.push(name.clone());
        groups.push(json!({"name": name, "colliders": members}));
    }
    let mut chains = Vec::new();
    let mut used: HashSet<usize> = HashSet::new();
    let mut chain_nodes: Vec<Vec<usize>> = Vec::new();
    let mut centers: Vec<Option<usize>> = Vec::new();
    for (i, s) in list("springs").iter().enumerate() {
        let name = unique(s["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| format!("spring_{i}"), str::to_string), &mut taken);
        let mut joints = Vec::new();
        let mut nodes: Vec<usize> = Vec::new();
        for j in s["joints"].as_array().into_iter().flatten() {
            let (node, jn) = joint(index(j.get("node")), "spring joint")?;
            if nodes.last().is_some_and(|prev| !below(doc, *prev, node)) {
                return Err(format!("in spring {name} a joint is not below the one before it"));
            }
            if !used.insert(node) {
                return Err(format!("a joint of spring {name} is also in another spring"));
            }
            let (hit, stiff, drag) = (num(j.get("hitRadius"), 0.0), num(j.get("stiffness"), 1.0), num(j.get("dragForce"), 0.5));
            if hit < 0.0 || stiff < 0.0 || !(0.0..=1.0).contains(&drag) {
                return Err(format!("spring {name} has a joint setting outside the range the spring model holds"));
            }
            joints.push(json!({"joint": jn, "hitRadius": hit, "stiffness": stiff, "gravityPower": num(j.get("gravityPower"), 0.0), "gravityDir": vec3(j.get("gravityDir"), [0.0, -1.0, 0.0]), "dragForce": drag}));
            nodes.push(node);
        }
        if joints.len() < 2 {
            return Err(format!("spring {name} has fewer than two joints"));
        }
        let mut hit = Vec::new();
        for g in s["colliderGroups"].as_array().into_iter().flatten() {
            hit.push(index(Some(g)).and_then(|k| group_names.get(k)).cloned().ok_or("a spring names a collider group that does not exist")?);
        }
        let mut obj = Map::new();
        obj.insert("name".into(), json!(name));
        obj.insert("colliderGroups".into(), json!(hit));
        obj.insert("joints".into(), Value::Array(joints));
        let center = index(s.get("center"));
        if let Some(c) = center {
            let (_, cn) = joint(Some(c), "spring center")?;
            if c != nodes[0] && !below(doc, c, nodes[0]) {
                return Err(format!("the center of spring {name} is not its first joint or above it"));
            }
            obj.insert("center".into(), json!(cn));
        }
        centers.push(center);
        chain_nodes.push(nodes);
        chains.push(Value::Object(obj));
    }
    for (k, c) in centers.iter().enumerate() {
        let Some(c) = *c else { continue };
        if chain_nodes.iter().enumerate().any(|(o, nodes)| o != k && nodes.iter().any(|n| *n == c || below(doc, *n, c))) {
            return Err("a spring center sits inside another spring".into());
        }
    }
    if chains.is_empty() && colliders.is_empty() {
        return Ok(None);
    }
    Ok(Some(json!({"colliders": colliders, "colliderGroups": groups, "springs": chains})))
}

fn v0_slot(bone: &str) -> String {
    for side in ["left", "right"] {
        match bone.strip_prefix(side) {
            Some("ThumbProximal") => return format!("{side}ThumbMetacarpal"),
            Some("ThumbIntermediate") => return format!("{side}ThumbProximal"),
            _ => {}
        }
    }
    bone.to_string()
}

fn read_v0(doc: &mut Document, root: &Value, notes: &mut Vec<String>) {
    let vrm = &root["extensions"]["VRM"];
    let pairs = vrm["humanoid"]["humanBones"].as_array().into_iter().flatten().filter_map(|b| Some((v0_slot(b["bone"].as_str()?), index(b.get("node"))?))).collect();
    store_humanoid(doc, pairs, notes);
    let mut by_mesh: HashMap<usize, Vec<usize>> = HashMap::new();
    for (ni, n) in root["nodes"].as_array().into_iter().flatten().enumerate() {
        if let (Some(m), Some(node)) = (index(n.get("mesh")), doc.nodes.get(ni)) {
            let slot = by_mesh.entry(m).or_default();
            for mi in &node.meshes {
                if !slot.contains(mi) {
                    slot.push(*mi);
                }
            }
        }
    }
    let mut list = Vec::new();
    let mut seen = HashSet::new();
    let mut lost_binds = 0usize;
    let mut material_binds = 0usize;
    for g in vrm["blendShapeMaster"]["blendShapeGroups"].as_array().into_iter().flatten() {
        let preset = g["presetName"].as_str().and_then(|p| V0_PRESETS.iter().find(|(k, _)| k.eq_ignore_ascii_case(p))).map(|(_, v)| *v);
        let name = preset.map_or_else(|| g["name"].as_str().unwrap_or("").to_string(), str::to_string);
        if name.is_empty() || !seen.insert(name.clone()) {
            lost_binds += g["binds"].as_array().map_or(0, Vec::len);
            continue;
        }
        let mut morphs = Vec::new();
        for b in g["binds"].as_array().into_iter().flatten() {
            let meshes = index(b.get("mesh")).and_then(|m| by_mesh.get(&m)).cloned().unwrap_or_default();
            let ok = index(b.get("index")).is_some_and(|t| binds_for(doc, &meshes, t, num(b.get("weight"), 0.0) / 100.0, &mut morphs));
            if !ok {
                lost_binds += 1;
            }
        }
        material_binds += g["materialValues"].as_array().map_or(0, Vec::len);
        let modes = ["none".to_string(), "none".to_string(), "none".to_string()];
        list.push(expression(&name, preset, g["isBinary"].as_bool().unwrap_or(false), morphs, modes));
    }
    if lost_binds > 0 {
        notes.push(format!("{lost_binds} blend shape bind(s) point at a morph the model does not have, or sit in a repeated or unnamed group, and were not kept"));
    }
    if material_binds > 0 {
        notes.push(format!("{material_binds} blend shape material value(s) were not kept: only morph binds are read"));
    }
    store_expressions(doc, list);
    if vrm.get("secondaryAnimation").is_some_and(|s| s["boneGroups"].as_array().is_some_and(|b| !b.is_empty())) {
        notes.push("the VRM 0.x spring bones were not kept: VRM 0.x sways whole branches, which the spring model does not hold".into());
    }
    if vrm.get("meta").is_some() {
        notes.push("the VRM 0.x meta (title, author, license) was not kept; set it again in the VRM details".into());
    }
    if vrm.get("firstPerson").is_some() {
        notes.push("the VRM 0.x first person and look at settings were not kept; they are set again on export".into());
    }
}

pub fn read(doc: &mut Document, bytes: &[u8]) {
    let Some(root) = root_json(bytes) else { return };
    let mut notes = Vec::new();
    if root["extensions"].get("VRMC_vrm").is_some() {
        read_v1(doc, &root, &mut notes);
    } else if root["extensions"].get("VRM").is_some() {
        read_v0(doc, &root, &mut notes);
    }
    read_springs(doc, &root, &mut notes);
    doc.warnings.extend(notes);
}
