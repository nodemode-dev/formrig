use std::collections::{BTreeMap, HashMap};

use frg_core::{Document, Side};
use frg_rig::LimbKind;

use crate::tables::{self, Table, Target};
use crate::topo;

#[derive(Debug, Clone)]
pub struct JointMap {
    pub joint: String,
    pub index: usize,
    pub canonical: String,
    pub confidence: f32,
    pub via: &'static str,
}

#[derive(Debug, Clone)]
pub struct Unmapped {
    pub joint: String,
    pub index: usize,
    pub kind: &'static str,
}

#[derive(Debug, Clone)]
pub struct Detection {
    pub convention: String,
    pub status: Option<String>,
    pub label: String,
    pub confidence: f32,
    pub scores: Vec<(String, f32)>,
    pub joints: Vec<JointMap>,
    pub unmapped: Vec<Unmapped>,
    pub missing: Vec<String>,
    pub joint_count: usize,
}

pub(crate) struct Slots {
    pub by_joint: Vec<Option<(String, f32, &'static str)>>,
    pub used: HashMap<String, usize>,
}

impl Slots {
    pub fn new(n: usize) -> Slots {
        Slots { by_joint: vec![None; n], used: HashMap::new() }
    }

    pub fn put(&mut self, slot: &str, joint: usize, conf: f32, via: &'static str) -> bool {
        if joint >= self.by_joint.len() || self.by_joint[joint].is_some() || self.used.contains_key(slot) || !tables::is_slot(slot) {
            return false;
        }
        self.used.insert(slot.to_string(), joint);
        self.by_joint[joint] = Some((slot.to_string(), conf, via));
        true
    }
}

struct Matched {
    slots: Slots,
    exact: usize,
    extras: usize,
}

const GENERIC_EXTRAS: [&str; 9] = ["twist", "corrective", "helper", "ikfoot", "ikhand", "metacarpal", "headtop", "site", "volume"];

fn is_extra(conv: &tables::Conv, name: &str) -> bool {
    let rest = tables::strip_prefix(conv, name).unwrap_or(name);
    let key = tables::norm(rest);
    let lower = rest.to_ascii_lowercase();
    key.ends_with("end") || lower.contains("_end") || lower.contains("leaf") || GENERIC_EXTRAS.iter().any(|g| key.contains(g)) || conv.extras.iter().any(|e| hint_hits(e, &key, &lower))
}

fn hint_hits(hint: &str, key: &str, lower: &str) -> bool {
    let first = hint.chars().next().is_some_and(|c| !c.is_ascii_alphanumeric());
    let last = hint.chars().last().is_some_and(|c| !c.is_ascii_alphanumeric());
    let hint = hint.to_ascii_lowercase();
    if last {
        lower.starts_with(&hint)
    } else if first {
        lower.contains(&hint)
    } else {
        key.contains(&tables::norm(&hint))
    }
}

fn match_table(t: &Table, names: &[String]) -> Matched {
    let mut slots = Slots::new(names.len());
    let mut exact = 0;
    let mut chains: BTreeMap<String, Vec<(usize, usize, f32)>> = BTreeMap::new();
    let shift = t.conv.fingers.as_ref().is_some_and(|f| !f.thumb_v0.is_empty())
        && names.iter().any(|n| tables::strip_prefix(t.conv, n).is_some_and(|r| tables::norm(r).ends_with("thumbintermediate")));
    for (j, name) in names.iter().enumerate() {
        let Some(rest) = tables::strip_prefix(t.conv, name) else { continue };
        let key = tables::norm(rest);
        let Some(&ei) = t.lookup.get(&key) else { continue };
        let e = &t.entries[ei];
        let conf = if e.variant {
            0.9
        } else if rest == e.name {
            1.0
        } else {
            0.95
        };
        if conf >= 1.0 {
            exact += 1;
        }
        match &e.target {
            Target::Slot(s) => {
                if shift && !e.v0 && s.ends_with("ThumbProximal") {
                    slots.put(&s.replace("ThumbProximal", "ThumbMetacarpal"), j, conf, "name");
                } else {
                    slots.put(s, j, conf, "name");
                }
            }
            Target::Chain(c, i) => chains.entry(c.clone()).or_default().push((*i, j, conf)),
        }
    }
    for (c, mut hits) in chains {
        hits.sort_by_key(|h| h.0);
        hits.dedup_by_key(|h| h.0);
        let picks = tables::chain_slots(&c, hits.len());
        let long = hits.len() > 3;
        for (k, (_, j, conf)) in hits.iter().enumerate() {
            let slot = picks[k];
            if !slot.is_empty() {
                slots.put(slot, *j, if long && c == "spine" { conf * 0.9 } else { *conf }, "name");
            }
        }
    }
    let extras = names.iter().enumerate().filter(|(j, n)| slots.by_joint[*j].is_none() && is_extra(t.conv, n)).count();
    Matched { slots, exact, extras }
}

fn score_of(m: &Matched, n: usize) -> f32 {
    let core = tables::required().iter().filter(|s| m.slots.used.contains_key(**s)).count() as f32 / tables::required().len() as f32;
    let matched = m.slots.used.len() as f32;
    let eligible = (n.saturating_sub(m.extras)).max(1) as f32;
    let plain = (matched / eligible * 2.0).min(1.0);
    core * (0.5 + 0.5 * plain) + 0.001 * m.exact as f32 / n.max(1) as f32
}

fn alias_pass(names: &[String], slots: &mut Slots) {
    let convention = frg_anim::detect(names);
    for (j, n) in names.iter().enumerate() {
        if slots.by_joint[j].is_some() {
            continue;
        }
        if let Some(slot) = frg_anim::canonical(n, convention) {
            slots.put(&slot, j, 0.75, "alias");
        }
    }
}

fn limbs_pass(doc: &Document, slots: &mut Slots) {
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
                slots.put(&format!("{side}{b}"), *j, 0.5, "limbs");
            }
        }
        if matches!(l.kind, LimbKind::Head | LimbKind::Neck | LimbKind::Jaw | LimbKind::Eye | LimbKind::Toe) {
            if let Some(j) = l.joints.first() {
                slots.put(&l.name, *j, 0.5, "limbs");
            }
        }
        if l.kind == LimbKind::Spine && !slots.used.contains_key("hips") && !slots.used.contains_key("spine") {
            for (k, slot) in ["hips", "spine", "chest", "upperChest"].iter().enumerate() {
                if let Some(j) = l.joints.get(k) {
                    slots.put(slot, *j, 0.5, "limbs");
                }
            }
        }
    }
}

fn finish(doc: &Document, conv: Option<&'static tables::Conv>, score: f32, scores: Vec<(String, f32)>, slots: Slots, names: &[String]) -> Detection {
    let mut joints = Vec::new();
    let mut unmapped = Vec::new();
    for (i, name) in names.iter().enumerate() {
        match &slots.by_joint[i] {
            Some((c, conf, via)) => joints.push(JointMap { joint: name.clone(), index: i, canonical: c.clone(), confidence: *conf, via }),
            None => {
                let in_table = conv.and_then(|c| tables::table(&c.id)).is_some_and(|t| tables::strip_prefix(t.conv, name).is_some_and(|r| t.lookup.contains_key(&tables::norm(r))));
                let extra = in_table || conv.map_or_else(|| is_extra(&tables::Conv::default(), name), |c| is_extra(c, name));
                unmapped.push(Unmapped { joint: name.clone(), index: i, kind: if extra { "known_extra" } else { "unknown" } });
            }
        }
    }
    let missing = tables::required().iter().filter(|s| !slots.used.contains_key(**s)).map(|s| s.to_string()).collect();
    let _ = doc;
    let (convention, label) = match conv {
        Some(c) => (c.id.clone(), c.label.clone()),
        None if joints.is_empty() => ("none".to_string(), "No humanoid found".to_string()),
        None => ("unknown".to_string(), "Unrecognised humanoid".to_string()),
    };
    let confidence = if conv.is_some() { score.min(1.0) } else if joints.is_empty() { 0.0 } else { (joints.iter().map(|j| j.confidence).sum::<f32>() / names.len().max(1) as f32).min(0.5) };
    let status = conv.map(|c| c.status.clone());
    Detection { convention, status, label, confidence, scores, joints, unmapped, missing, joint_count: names.len() }
}

pub fn detect(doc: &Document) -> Detection {
    let names: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    if names.is_empty() {
        return finish(doc, None, 0.0, Vec::new(), Slots::new(0), &names);
    }
    let mut scored: Vec<(f32, Matched, &'static Table)> = tables::tables().iter().map(|t| {
        let m = match_table(t, &names);
        (score_of(&m, names.len()), m, t)
    }).collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let scores: Vec<(String, f32)> = scored.iter().map(|(s, _, t)| (t.conv.id.clone(), (*s).min(1.0))).collect();
    let (best, matched, table) = scored.swap_remove(0);
    let (mut slots, conv) = if best >= 0.4 { (matched.slots, Some(table.conv)) } else { (Slots::new(names.len()), None) };
    alias_pass(&names, &mut slots);
    limbs_pass(doc, &mut slots);
    if slots.used.len() < 10 {
        topo::fill(doc, &mut slots);
    }
    if !slots.used.contains_key("chest") {
        if let Some(j) = slots.used.remove("upperChest") {
            slots.used.insert("chest".to_string(), j);
            if let Some(e) = slots.by_joint[j].as_mut() {
                e.0 = "chest".to_string();
            }
        }
    }
    finish(doc, conv, best, scores, slots, &names)
}
