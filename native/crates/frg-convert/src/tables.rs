use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde::Deserialize;

const RAW: &str = include_str!("../assets/profiles.json");

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Side {
    pub left: String,
    pub right: String,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Fingers {
    pub pattern: String,
    pub names: BTreeMap<String, String>,
    pub thumb: Vec<String>,
    pub other: Vec<String>,
    #[serde(default)]
    pub thumb_v0: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Conv {
    pub id: String,
    pub label: String,
    pub status: String,
    pub sources: Vec<String>,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub prefix_out: String,
    #[serde(default)]
    pub variants: Vec<String>,
    #[serde(default)]
    pub central: BTreeMap<String, String>,
    #[serde(default)]
    pub chains: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub limb_pattern: String,
    #[serde(default)]
    pub limbs: BTreeMap<String, String>,
    #[serde(default)]
    pub fingers: Option<Fingers>,
    #[serde(default)]
    pub extras: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Profiles {
    conventions: Vec<Conv>,
}

pub const FINGER_ORDER: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Little"];
pub const THUMB_STAGES: [&str; 3] = ["Metacarpal", "Proximal", "Distal"];
pub const OTHER_STAGES: [&str; 3] = ["Proximal", "Intermediate", "Distal"];

pub fn conventions() -> &'static [Conv] {
    static CELL: OnceLock<Vec<Conv>> = OnceLock::new();
    CELL.get_or_init(|| serde_json::from_str::<Profiles>(RAW).map(|p| p.conventions).unwrap_or_default())
}

pub fn find(id: &str) -> Option<&'static Conv> {
    conventions().iter().find(|c| c.id == id)
}

pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

pub fn slots() -> &'static [String] {
    static CELL: OnceLock<Vec<String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let mut v: Vec<String> = ["hips", "spine", "chest", "upperChest", "neck", "head", "jaw"].iter().map(|s| s.to_string()).collect();
        for side in ["left", "right"] {
            v.push(format!("{side}Eye"));
        }
        for side in ["left", "right"] {
            for b in ["Shoulder", "UpperArm", "LowerArm", "Hand"] {
                v.push(format!("{side}{b}"));
            }
            for f in FINGER_ORDER {
                let stages = if f == "Thumb" { THUMB_STAGES } else { OTHER_STAGES };
                for s in stages {
                    v.push(format!("{side}{f}{s}"));
                }
            }
        }
        for side in ["left", "right"] {
            for b in ["UpperLeg", "LowerLeg", "Foot", "Toes"] {
                v.push(format!("{side}{b}"));
            }
        }
        v
    })
}

pub fn is_slot(s: &str) -> bool {
    slots().iter().any(|x| x == s)
}

pub fn required() -> &'static [&'static str] {
    &["hips", "spine", "head", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm", "rightLowerArm", "rightHand", "leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot"]
}

fn fill(pattern: &str, side: &str, base: &str, finger: &str, stage: &str) -> String {
    pattern.replace("{S}", side).replace("{b}", base).replace("{f}", finger).replace("{n}", stage)
}

#[derive(Debug, Clone)]
pub enum Target {
    Slot(String),
    Chain(String, usize),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub target: Target,
    pub variant: bool,
    pub v0: bool,
}

pub struct Table {
    pub conv: &'static Conv,
    pub entries: Vec<Entry>,
    pub lookup: HashMap<String, usize>,
    pub chain_len: BTreeMap<String, usize>,
}

pub fn side_token(conv: &Conv, side: &str) -> String {
    if side == "left" {
        conv.side.left.clone()
    } else {
        conv.side.right.clone()
    }
}

fn entries_of(conv: &Conv) -> Vec<Entry> {
    let mut out = Vec::new();
    let add = |name: String, target: Target, variant: bool, out: &mut Vec<Entry>| out.push(Entry { name, target, variant, v0: false });
    for (slot, name) in &conv.central {
        add(name.clone(), Target::Slot(slot.clone()), false, &mut out);
        for v in &conv.variants {
            add(split_variant(name, v), Target::Slot(slot.clone()), true, &mut out);
        }
    }
    for (chain, names) in &conv.chains {
        for (i, name) in names.iter().enumerate() {
            add(name.clone(), Target::Chain(chain.clone(), i), false, &mut out);
            for v in &conv.variants {
                add(split_variant(name, v), Target::Chain(chain.clone(), i), true, &mut out);
            }
        }
    }
    for side in ["left", "right"] {
        let tok = side_token(conv, side);
        for (slot, base) in &conv.limbs {
            let slot_name = format!("{side}{slot}");
            add(fill(&conv.limb_pattern, &tok, base, "", ""), Target::Slot(slot_name.clone()), false, &mut out);
            for v in &conv.variants {
                add(fill(&conv.limb_pattern, &tok, &format!("{base}{v}"), "", ""), Target::Slot(slot_name.clone()), true, &mut out);
            }
        }
        if let Some(fg) = &conv.fingers {
            for f in FINGER_ORDER {
                let Some(fname) = fg.names.get(f) else { continue };
                let (stages, strings) = if f == "Thumb" { (THUMB_STAGES, &fg.thumb) } else { (OTHER_STAGES, &fg.other) };
                for (k, st) in stages.iter().enumerate() {
                    let Some(text) = strings.get(k) else { continue };
                    let slot_name = format!("{side}{f}{st}");
                    add(fill(&fg.pattern, &tok, "", fname, text), Target::Slot(slot_name.clone()), false, &mut out);
                    for v in &conv.variants {
                        add(fill(&fg.pattern, &tok, "", &format!("{fname}{v}"), text), Target::Slot(slot_name.clone()), true, &mut out);
                    }
                }
            }
            if let Some(fname) = fg.names.get("Thumb") {
                for (k, text) in fg.thumb_v0.iter().enumerate() {
                    let slot_name = format!("{side}Thumb{}", THUMB_STAGES[k.min(2)]);
                    out.push(Entry { name: fill(&fg.pattern, &tok, "", fname, text), target: Target::Slot(slot_name), variant: false, v0: true });
                }
            }
        }
    }
    out
}

fn split_variant(name: &str, variant: &str) -> String {
    match name.rfind('.') {
        Some(at) => format!("{}{}{}", &name[..at], variant, &name[at..]),
        None => format!("{name}{variant}"),
    }
}

pub fn tables() -> &'static [Table] {
    static CELL: OnceLock<Vec<Table>> = OnceLock::new();
    CELL.get_or_init(|| {
        conventions()
            .iter()
            .map(|conv| {
                let entries = entries_of(conv);
                let mut lookup = HashMap::new();
                for (i, e) in entries.iter().enumerate() {
                    lookup.entry(norm(&e.name)).or_insert(i);
                }
                let chain_len = conv.chains.iter().map(|(k, v)| (k.clone(), v.len())).collect();
                Table { conv, entries, lookup, chain_len }
            })
            .collect()
    })
}

pub fn table(id: &str) -> Option<&'static Table> {
    tables().iter().find(|t| t.conv.id == id)
}

pub fn chain_slots(chain: &str, count: usize) -> Vec<&'static str> {
    match chain {
        "spine" => match count {
            0 => vec![],
            1 => vec!["spine"],
            2 => vec!["spine", "chest"],
            3 => vec!["spine", "chest", "upperChest"],
            n => {
                let mut v = vec![""; n];
                v[0] = "spine";
                v[(n - 1) / 2] = "chest";
                v[n - 1] = "upperChest";
                v
            }
        },
        "neck" => {
            let mut v = vec![""; count];
            if count > 0 {
                v[0] = "neck";
            }
            v
        }
        _ => vec![""; count],
    }
}

pub fn strip_prefix<'a>(conv: &Conv, name: &'a str) -> Option<&'a str> {
    let base = match name.rfind(':') {
        Some(at) if conv.prefix.is_empty() || !name.to_ascii_lowercase().starts_with(&conv.prefix.to_ascii_lowercase()) => &name[at + 1..],
        _ => name,
    };
    if conv.prefix.is_empty() {
        return Some(base);
    }
    let lower = base.to_ascii_lowercase();
    let pre = conv.prefix.to_ascii_lowercase();
    if !lower.starts_with(&pre) {
        return None;
    }
    let mut rest = &base[pre.len()..];
    rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    rest = rest.trim_start_matches([':', '_', '.']);
    Some(rest)
}

pub fn name_for(table: &Table, canonical: &str) -> Option<String> {
    let conv = table.conv;
    if let Some(e) = table.entries.iter().find(|e| !e.variant && !e.v0 && matches!(&e.target, Target::Slot(s) if s == canonical)) {
        return Some(format!("{}{}", conv.prefix_out, e.name));
    }
    for (chain, names) in &conv.chains {
        let used = if chain == "spine" { names.len().min(3) } else { 1 };
        let slots = chain_slots(chain, used);
        if let Some(i) = slots.iter().position(|s| *s == canonical) {
            return names.get(i).map(|n| format!("{}{}", conv.prefix_out, n));
        }
    }
    None
}
