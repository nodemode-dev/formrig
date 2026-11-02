use frg_core::Document;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    UpperArm,
    LowerArm,
    Hand,
    UpperLeg,
    LowerLeg,
    Foot,
    Other,
}

fn strip(s: &str) -> &str {
    let s = match s.rfind(':') {
        Some(i) => &s[i + 1..],
        None => s,
    };
    if let Some(rest) = s.strip_prefix("mixamorig") {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        return rest.trim_start_matches(['_', ':', '.', '-']);
    }
    s
}

fn split_side(s: &str) -> (String, i8) {
    for (p, side) in [("left", 1i8), ("right", -1)] {
        if let Some(rest) = s.strip_prefix(p) {
            if !rest.is_empty() {
                return (rest.trim_start_matches(['_', '.', '-', ' ']).to_string(), side);
            }
        }
    }
    for (suffix, side) in [("_l", 1i8), (".l", 1), ("-l", 1), ("_left", 1), (".left", 1), ("_r", -1), (".r", -1), ("-r", -1), ("_right", -1), (".right", -1)] {
        if let Some(rest) = s.strip_suffix(suffix) {
            if !rest.is_empty() {
                return (rest.to_string(), side);
            }
        }
    }
    for (p, side) in [("l_", 1i8), ("l.", 1), ("r_", -1), ("r.", -1)] {
        if let Some(rest) = s.strip_prefix(p) {
            if rest.len() > 2 {
                return (rest.to_string(), side);
            }
        }
    }
    (s.to_string(), 0)
}

pub fn is_helper(name: &str) -> bool {
    name.ends_with("_vol") || name.contains("_twist_")
}

pub fn role(name: &str) -> (Kind, i8) {
    let lower = name.to_lowercase();
    let (stripped, side) = split_side(strip(&lower));
    let c: String = stripped.chars().filter(|ch| ch.is_alphanumeric()).collect();
    if is_helper(name) || c.contains("twist") || c.contains("roll") || c.contains("finger") || c.contains("metacarpal") {
        return (Kind::Other, side);
    }
    for f in ["thumb", "index", "middle", "ring", "pinky", "little"] {
        if c.contains(f) {
            return (Kind::Other, side);
        }
    }
    let kind = if c == "arm" || c.starts_with("upperarm") {
        Kind::UpperArm
    } else if c == "forearm" || c.starts_with("lowerarm") || c.starts_with("forearm") {
        Kind::LowerArm
    } else if c == "hand" || c == "wrist" || c.starts_with("wrist") || (c.starts_with("hand") && c.len() <= 6) {
        Kind::Hand
    } else if c == "upleg" || c.starts_with("upperleg") || c.starts_with("thigh") {
        Kind::UpperLeg
    } else if c == "leg" || c.starts_with("lowerleg") || c.starts_with("calf") || c.starts_with("shin") {
        Kind::LowerLeg
    } else if c == "foot" || c.starts_with("foot") || c.starts_with("ankle") {
        Kind::Foot
    } else {
        Kind::Other
    };
    (kind, side)
}

pub struct Chain {
    pub side: i8,
    pub upper: Option<usize>,
    pub lower: Option<usize>,
    pub end: Option<usize>,
}

pub struct Found {
    pub arms: Vec<Chain>,
    pub legs: Vec<Chain>,
}

fn pick(doc: &Document, kind: Kind, side: i8) -> Option<usize> {
    let sk = doc.skeleton.as_ref()?;
    let roles: Vec<(Kind, i8)> = sk.joints.iter().map(|j| role(&j.name)).collect();
    (0..sk.joints.len()).find(|&i| {
        roles[i] == (kind, side) && sk.joints[i].parent.is_none_or(|p| roles.get(p).is_none_or(|r| r.0 != kind))
    })
}

pub fn find(doc: &Document) -> Found {
    let mut arms = Vec::new();
    let mut legs = Vec::new();
    for side in [1i8, -1] {
        arms.push(Chain { side, upper: pick(doc, Kind::UpperArm, side), lower: pick(doc, Kind::LowerArm, side), end: pick(doc, Kind::Hand, side) });
        legs.push(Chain { side, upper: pick(doc, Kind::UpperLeg, side), lower: pick(doc, Kind::LowerLeg, side), end: pick(doc, Kind::Foot, side) });
    }
    Found { arms, legs }
}
