use std::collections::{BTreeMap, HashMap, HashSet};

use frg_core::{AlphaMode, Document, Side};
use frg_rig::LimbKind;
use glam::{Mat4, Vec3};
use serde_json::{json, Map, Value};

use crate::gltf_out;

const KEY: &str = "vrm";
const LICENSE_URL: &str = "https://vrm.dev/licenses/1.0/";
const PRESETS: [&str; 18] = [
    "happy", "angry", "sad", "relaxed", "surprised", "aa", "ih", "ou", "ee", "oh", "blink", "blinkLeft", "blinkRight", "lookUp", "lookDown", "lookLeft", "lookRight", "neutral",
];
const MODES: [&str; 3] = ["none", "block", "blend"];
const ANNOTATIONS: [&str; 4] = ["auto", "both", "thirdPersonOnly", "firstPersonOnly"];
const FINGERS: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Little"];
const SIDED: [&str; 9] = ["Eye", "UpperLeg", "LowerLeg", "Foot", "Toes", "Shoulder", "UpperArm", "LowerArm", "Hand"];
const CARRIED: [&str; 3] = [KEY, "expressions", "spring"];
const MAX_NOTES: usize = 24;

fn stages(finger: &str) -> [&'static str; 3] {
    if finger == "Thumb" {
        ["Metacarpal", "Proximal", "Distal"]
    } else {
        ["Proximal", "Intermediate", "Distal"]
    }
}

pub fn slots() -> Vec<String> {
    let mut v: Vec<String> = ["hips", "spine", "chest", "upperChest", "neck", "head", "jaw"].iter().map(|s| s.to_string()).collect();
    for side in ["left", "right"] {
        v.extend(SIDED.iter().map(|b| format!("{side}{b}")));
        for f in FINGERS {
            v.extend(stages(f).iter().map(|s| format!("{side}{f}{s}")));
        }
    }
    v
}

fn required() -> Vec<String> {
    let mut v: Vec<String> = ["hips", "spine", "head"].iter().map(|s| s.to_string()).collect();
    for side in ["left", "right"] {
        for b in ["UpperLeg", "LowerLeg", "Foot", "UpperArm", "LowerArm", "Hand"] {
            v.push(format!("{side}{b}"));
        }
    }
    v
}

fn split_side(slot: &str) -> (&str, &str) {
    for side in ["left", "right"] {
        if let Some(rest) = slot.strip_prefix(side) {
            if rest.chars().next().is_some_and(|c| c.is_uppercase()) {
                return (side, rest);
            }
        }
    }
    ("", slot)
}

fn parents(slot: &str) -> Vec<String> {
    let (side, base) = split_side(slot);
    let plain = |names: &[&str]| -> Vec<String> { names.iter().map(|n| n.to_string()).collect() };
    let sided = |names: &[&str]| -> Vec<String> { names.iter().map(|n| format!("{side}{n}")).collect() };
    match base {
        "hips" => Vec::new(),
        "spine" => plain(&["hips"]),
        "chest" => plain(&["spine"]),
        "upperChest" => plain(&["chest"]),
        "neck" => plain(&["upperChest", "chest", "spine"]),
        "head" => plain(&["neck", "upperChest", "chest", "spine"]),
        "jaw" | "Eye" => plain(&["head"]),
        "UpperLeg" => plain(&["hips"]),
        "LowerLeg" => sided(&["UpperLeg"]),
        "Foot" => sided(&["LowerLeg"]),
        "Toes" => sided(&["Foot"]),
        "Shoulder" => plain(&["upperChest", "chest", "spine"]),
        "UpperArm" => {
            let mut v = sided(&["Shoulder"]);
            v.extend(plain(&["upperChest", "chest", "spine"]));
            v
        }
        "LowerArm" => sided(&["UpperArm"]),
        "Hand" => sided(&["LowerArm"]),
        finger => {
            let Some(f) = FINGERS.iter().find(|f| finger.starts_with(**f)) else { return Vec::new() };
            let list = stages(f);
            let at = list.iter().position(|s| *s == &finger[f.len()..]).unwrap_or(0);
            let mut v: Vec<String> = (0..at).rev().map(|k| format!("{side}{f}{}", list[k])).collect();
            v.push(format!("{side}Hand"));
            v
        }
    }
}

fn needs(slot: &str) -> Option<String> {
    let (side, base) = split_side(slot);
    if base == "upperChest" {
        return Some("chest".into());
    }
    for f in FINGERS {
        if let Some(stage) = base.strip_prefix(f) {
            let list = stages(f);
            let at = list.iter().position(|s| *s == stage)?;
            return (at > 0).then(|| format!("{side}{f}{}", list[at - 1]));
        }
    }
    None
}

struct Analysis {
    bones: BTreeMap<String, usize>,
    errors: Vec<String>,
    warnings: Vec<String>,
}

fn put(by: &mut BTreeMap<String, usize>, valid: &HashSet<String>, slot: String, joint: usize) {
    if valid.contains(&slot) && !by.contains_key(&slot) && !by.values().any(|v| *v == joint) {
        by.insert(slot, joint);
    }
}

fn fallback(doc: &Document, valid: &HashSet<String>, by: &mut BTreeMap<String, usize>) {
    for l in frg_rig::limbs(doc) {
        let side = match l.side {
            Side::Left => "left",
            Side::Right => "right",
            Side::Center => "",
        };
        let names: &[&str] = match l.kind {
            LimbKind::Arm if !side.is_empty() => &["UpperArm", "LowerArm", "Hand"],
            LimbKind::Leg if !side.is_empty() => &["UpperLeg", "LowerLeg", "Foot"],
            _ => &[],
        };
        for (k, b) in names.iter().enumerate() {
            if let Some(j) = l.joints.get(k) {
                put(by, valid, format!("{side}{b}"), *j);
            }
        }
        if matches!(l.kind, LimbKind::Head | LimbKind::Neck | LimbKind::Jaw | LimbKind::Eye | LimbKind::Toe | LimbKind::Other) {
            if let Some(j) = l.joints.first() {
                put(by, valid, l.name.clone(), *j);
            }
        }
        if l.kind == LimbKind::Spine && !by.contains_key("hips") && !by.contains_key("spine") {
            for (k, slot) in ["hips", "spine", "chest", "upperChest"].iter().enumerate() {
                if let Some(j) = l.joints.get(k) {
                    put(by, valid, slot.to_string(), *j);
                }
            }
        }
    }
}

fn joint_pos(doc: &Document, world: &[Mat4], joint: usize) -> Option<Vec3> {
    let node = doc.skeleton.as_ref()?.joints.get(joint)?.node;
    world.get(node).map(|m| m.w_axis.truncate())
}

fn plain(slot: &str) -> String {
    let mut out = String::new();
    for c in slot.chars() {
        if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn analyze(doc: &Document) -> Analysis {
    let mut out = Analysis { bones: BTreeMap::new(), errors: Vec::new(), warnings: Vec::new() };
    let Some(sk) = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()) else {
        out.errors.push("This character has no skeleton yet. A VRM needs a humanoid skeleton, so build or import a rig first.".into());
        return out;
    };
    let names: Vec<String> = sk.joints.iter().map(|j| j.name.clone()).collect();
    let convention = frg_anim::detect(&names);
    let valid: HashSet<String> = slots().into_iter().collect();
    let mut by: BTreeMap<String, usize> = BTreeMap::new();
    let stored = doc.ext.get("convert");
    for key in ["map", "user"] {
        if let Some(m) = stored.and_then(|v| v.get(key)).and_then(serde_json::Value::as_object) {
            for (joint, slot) in m {
                let Some(i) = names.iter().position(|n| n == joint) else { continue };
                match slot.as_str().filter(|s| valid.contains(*s)) {
                    Some(s) => {
                        by.retain(|_, j| *j != i);
                        by.insert(s.to_string(), i);
                    }
                    None if key == "user" => by.retain(|_, j| *j != i),
                    None => {}
                }
            }
        }
    }
    let adopted = !by.is_empty();
    for (i, n) in names.iter().enumerate() {
        if adopted {
            break;
        }
        if let Some(slot) = frg_anim::canonical(n, convention).filter(|s| valid.contains(s)) {
            by.entry(slot).or_insert(i);
        }
    }
    fallback(doc, &valid, &mut by);
    if !by.contains_key("chest") {
        if let Some(j) = by.remove("upperChest") {
            by.insert("chest".into(), j);
        }
    }
    for slot in slots() {
        if let Some(need) = needs(&slot) {
            if by.contains_key(&slot) && !by.contains_key(&need) {
                by.remove(&slot);
                out.warnings.push(format!("The {} was left out because the {} is missing.", plain(&slot), plain(&need)));
            }
        }
    }
    let missing: Vec<String> = required().into_iter().filter(|s| !by.contains_key(s)).collect();
    if !missing.is_empty() {
        out.errors.push(format!("These bones VRM requires have no matching joint: {}. Map them to joints in the VRM details, or rename the joints to a standard humanoid naming.", missing.iter().map(|s| plain(s)).collect::<Vec<_>>().join(", ")));
    }
    let owner: HashMap<usize, &String> = by.iter().map(|(s, j)| (*j, s)).collect();
    for (slot, j) in &by {
        let expected = parents(slot);
        if expected.is_empty() {
            continue;
        }
        let mut at = sk.joints[*j].parent;
        let mut found: Option<&String> = None;
        let mut guard = 0;
        while let Some(p) = at {
            if let Some(s) = owner.get(&p) {
                found = Some(*s);
                break;
            }
            at = sk.joints.get(p).and_then(|x| x.parent);
            guard += 1;
            if guard > sk.joints.len() {
                break;
            }
        }
        match found {
            Some(s) if expected.contains(s) => {}
            Some(s) => out.warnings.push(format!("The {} sits under the {}, but VRM expects it under the {}.", plain(slot), plain(s), plain(&expected[0]))),
            None => out.warnings.push(format!("The {} has no humanoid bone above it, but VRM expects it under the {}.", plain(slot), plain(&expected[0]))),
        }
    }
    for (slot, j) in &by {
        if let Some(node) = doc.nodes.get(sk.joints[*j].node) {
            if node.scale.iter().any(|x| x.is_nan() || *x <= 0.0) {
                out.errors.push(format!("The {} joint ({}) has a zero or negative scale. VRM humanoid bones need a positive scale.", plain(slot), sk.joints[*j].name));
            }
        }
    }
    let world = doc.world_matrices();
    let at = |slot: &str| by.get(slot).and_then(|j| joint_pos(doc, &world, *j));
    if let (Some(l), Some(r)) = (at("leftUpperArm"), at("rightUpperArm")) {
        if l.x < r.x {
            out.warnings.push("This character faces -Z (its left arm is on the -X side), but VRM 1.0 characters face +Z. Turn it half a turn about the vertical axis.".into());
        }
    }
    for side in ["left", "right"] {
        if let (Some(a), Some(h)) = (at(&format!("{side}UpperArm")), at(&format!("{side}Hand"))) {
            let d = h - a;
            if d.length() > 1e-6 && d.y.abs() > 0.35 * d.length() {
                out.warnings.push(format!("The {side} arm points {:.0} degrees off horizontal. VRM expects a T pose; exporting with a profile bakes one into the exported copy.", (d.y.abs() / d.length()).clamp(0.0, 1.0).asin().to_degrees()));
            }
        }
    }
    out.bones = by;
    out
}

fn mesh_nodes(doc: &Document) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; doc.meshes.len()];
    for (ni, node) in doc.nodes.iter().enumerate() {
        for m in &node.meshes {
            if let Some(slot) = out.get_mut(*m) {
                slot.get_or_insert(ni);
            }
        }
    }
    let mut next = doc.nodes.len();
    for slot in out.iter_mut() {
        if slot.is_none() {
            *slot = Some(next);
            next += 1;
        }
    }
    out
}

fn stored(doc: &Document) -> Value {
    doc.ext.get(KEY).cloned().unwrap_or(Value::Null)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    v.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

fn choice(v: &Value, key: &str, allowed: &[&str], default: &str) -> String {
    text(v, key).filter(|s| allowed.contains(&s.as_str())).unwrap_or_else(|| default.to_string())
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn triple(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([finite(a.first())?, finite(a.get(1))?, finite(a.get(2))?])
}

fn r6(x: f32) -> f64 {
    (x as f64 * 1e6).round() / 1e6
}

pub fn meta_value(doc: &Document) -> Value {
    let all = stored(doc);
    let m = all.get("meta").cloned().unwrap_or(Value::Null);
    let mut out = Map::new();
    let fallback = if doc.name.trim().is_empty() { "Untitled".to_string() } else { doc.name.trim().to_string() };
    out.insert("name".into(), json!(text(&m, "name").unwrap_or(fallback)));
    let mut authors = strings(&m, "authors");
    if authors.is_empty() {
        authors.push("Unknown".into());
    }
    out.insert("authors".into(), json!(authors));
    out.insert("licenseUrl".into(), json!(LICENSE_URL));
    out.insert("avatarPermission".into(), json!(choice(&m, "avatarPermission", &["onlyAuthor", "onlySeparatelyLicensedPerson", "everyone"], "onlyAuthor")));
    out.insert("commercialUsage".into(), json!(choice(&m, "commercialUsage", &["personalNonProfit", "personalProfit", "corporation"], "personalNonProfit")));
    out.insert("creditNotation".into(), json!(choice(&m, "creditNotation", &["required", "unnecessary"], "required")));
    out.insert("modification".into(), json!(choice(&m, "modification", &["prohibited", "allowModification", "allowModificationRedistribution"], "prohibited")));
    for key in ["allowExcessivelyViolentUsage", "allowExcessivelySexualUsage", "allowPoliticalOrReligiousUsage", "allowAntisocialOrHateUsage", "allowRedistribution"] {
        out.insert(key.into(), json!(flag(&m, key)));
    }
    for key in ["version", "copyrightInformation", "contactInformation", "thirdPartyLicenses", "otherLicenseUrl"] {
        if let Some(t) = text(&m, key) {
            out.insert(key.into(), json!(t));
        }
    }
    let references = strings(&m, "references");
    if !references.is_empty() {
        out.insert("references".into(), json!(references));
    }
    Value::Object(out)
}

pub fn meta_set(doc: &mut Document, patch: &Value) -> Result<Value, String> {
    let Some(patch) = patch.as_object() else { return Err("the meta fields must be an object".into()) };
    let mut root = match doc.ext.get(KEY) {
        Some(Value::Object(o)) => o.clone(),
        _ => Map::new(),
    };
    let mut meta = match root.get("meta") {
        Some(Value::Object(o)) => o.clone(),
        _ => Map::new(),
    };
    let strs = ["name", "version", "copyrightInformation", "contactInformation", "thirdPartyLicenses", "otherLicenseUrl"];
    let lists = ["authors", "references"];
    let flags = ["allowExcessivelyViolentUsage", "allowExcessivelySexualUsage", "allowPoliticalOrReligiousUsage", "allowAntisocialOrHateUsage", "allowRedistribution"];
    let enums: [(&str, &[&str]); 4] = [
        ("avatarPermission", &["onlyAuthor", "onlySeparatelyLicensedPerson", "everyone"]),
        ("commercialUsage", &["personalNonProfit", "personalProfit", "corporation"]),
        ("creditNotation", &["required", "unnecessary"]),
        ("modification", &["prohibited", "allowModification", "allowModificationRedistribution"]),
    ];
    for (key, value) in patch {
        if value.is_null() {
            meta.remove(key);
            continue;
        }
        if key == "licenseUrl" {
            if value.as_str() != Some(LICENSE_URL) {
                return Err(format!("licenseUrl must be {LICENSE_URL}, the only URL VRM 1.0 accepts"));
            }
            meta.remove(key);
        } else if strs.contains(&key.as_str()) {
            let s = value.as_str().ok_or_else(|| format!("{key} must be a string"))?;
            if s.trim().is_empty() {
                meta.remove(key);
            } else {
                meta.insert(key.clone(), json!(s.trim()));
            }
        } else if lists.contains(&key.as_str()) {
            let a = value.as_array().ok_or_else(|| format!("{key} must be a list of strings"))?;
            let mut items = Vec::new();
            for x in a {
                let s = x.as_str().ok_or_else(|| format!("{key} must be a list of strings"))?.trim();
                if !s.is_empty() {
                    items.push(s.to_string());
                }
            }
            if key == "authors" && items.is_empty() {
                return Err("authors needs at least one non-empty name".into());
            }
            if items.is_empty() {
                meta.remove(key);
            } else {
                meta.insert(key.clone(), json!(items));
            }
        } else if flags.contains(&key.as_str()) {
            meta.insert(key.clone(), json!(value.as_bool().ok_or_else(|| format!("{key} must be true or false"))?));
        } else if let Some((_, allowed)) = enums.iter().find(|(k, _)| k == key) {
            let s = value.as_str().unwrap_or("");
            if !allowed.contains(&s) {
                return Err(format!("{key} must be one of {}", allowed.join(", ")));
            }
            meta.insert(key.clone(), json!(s));
        } else {
            return Err(format!("unknown meta field {key}"));
        }
    }
    root.insert("meta".into(), Value::Object(meta));
    doc.ext.insert(KEY.into(), Value::Object(root));
    Ok(meta_value(doc))
}

fn range(l: &Value, key: &str, max: f64, scale: f64) -> Value {
    let r = l.get(key);
    let input = finite(r.and_then(|x| x.get("inputMaxValue"))).filter(|x| (0.0..=180.0).contains(x)).unwrap_or(max).max(0.001);
    let output = finite(r.and_then(|x| x.get("outputScale"))).unwrap_or(scale);
    json!({"inputMaxValue": input, "outputScale": output})
}

fn look_at(doc: &Document, bones: &BTreeMap<String, usize>, presets: &HashSet<String>, world: &[Mat4]) -> Value {
    let all = stored(doc);
    let l = all.get("lookAt").cloned().unwrap_or(Value::Null);
    let eyes = bones.contains_key("leftEye") && bones.contains_key("rightEye");
    let driven = ["lookUp", "lookDown", "lookLeft", "lookRight"].iter().all(|n| presets.contains(*n));
    let kind = match text(&l, "type").as_deref() {
        Some("bone") => "bone",
        Some("expression") => "expression",
        _ if eyes || !driven => "bone",
        _ => "expression",
    };
    let scale = if kind == "bone" { 10.0 } else { 1.0 };
    let mut l = l;
    if let (true, Some(r), Some(map)) = (kind == "bone", doc.ext.get("control").and_then(|c| c.get("eyes")).and_then(|e| e.get("ranges")), Some(&mut l)) {
        if !map.is_object() {
            *map = json!({});
        }
        for (key, name) in [("rangeMapHorizontalInner", "inner"), ("rangeMapHorizontalOuter", "outer"), ("rangeMapVerticalDown", "down"), ("rangeMapVerticalUp", "up")] {
            if let Some(deg) = finite(r.get(name)).filter(|d| (0.0..=180.0).contains(d)) {
                if map.get(key).is_none() {
                    map[key] = json!({"inputMaxValue": deg, "outputScale": deg});
                }
            }
        }
    }
    let head = bones.get("head").and_then(|j| joint_pos(doc, world, *j));
    let eye_mid = if eyes {
        match (bones.get("leftEye").and_then(|j| joint_pos(doc, world, *j)), bones.get("rightEye").and_then(|j| joint_pos(doc, world, *j))) {
            (Some(a), Some(b)) => Some((a + b) * 0.5),
            _ => None,
        }
    } else {
        let landmark = |name: &str| -> Option<Vec3> {
            let p = triple(doc.ext.get("face")?.get("landmarks")?.get(name)?.get("p"))?;
            Some(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
        };
        landmark("eye_l_center").zip(landmark("eye_r_center")).map(|(a, b)| (a + b) * 0.5)
    };
    let offset = triple(l.get("offsetFromHeadBone")).map(|t| [t[0], t[1], t[2]]).unwrap_or_else(|| match (head, eye_mid) {
        (Some(h), Some(e)) => {
            let d = e - h;
            [r6(d.x), r6(d.y), r6(d.z)]
        }
        _ => {
            let height = doc.bounds().map_or(1.6, |b| (b.max[1] - b.min[1]).max(0.1));
            [0.0, r6(height * 0.038), 0.0]
        }
    });
    let max = if kind == "bone" { 90.0 } else { doc.ext.get("face_hybrid").and_then(|h| h.get("look")).and_then(|x| finite(x.get("degrees"))).unwrap_or(20.0) };
    json!({
        "type": kind,
        "offsetFromHeadBone": offset,
        "rangeMapHorizontalInner": range(&l, "rangeMapHorizontalInner", max, scale),
        "rangeMapHorizontalOuter": range(&l, "rangeMapHorizontalOuter", max, scale),
        "rangeMapVerticalDown": range(&l, "rangeMapVerticalDown", max, scale),
        "rangeMapVerticalUp": range(&l, "rangeMapVerticalUp", max, scale),
    })
}

fn first_person(doc: &Document, mesh_node: &[Option<usize>], notes: &mut Vec<String>) -> Option<Value> {
    let all = stored(doc);
    let list = all.get("firstPerson")?.get("annotations")?.as_array()?;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for a in list {
        let mesh = a.get("mesh").and_then(Value::as_u64).map(|m| m as usize);
        let kind = choice(a, "type", &ANNOTATIONS, "auto");
        match mesh.and_then(|m| mesh_node.get(m).copied().flatten()) {
            Some(node) if seen.insert(node) => out.push(json!({"node": node, "type": kind})),
            Some(_) => {}
            None => notes.push("a first person annotation names a mesh the document does not have".into()),
        }
    }
    (!out.is_empty()).then(|| json!({"meshAnnotations": out}))
}

fn mode(e: &Value, key: &str) -> String {
    choice(e, key, &MODES, "none")
}

struct Expressions {
    value: Option<Value>,
    presets: HashSet<String>,
    report: Value,
}

fn expressions(doc: &Document, mesh_node: &[Option<usize>], notes: &mut Vec<String>, drop_look: bool) -> Expressions {
    let empty = Vec::new();
    let mut look_dropped = 0usize;
    let list = doc.ext.get("expressions").and_then(Value::as_array).unwrap_or(&empty);
    let mut preset = Map::new();
    let mut custom = Map::new();
    let mut binds_total = 0usize;
    let mut dropped: Vec<String> = Vec::new();
    let mut joints_ignored = 0usize;
    for e in list {
        let Some(name) = text(e, "name") else {
            dropped.push("an expression has no name".into());
            continue;
        };
        let kind = text(e, "kind").unwrap_or_else(|| "custom".into());
        let wanted = text(e, "preset").or_else(|| (kind == "preset").then(|| name.clone()));
        let key = wanted.filter(|w| PRESETS.contains(&w.as_str()));
        if kind == "preset" && key.is_none() {
            dropped.push(format!("{name} is marked preset but is not a VRM 1.0 preset name, written as a custom expression"));
        }
        let mut binds: Vec<Value> = Vec::new();
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        for m in e.get("morphs").and_then(Value::as_array).unwrap_or(&empty) {
            let mesh = m.get("mesh").and_then(Value::as_u64).map(|x| x as usize);
            let morph = m.get("name").and_then(Value::as_str);
            let weight = finite(m.get("weight")).unwrap_or(0.0).clamp(0.0, 1.0);
            if drop_look && key.as_deref().is_some_and(|k| matches!(k, "lookUp" | "lookDown" | "lookLeft" | "lookRight")) && morph.is_some_and(|n| matches!(n, "lookUp" | "lookDown" | "lookLeft" | "lookRight")) {
                look_dropped += 1;
                continue;
            }
            let node = mesh.and_then(|i| mesh_node.get(i).copied().flatten());
            let index = mesh.zip(morph).and_then(|(i, n)| doc.meshes.get(i)?.morphs.iter().position(|x| x.name == n));
            match (node, index) {
                (Some(node), Some(index)) => {
                    if weight > 0.0 && seen.insert((node, index)) {
                        binds.push(json!({"node": node, "index": index, "weight": weight}));
                    }
                }
                _ => dropped.push(format!("{name}: morph {} on mesh {} does not exist", morph.unwrap_or("?"), mesh.map_or("?".to_string(), |m| m.to_string()))),
            }
        }
        if e.get("joints").and_then(Value::as_array).is_some_and(|j| !j.is_empty()) {
            joints_ignored += 1;
        }
        binds_total += binds.len();
        let mut obj = Map::new();
        obj.insert("isBinary".into(), json!(flag(e, "binary")));
        if !binds.is_empty() {
            obj.insert("morphTargetBinds".into(), Value::Array(binds));
        }
        for k in ["overrideBlink", "overrideLookAt", "overrideMouth"] {
            obj.insert(k.into(), json!(mode(e, k)));
        }
        if let Some(k) = key {
            if preset.contains_key(&k) {
                dropped.push(format!("{name}: preset {k} is already defined"));
            } else {
                preset.insert(k, Value::Object(obj));
            }
            continue;
        }
        let mut label = if kind == "viseme" && !name.starts_with("viseme_") { format!("viseme_{name}") } else { name.clone() };
        if PRESETS.contains(&label.as_str()) {
            label = format!("custom_{label}");
        }
        if custom.contains_key(&label) {
            dropped.push(format!("{name}: custom expression {label} is already defined"));
        } else {
            custom.insert(label, Value::Object(obj));
        }
    }
    if joints_ignored > 0 {
        notes.push(format!("{joints_ignored} expression(s) carry joint poses, which VRM expressions cannot hold; only their morphs were written"));
    }
    if look_dropped > 0 {
        notes.push(format!("{look_dropped} look morph bind(s) were left out: the eye bones drive the gaze, and both would move the same eyeballs"));
    }
    let report = json!({"preset": preset.len(), "custom": custom.len(), "binds": binds_total, "dropped": dropped.len(), "lookMorphsDropped": look_dropped, "notes": dropped.iter().take(MAX_NOTES).collect::<Vec<_>>()});
    notes.extend(dropped.iter().take(MAX_NOTES).cloned());
    let presets: HashSet<String> = preset.keys().cloned().collect();
    let mut out = Map::new();
    if !preset.is_empty() {
        out.insert("preset".into(), Value::Object(preset));
    }
    if !custom.is_empty() {
        out.insert("custom".into(), Value::Object(custom));
    }
    Expressions { value: (!out.is_empty()).then_some(Value::Object(out)), presets, report }
}

fn is_ancestor(doc: &Document, anc: usize, node: usize) -> bool {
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

fn path_up(doc: &Document, from: usize, to: usize) -> Vec<usize> {
    let mut out = vec![from];
    let mut at = from;
    for _ in 0..=doc.nodes.len() {
        if at == to {
            break;
        }
        match doc.nodes.get(at).and_then(|n| n.parent) {
            Some(p) => {
                out.push(p);
                at = p;
            }
            None => break,
        }
    }
    out
}

fn spring_joint(node: usize, p: &Value) -> Value {
    let non_negative = |key: &str, default: f64| finite(p.get(key)).map_or(default, |x| x.max(0.0));
    let dir = triple(p.get("gravityDir")).filter(|d| d.iter().any(|x| *x != 0.0)).unwrap_or([0.0, -1.0, 0.0]);
    json!({
        "node": node,
        "hitRadius": non_negative("hitRadius", 0.0),
        "stiffness": non_negative("stiffness", 1.0),
        "gravityPower": non_negative("gravityPower", 0.0),
        "gravityDir": dir,
        "dragForce": non_negative("dragForce", 0.5),
    })
}

pub(crate) fn springs(doc: &Document, notes: &mut Vec<String>) -> (Option<Value>, Value) {
    let none = json!({"colliders": 0, "colliderGroups": 0, "springs": 0, "joints": 0, "dropped": 0, "gridWarnings": []});
    let (Some(s), Some(sk)) = (doc.ext.get("spring"), doc.skeleton.as_ref()) else { return (None, none) };
    let mut node_of: HashMap<&str, usize> = HashMap::new();
    for j in &sk.joints {
        node_of.entry(j.name.as_str()).or_insert(j.node);
    }
    let empty = Vec::new();
    let list = |key: &str| s.get(key).and_then(Value::as_array).unwrap_or(&empty);
    let mut dropped: Vec<String> = Vec::new();

    let mut colliders: Vec<Value> = Vec::new();
    let mut collider_at: HashMap<String, usize> = HashMap::new();
    for (i, c) in list("colliders").iter().enumerate() {
        let name = text(c, "name").unwrap_or_else(|| format!("collider_{i}"));
        let Some(node) = text(c, "joint").and_then(|j| node_of.get(j.as_str()).copied()) else {
            dropped.push(format!("collider {name} sits on a joint the skeleton does not have"));
            continue;
        };
        let shape = c.get("shape");
        let offset_of = |v: &Value| triple(v.get("offset")).unwrap_or([0.0; 3]);
        let radius_of = |v: &Value| finite(v.get("radius")).map_or(0.0, |x| x.max(0.0));
        let out = if let Some(cap) = shape.and_then(|s| s.get("capsule")) {
            json!({"capsule": {"offset": offset_of(cap), "radius": radius_of(cap), "tail": triple(cap.get("tail")).unwrap_or([0.0; 3])}})
        } else if let Some(sph) = shape.and_then(|s| s.get("sphere")) {
            json!({"sphere": {"offset": offset_of(sph), "radius": radius_of(sph)}})
        } else {
            dropped.push(format!("collider {name} has no sphere or capsule shape"));
            continue;
        };
        if collider_at.contains_key(&name) {
            dropped.push(format!("collider {name} is defined twice"));
            continue;
        }
        collider_at.insert(name, colliders.len());
        colliders.push(json!({"node": node, "shape": out}));
    }

    let mut groups: Vec<Value> = Vec::new();
    let mut group_at: HashMap<String, usize> = HashMap::new();
    for (i, g) in list("colliderGroups").iter().enumerate() {
        let name = text(g, "name").unwrap_or_else(|| format!("group_{i}"));
        let mut members: Vec<usize> = Vec::new();
        for n in g.get("colliders").and_then(Value::as_array).unwrap_or(&empty).iter().filter_map(Value::as_str) {
            match collider_at.get(n) {
                Some(k) if !members.contains(k) => members.push(*k),
                Some(_) => {}
                None => dropped.push(format!("collider group {name} names {n}, which was not written")),
            }
        }
        if members.is_empty() || group_at.contains_key(&name) {
            dropped.push(format!("collider group {name} was left out (empty or repeated)"));
            continue;
        }
        group_at.insert(name.clone(), groups.len());
        groups.push(json!({"name": name, "colliders": members}));
    }

    let mut springs: Vec<Value> = Vec::new();
    let mut centers: Vec<Option<usize>> = Vec::new();
    let mut chain_nodes: Vec<Vec<usize>> = Vec::new();
    let mut used: HashSet<usize> = HashSet::new();
    let mut joint_total = 0usize;
    for (i, sp) in list("springs").iter().enumerate() {
        let name = text(sp, "name").unwrap_or_else(|| format!("spring_{i}"));
        let mut kept: Vec<(usize, &Value)> = Vec::new();
        for j in sp.get("joints").and_then(Value::as_array).unwrap_or(&empty) {
            let Some(node) = text(j, "joint").and_then(|n| node_of.get(n.as_str()).copied()) else {
                dropped.push(format!("spring {name} names a joint the skeleton does not have"));
                continue;
            };
            if let Some((prev, _)) = kept.last() {
                if !is_ancestor(doc, *prev, node) {
                    dropped.push(format!("spring {name} was cut where a joint is not below the one before it"));
                    break;
                }
            }
            kept.push((node, j));
        }
        if kept.len() < 2 {
            dropped.push(format!("spring {name} was left out: a chain needs at least two joints"));
            continue;
        }
        let covered = path_up(doc, kept[kept.len() - 1].0, kept[0].0);
        if covered.iter().any(|n| used.contains(n)) {
            dropped.push(format!("spring {name} was left out: it shares a node with an earlier spring"));
            continue;
        }
        used.extend(covered.iter().copied());
        joint_total += kept.len();
        let mut obj = Map::new();
        obj.insert("name".into(), json!(name));
        obj.insert("joints".into(), Value::Array(kept.iter().map(|(n, p)| spring_joint(*n, p)).collect()));
        let hit: Vec<usize> = sp.get("colliderGroups").and_then(Value::as_array).unwrap_or(&empty).iter().filter_map(Value::as_str).filter_map(|g| group_at.get(g).copied()).collect();
        if !hit.is_empty() {
            obj.insert("colliderGroups".into(), json!(hit));
        }
        centers.push(text(sp, "center").and_then(|c| node_of.get(c.as_str()).copied()));
        chain_nodes.push(kept.iter().map(|(n, _)| *n).collect());
        springs.push(Value::Object(obj));
    }
    for (k, center) in centers.iter().enumerate() {
        let Some(c) = *center else { continue };
        let first = chain_nodes[k][0];
        let above = c == first || is_ancestor(doc, c, first);
        let inside_other = chain_nodes.iter().enumerate().any(|(o, nodes)| o != k && nodes.iter().any(|n| *n == c || is_ancestor(doc, *n, c)));
        if above && !inside_other {
            springs[k]["center"] = json!(c);
        } else {
            dropped.push(format!("spring {} lost its center: it must be the first joint or above it, and outside other springs", springs[k]["name"].as_str().unwrap_or("?")));
        }
    }
    let mut grid_warnings: Vec<String> = Vec::new();
    for g in list("grids") {
        let name = text(g, "name").unwrap_or_else(|| "grid".to_string());
        let depth: Vec<usize> = g
            .get("chains")
            .and_then(Value::as_array)
            .unwrap_or(&empty)
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|c| springs.iter().find(|s| s["name"].as_str() == Some(c)))
            .map(|s| s["joints"].as_array().map_or(0, |j| j.len().saturating_sub(1)))
            .collect();
        let m = depth.len();
        if m < 2 {
            continue;
        }
        let ring = if g.get("loop").and_then(Value::as_bool).unwrap_or(false) && m >= 3 { m } else { m - 1 };
        let links = ring * depth.iter().copied().max().unwrap_or(0);
        grid_warnings.push(format!("{name}: {links} sideways links are not kept in VRM, each column runs as its own chain, and the grid tuning sets the columns to match the cloth"));
    }
    let report = json!({"colliders": colliders.len(), "colliderGroups": groups.len(), "springs": springs.len(), "joints": joint_total, "dropped": dropped.len(), "notes": dropped.iter().take(MAX_NOTES).collect::<Vec<_>>(), "gridWarnings": grid_warnings});
    notes.extend(dropped.iter().take(MAX_NOTES).cloned());
    if springs.is_empty() {
        return (None, report);
    }
    let mut out = Map::new();
    out.insert("specVersion".into(), json!("1.0"));
    if !colliders.is_empty() {
        out.insert("colliders".into(), Value::Array(colliders));
    }
    if !groups.is_empty() {
        out.insert("colliderGroups".into(), Value::Array(groups));
    }
    out.insert("springs".into(), Value::Array(springs));
    (Some(Value::Object(out)), report)
}

struct Compiled {
    vrm: Value,
    spring: Option<Value>,
    analysis: Analysis,
    expressions: Value,
    springs: Value,
}

fn compile(doc: &Document) -> Compiled {
    let mut analysis = analyze(doc);
    let mesh_node = mesh_nodes(doc);
    let mut notes: Vec<String> = Vec::new();
    let eye_bones = analysis.bones.contains_key("leftEye") && analysis.bones.contains_key("rightEye");
    let forced = stored(doc).get("lookAt").and_then(|l| text(l, "type")).is_some_and(|t| t == "expression");
    let ex = expressions(doc, &mesh_node, &mut notes, eye_bones && !forced);
    let (spring, springs_report) = springs(doc, &mut notes);
    let fp = first_person(doc, &mesh_node, &mut notes);
    if strings(&stored(doc).get("meta").cloned().unwrap_or(Value::Null), "authors").is_empty() {
        notes.push("No author is set, so \"Unknown\" was written. Add an author name in the VRM details.".into());
    }
    analysis.warnings.extend(notes);
    let world = doc.world_matrices();
    let mut humanoid = Map::new();
    if let Some(sk) = doc.skeleton.as_ref() {
        for (slot, j) in &analysis.bones {
            if let Some(joint) = sk.joints.get(*j) {
                humanoid.insert(slot.clone(), json!({"node": joint.node}));
            }
        }
    }
    let mut vrm = Map::new();
    vrm.insert("specVersion".into(), json!("1.0"));
    vrm.insert("meta".into(), meta_value(doc));
    vrm.insert("humanoid".into(), json!({"humanBones": humanoid}));
    vrm.insert("lookAt".into(), look_at(doc, &analysis.bones, &ex.presets, &world));
    if let Some(e) = ex.value {
        vrm.insert("expressions".into(), e);
    }
    if let Some(f) = fp {
        vrm.insert("firstPerson".into(), f);
    }
    Compiled { vrm: Value::Object(vrm), spring, analysis, expressions: ex.report, springs: springs_report }
}

pub fn state(doc: &Document) -> Value {
    if let Some(copy) = shape_only(doc) {
        return state(&copy);
    }
    let c = compile(doc);
    let mut bones = Map::new();
    if let Some(sk) = doc.skeleton.as_ref() {
        for (slot, j) in &c.analysis.bones {
            if let Some(joint) = sk.joints.get(*j) {
                bones.insert(slot.clone(), json!(joint.name));
            }
        }
    }
    let missing: Vec<String> = required().into_iter().filter(|s| !c.analysis.bones.contains_key(s)).collect();
    json!({
        "ready": c.analysis.errors.is_empty(),
        "errors": c.analysis.errors,
        "warnings": c.analysis.warnings,
        "humanoid": {"count": c.analysis.bones.len(), "bones": bones, "missing": missing},
        "meta": c.vrm["meta"],
        "meta_stored": stored(doc).get("meta").is_some_and(Value::is_object),
        "lookAt": c.vrm["lookAt"],
        "expressions": c.expressions,
        "spring": c.springs,
    })
}

fn shape_only(doc: &Document) -> Option<Document> {
    let chan = doc.ext.get("face_hybrid")?.get("channels")?.get("jawOpen")?;
    if chan.get("driver").and_then(Value::as_str) != Some("bone") {
        return None;
    }
    let joint = chan.get("joint")?.as_str()?;
    let sign = finite(chan.get("sign")).unwrap_or(1.0) as f32;
    let angle = finite(chan.get("angle_degrees"))? as f32;
    let pivot = triple(chan.get("pivot"))?;
    let pivot = Vec3::new(pivot[0] as f32, pivot[1] as f32, pivot[2] as f32);
    let sk = doc.skeleton.as_ref()?;
    let jaw = sk.joints.iter().position(|j| j.name == joint)?;
    let axis = Mat4::from_cols_array(&sk.joints[jaw].inverse_bind).inverse().x_axis.truncate().try_normalize().unwrap_or(Vec3::X);
    let inside: Vec<bool> = (0..sk.joints.len())
        .map(|i| {
            let mut at = Some(i);
            while let Some(a) = at {
                if a == jaw {
                    return true;
                }
                at = sk.joints[a].parent;
            }
            false
        })
        .collect();
    let rot = glam::Mat3::from_axis_angle(axis * sign, angle.to_radians());
    let coupled: Vec<String> = doc
        .ext
        .get("face_hybrid")
        .and_then(|h| h.get("channels"))
        .and_then(Value::as_object)
        .map(|c| c.iter().filter(|(_, v)| v.get("jaw_rotated").and_then(Value::as_bool) == Some(true)).map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();
    let mut out = doc.clone();
    for mesh in out.meshes.iter_mut() {
        let Some(at) = mesh.morphs.iter().position(|m| m.name == "corr_jawOpen") else { continue };
        let turned: Vec<usize> = mesh.morphs.iter().enumerate().filter(|(_, m)| coupled.contains(&m.name)).map(|(i, _)| i).collect();
        let skin = mesh.skin.clone();
        let n = mesh.positions.len();
        for v in 0..n {
            let mut a = 0.0f32;
            for set in &skin {
                for k in 0..4 {
                    if set.weights[v][k] > 0.0 && inside.get(set.joints[v][k] as usize).copied().unwrap_or(false) {
                        a += set.weights[v][k];
                    }
                }
            }
            let a = a.min(1.0);
            let p = Vec3::from(mesh.positions[v]);
            let d = Vec3::from(mesh.morphs[at].positions[v]);
            let lin = glam::Mat3::IDENTITY * (1.0 - a) + rot * a;
            let full = a * ((rot * (p - pivot) + pivot) - p) + lin * d;
            mesh.morphs[at].positions[v] = full.to_array();
            for k in &turned {
                let own = Vec3::from(mesh.morphs[*k].positions[v]);
                mesh.morphs[*k].positions[v] = (lin * own).to_array();
            }
        }
        mesh.morphs[at].name = "jawOpen".to_string();
        mesh.morphs[at].normals.clear();
    }
    if let Some(list) = out.ext.get_mut("expressions").and_then(Value::as_array_mut) {
        for e in list.iter_mut() {
            if let Some(m) = e.get_mut("morphs").and_then(Value::as_array_mut) {
                for b in m.iter_mut().filter(|b| b.get("name").and_then(Value::as_str) == Some("corr_jawOpen")) {
                    b["name"] = json!("jawOpen");
                }
            }
            if let Some(j) = e.get_mut("joints").and_then(Value::as_array_mut) {
                j.retain(|b| b.get("joint").and_then(Value::as_str) != Some(joint));
                if j.is_empty() {
                    if let Some(o) = e.as_object_mut() {
                        o.remove("joints");
                    }
                }
            }
        }
    }
    if let Some(h) = out.ext.get_mut("face_hybrid") {
        h["profile"] = json!("shapes");
        h["channels"]["jawOpen"] = json!({"driver": "shape"});
        for name in &coupled {
            h["channels"][name] = json!({"driver": "shape"});
        }
    }
    Some(out)
}

pub fn to_vrm(doc: &mut Document) -> Result<(Vec<u8>, Value), String> {
    if let Some(mut copy) = shape_only(doc) {
        return to_vrm(&mut copy);
    }
    let c = compile(doc);
    if !c.analysis.errors.is_empty() {
        return Err(c.analysis.errors.join("; "));
    }
    let clips = std::mem::take(&mut doc.clips);
    let built = gltf_out::build(doc, None);
    doc.clips = clips;
    let (mut root, bin) = built?;
    let mut used = vec!["VRMC_vrm"];
    let mut extensions = Map::new();
    extensions.insert("VRMC_vrm".into(), c.vrm);
    if let Some(spring) = c.spring {
        used.push("VRMC_springBone");
        extensions.insert("VRMC_springBone".into(), spring);
    }
    let Some(obj) = root.as_object_mut() else { return Err("the glTF root is not an object".into()) };
    obj.insert("extensionsUsed".into(), json!(used));
    obj.insert("extensions".into(), Value::Object(extensions));
    let mut carried = Map::new();
    for k in CARRIED {
        if let Some(v) = doc.ext.get(k) {
            carried.insert(k.into(), v.clone());
        }
    }
    if carried.is_empty() {
        obj.remove("extras");
    } else {
        obj.insert("extras".into(), json!({"formrig": carried}));
    }
    let glb = gltf_out::pack(&root, bin)?;
    let report = json!({
        "humanoid": c.analysis.bones.len(),
        "expressions": c.expressions,
        "spring": c.springs,
        "warnings": c.analysis.warnings,
    });
    Ok((glb, report))
}

const V0_PRESETS: [(&str, &str); 17] = [
    ("happy", "joy"),
    ("angry", "angry"),
    ("sad", "sorrow"),
    ("relaxed", "fun"),
    ("aa", "a"),
    ("ih", "i"),
    ("ou", "u"),
    ("ee", "e"),
    ("oh", "o"),
    ("blink", "blink"),
    ("blinkLeft", "blink_l"),
    ("blinkRight", "blink_r"),
    ("lookUp", "lookup"),
    ("lookDown", "lookdown"),
    ("lookLeft", "lookleft"),
    ("lookRight", "lookright"),
    ("neutral", "neutral"),
];

fn v0_bone(slot: &str) -> String {
    for side in ["left", "right"] {
        match slot.strip_prefix(side) {
            Some("ThumbMetacarpal") => return format!("{side}ThumbProximal"),
            Some("ThumbProximal") => return format!("{side}ThumbIntermediate"),
            _ => {}
        }
    }
    slot.to_string()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn r6d(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn unity(v: [f64; 3], flip: bool) -> Value {
    let (x, z) = if flip { (-v[0], v[2]) } else { (v[0], -v[2]) };
    json!({"x": r6d(x) + 0.0, "y": r6d(v[1]) + 0.0, "z": r6d(z) + 0.0})
}

fn turn_vec(v: &mut [f32; 3]) {
    v[0] = -v[0];
    v[2] = -v[2];
}

fn turn(doc: &mut Document) {
    for n in doc.nodes.iter_mut() {
        turn_vec(&mut n.translation);
        n.rotation[0] = -n.rotation[0];
        n.rotation[2] = -n.rotation[2];
    }
    for m in doc.meshes.iter_mut() {
        m.positions.iter_mut().for_each(turn_vec);
        m.normals.iter_mut().for_each(turn_vec);
        for morph in m.morphs.iter_mut() {
            morph.positions.iter_mut().for_each(turn_vec);
            morph.normals.iter_mut().for_each(turn_vec);
        }
    }
    if let Some(sk) = doc.skeleton.as_mut() {
        for j in sk.joints.iter_mut() {
            for c in 0..4 {
                for r in 0..4 {
                    if (c == 0 || c == 2) != (r == 0 || r == 2) {
                        j.inverse_bind[c * 4 + r] = -j.inverse_bind[c * 4 + r];
                    }
                }
            }
        }
    }
}

fn subtree_len(doc: &Document, root: usize) -> usize {
    let mut count = 0;
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        count += 1;
        if let Some(node) = doc.nodes.get(n) {
            stack.extend(node.children.iter().copied());
        }
        if count > doc.nodes.len() {
            break;
        }
    }
    count
}

fn spheres(shape: &Value) -> Vec<([f64; 3], f64)> {
    if let Some(s) = shape.get("sphere") {
        return vec![(triple(s.get("offset")).unwrap_or([0.0; 3]), finite(s.get("radius")).unwrap_or(0.0))];
    }
    let Some(c) = shape.get("capsule") else { return Vec::new() };
    let a = triple(c.get("offset")).unwrap_or([0.0; 3]);
    let b = triple(c.get("tail")).unwrap_or([0.0; 3]);
    let r = finite(c.get("radius")).unwrap_or(0.0);
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let n = ((len / r.max(1e-4)).ceil() as usize + 1).clamp(2, 8);
    (0..n)
        .map(|k| {
            let s = k as f64 / (n - 1) as f64;
            ([a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s], r)
        })
        .collect()
}

fn meta0(m: &Value) -> Value {
    let get = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or("");
    let authors: Vec<&str> = m.get("authors").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let on = |k: &str| m.get(k).and_then(Value::as_bool).unwrap_or(false);
    let allowed = match get("avatarPermission") {
        "everyone" => "Everyone",
        "onlySeparatelyLicensedPerson" => "ExplicitlyLicensedPerson",
        _ => "OnlyAuthor",
    };
    let yes = |b: bool| if b { "Allow" } else { "Disallow" };
    let mut out = Map::new();
    out.insert("title".into(), json!(get("name")));
    out.insert("author".into(), json!(authors.join(", ")));
    out.insert("allowedUserName".into(), json!(allowed));
    out.insert("violentUssageName".into(), json!(yes(on("allowExcessivelyViolentUsage"))));
    out.insert("sexualUssageName".into(), json!(yes(on("allowExcessivelySexualUsage"))));
    out.insert("commercialUssageName".into(), json!(yes(get("commercialUsage") != "personalNonProfit")));
    out.insert("otherPermissionUrl".into(), json!(""));
    out.insert("texture".into(), json!(-1));
    if on("allowRedistribution") {
        out.insert("licenseName".into(), json!("Other"));
        let other = get("otherLicenseUrl");
        out.insert("otherLicenseUrl".into(), json!(if other.is_empty() { get("licenseUrl") } else { other }));
    } else {
        out.insert("licenseName".into(), json!("Redistribution_Prohibited"));
    }
    for (from, to) in [("version", "version"), ("contactInformation", "contactInformation")] {
        if !get(from).is_empty() {
            out.insert(to.into(), json!(get(from)));
        }
    }
    let refs: Vec<&str> = m.get("references").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if !refs.is_empty() {
        out.insert("reference".into(), json!(refs.join(", ")));
    }
    Value::Object(out)
}

fn degree_map(look: &Value, key: &str) -> Value {
    let r = look.get(key);
    json!({
        "curve": [0, 0, 0, 1, 1, 1, 1, 0],
        "xRange": finite(r.and_then(|x| x.get("inputMaxValue"))).unwrap_or(90.0),
        "yRange": finite(r.and_then(|x| x.get("outputScale"))).unwrap_or(10.0),
    })
}

pub fn to_vrm0(doc: &Document) -> Result<(Vec<u8>, Value), String> {
    if let Some(copy) = shape_only(doc) {
        return to_vrm0(&copy);
    }
    let c = compile(doc);
    let mut errors = c.analysis.errors.clone();
    if errors.is_empty() {
        for need in ["chest", "neck"] {
            if !c.analysis.bones.contains_key(need) {
                errors.push(format!("VRM 0.x requires a {need} bone and the skeleton has none"));
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let sk = doc.skeleton.as_ref().ok_or_else(|| "the document has no skeleton".to_string())?;
    let world = doc.world_matrices();
    let at = |slot: &str| c.analysis.bones.get(slot).and_then(|j| joint_pos(doc, &world, *j));
    let flip = match (at("leftUpperArm"), at("rightUpperArm")) {
        (Some(l), Some(r)) => l.x >= r.x,
        _ => true,
    };
    let mut work = doc.clone();
    work.clips.clear();
    if flip {
        turn(&mut work);
    }
    let (mut root, bin) = gltf_out::build(&work, None)?;
    let node_mesh: Vec<Option<usize>> = root
        .get("nodes")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|n| n.get("mesh").and_then(Value::as_u64).map(|m| m as usize)).collect())
        .unwrap_or_default();
    let mut notes: Vec<String> = Vec::new();
    let empty: Vec<Value> = Vec::new();

    let mut groups: Vec<Value> = Vec::new();
    let mut overrides = false;
    if let Some(e) = c.vrm.get("expressions") {
        for (section, custom) in [("preset", false), ("custom", true)] {
            let Some(map) = e.get(section).and_then(Value::as_object) else { continue };
            for (key, def) in map {
                let found = if custom { None } else { V0_PRESETS.iter().find(|(k, _)| k == key).map(|(_, p)| p.to_string()) };
                let (name, preset) = match found {
                    Some(p) => (capital(&p), p),
                    None => (key.clone(), "unknown".to_string()),
                };
                let mut seen = HashSet::new();
                let mut binds: Vec<Value> = Vec::new();
                for b in def.get("morphTargetBinds").and_then(Value::as_array).unwrap_or(&empty) {
                    let (Some(node), Some(index)) = (b.get("node").and_then(Value::as_u64), b.get("index").and_then(Value::as_u64)) else { continue };
                    let Some(mesh) = node_mesh.get(node as usize).copied().flatten() else { continue };
                    if seen.insert((mesh, index)) {
                        let w = finite(b.get("weight")).unwrap_or(0.0).clamp(0.0, 1.0) * 100.0;
                        binds.push(json!({"mesh": mesh, "index": index, "weight": r6d(w)}));
                    }
                }
                for k in ["overrideBlink", "overrideLookAt", "overrideMouth"] {
                    if def.get(k).and_then(Value::as_str).is_some_and(|m| m != "none") {
                        overrides = true;
                    }
                }
                groups.push(json!({
                    "name": name,
                    "presetName": preset,
                    "binds": binds,
                    "isBinary": def.get("isBinary").and_then(Value::as_bool).unwrap_or(false),
                    "materialValues": [],
                }));
            }
        }
    }
    if overrides {
        notes.push("expression override modes exist only in VRM 1.0 and were left out".into());
    }

    let mut collider_groups: Vec<Value> = Vec::new();
    let mut bone_groups: Vec<Value> = Vec::new();
    if let Some(sp) = &c.spring {
        let colliders = sp.get("colliders").and_then(Value::as_array).unwrap_or(&empty);
        let mut group_map: Vec<Vec<usize>> = Vec::new();
        let mut capsules = 0usize;
        for g in sp.get("colliderGroups").and_then(Value::as_array).unwrap_or(&empty) {
            let mut by_node: Vec<(u64, Vec<Value>)> = Vec::new();
            for ci in g.get("colliders").and_then(Value::as_array).unwrap_or(&empty).iter().filter_map(Value::as_u64) {
                let Some(col) = colliders.get(ci as usize) else { continue };
                let Some(node) = col.get("node").and_then(Value::as_u64) else { continue };
                let shape = col.get("shape").cloned().unwrap_or(Value::Null);
                if shape.get("capsule").is_some() {
                    capsules += 1;
                }
                let at = match by_node.iter().position(|(n, _)| *n == node) {
                    Some(p) => p,
                    None => {
                        by_node.push((node, Vec::new()));
                        by_node.len() - 1
                    }
                };
                for (o, r) in spheres(&shape) {
                    by_node[at].1.push(json!({"offset": unity(o, flip), "radius": r6d(r)}));
                }
            }
            let mut idx = Vec::new();
            for (node, cols) in by_node {
                collider_groups.push(json!({"node": node, "colliders": cols}));
                idx.push(collider_groups.len() - 1);
            }
            group_map.push(idx);
        }
        if capsules > 0 {
            notes.push(format!("{capsules} capsule collider(s) were written as rows of spheres, VRM 0.x has spheres only"));
        }
        for s in sp.get("springs").and_then(Value::as_array).unwrap_or(&empty) {
            let joints = s.get("joints").and_then(Value::as_array).unwrap_or(&empty);
            let Some(first) = joints.first().and_then(|j| j.get("node")).and_then(Value::as_u64) else { continue };
            let last = joints.last().and_then(|j| j.get("node")).and_then(Value::as_u64).unwrap_or(first);
            let used = &joints[..joints.len().saturating_sub(1).max(1)];
            let mean = |key: &str| used.iter().filter_map(|j| finite(j.get(key))).sum::<f64>() / used.len() as f64;
            let dir = triple(joints[0].get("gravityDir")).unwrap_or([0.0, -1.0, 0.0]);
            let name = s.get("name").and_then(Value::as_str).unwrap_or("spring");
            let hits: Vec<usize> = s
                .get("colliderGroups")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|g| group_map.get(g as usize))
                .flatten()
                .copied()
                .collect();
            let covered = path_up(doc, last as usize, first as usize).len();
            let below = subtree_len(doc, first as usize);
            if below > covered {
                notes.push(format!("spring {name}: VRM 0.x sways everything under the root, so {} more node(s) outside the chain will move too", below - covered));
            }
            let mut g = Map::new();
            g.insert("comment".into(), json!(name));
            g.insert("stiffiness".into(), json!(r6d(mean("stiffness"))));
            g.insert("gravityPower".into(), json!(r6d(mean("gravityPower"))));
            g.insert("gravityDir".into(), unity(dir, flip));
            g.insert("dragForce".into(), json!(r6d(mean("dragForce"))));
            g.insert("hitRadius".into(), json!(r6d(mean("hitRadius"))));
            if let Some(center) = s.get("center").and_then(Value::as_u64) {
                g.insert("center".into(), json!(center));
            }
            g.insert("bones".into(), json!([first]));
            g.insert("colliderGroups".into(), json!(hits));
            bone_groups.push(Value::Object(g));
        }
    }

    let mut human: Vec<Value> = Vec::new();
    for (slot, j) in &c.analysis.bones {
        if let Some(joint) = sk.joints.get(*j) {
            human.push(json!({"bone": v0_bone(slot), "node": joint.node, "useDefaultValues": true}));
        }
    }
    let look = c.vrm.get("lookAt").cloned().unwrap_or(Value::Null);
    let mut first_person = Map::new();
    if let Some(head) = c.analysis.bones.get("head").and_then(|j| sk.joints.get(*j)) {
        first_person.insert("firstPersonBone".into(), json!(head.node));
    }
    let offset = triple(look.get("offsetFromHeadBone")).unwrap_or([0.0, 0.06, 0.0]);
    first_person.insert("firstPersonBoneOffset".into(), unity(offset, flip));
    let mut annotations: Vec<Value> = Vec::new();
    let mut seen_mesh = HashSet::new();
    let flags = [("auto", "Auto"), ("both", "Both"), ("thirdPersonOnly", "ThirdPersonOnly"), ("firstPersonOnly", "FirstPersonOnly")];
    for a in c.vrm.get("firstPerson").and_then(|f| f.get("meshAnnotations")).and_then(Value::as_array).unwrap_or(&empty) {
        let Some(mesh) = a.get("node").and_then(Value::as_u64).and_then(|n| node_mesh.get(n as usize).copied().flatten()) else { continue };
        let kind = a.get("type").and_then(Value::as_str).unwrap_or("auto");
        let flag = flags.iter().find(|(k, _)| *k == kind).map_or("Auto", |(_, v)| *v);
        if seen_mesh.insert(mesh) {
            annotations.push(json!({"mesh": mesh, "firstPersonFlag": flag}));
        }
    }
    first_person.insert("meshAnnotations".into(), Value::Array(annotations));
    first_person.insert("lookAtTypeName".into(), json!(if look.get("type").and_then(Value::as_str) == Some("expression") { "BlendShape" } else { "Bone" }));
    for (from, to) in [
        ("rangeMapHorizontalInner", "lookAtHorizontalInner"),
        ("rangeMapHorizontalOuter", "lookAtHorizontalOuter"),
        ("rangeMapVerticalDown", "lookAtVerticalDown"),
        ("rangeMapVerticalUp", "lookAtVerticalUp"),
    ] {
        first_person.insert(to.into(), degree_map(&look, from));
    }

    let materials: Vec<Value> = work
        .materials
        .iter()
        .map(|m| {
            json!({
                "name": m.name,
                "shader": "VRM_USE_GLTFSHADER",
                "renderQueue": match gltf_out::alpha_mode(m) {
                    AlphaMode::Blend => 3000,
                    AlphaMode::Mask => 2450,
                    AlphaMode::Auto | AlphaMode::Opaque => 2000,
                },
                "floatProperties": {},
                "vectorProperties": {},
                "textureProperties": {},
                "keywordMap": {},
                "tagMap": {},
            })
        })
        .collect();

    let mut ext = Map::new();
    ext.insert("exporterVersion".into(), json!(format!("FormRig-{}", crate::APP_VERSION)));
    ext.insert("meta".into(), meta0(&c.vrm["meta"]));
    ext.insert(
        "humanoid".into(),
        json!({"humanBones": human, "armStretch": 0.05, "legStretch": 0.05, "upperArmTwist": 0.5, "lowerArmTwist": 0.5, "upperLegTwist": 0.5, "lowerLegTwist": 0.5, "feetSpacing": 0, "hasTranslationDoF": false}),
    );
    ext.insert("firstPerson".into(), Value::Object(first_person));
    ext.insert("blendShapeMaster".into(), json!({"blendShapeGroups": groups}));
    ext.insert("secondaryAnimation".into(), json!({"boneGroups": bone_groups, "colliderGroups": collider_groups}));
    ext.insert("materialProperties".into(), Value::Array(materials));

    let Some(obj) = root.as_object_mut() else { return Err("the glTF root is not an object".into()) };
    obj.insert("extensionsUsed".into(), json!(["VRM"]));
    obj.insert("extensions".into(), json!({"VRM": Value::Object(ext)}));
    let mut carried = Map::new();
    for k in CARRIED {
        if let Some(v) = doc.ext.get(k) {
            carried.insert(k.into(), v.clone());
        }
    }
    if carried.is_empty() {
        obj.remove("extras");
    } else {
        obj.insert("extras".into(), json!({"formrig": carried}));
    }
    let glb = gltf_out::pack(&root, bin)?;
    let mut warnings: Vec<String> = c.analysis.warnings.iter().filter(|w| !w.contains("VRM 1.0 characters face +Z")).cloned().collect();
    if flip {
        warnings.push("the model was turned 180 degrees about Y, because VRM 0.x characters face -Z".into());
    }
    warnings.extend(notes);
    let report = json!({
        "version": "0",
        "humanoid": c.analysis.bones.len(),
        "turned": flip,
        "expressions": c.expressions,
        "spring": {"colliderGroups": collider_groups.len(), "boneGroups": bone_groups.len(), "source": c.springs},
        "warnings": warnings,
    });
    Ok((glb, report))
}
