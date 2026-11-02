use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Root,
    Hips,
    Spine,
    Neck,
    Head,
    Face,
    Shoulder,
    UpperArm,
    LowerArm,
    Hand,
    Finger,
    UpperLeg,
    LowerLeg,
    Foot,
    Toes,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limb {
    Core,
    ArmL,
    ArmR,
    LegL,
    LegR,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Role {
    pub kind: Kind,
    pub side: i8,
    pub finger: u8,
    pub key: String,
}

impl Role {
    pub fn limb(&self) -> Limb {
        match self.kind {
            Kind::Root | Kind::Hips | Kind::Spine | Kind::Neck | Kind::Head | Kind::Face => Limb::Core,
            Kind::Shoulder | Kind::UpperArm | Kind::LowerArm | Kind::Hand | Kind::Finger => match self.side {
                1 => Limb::ArmL,
                -1 => Limb::ArmR,
                _ => Limb::Unknown,
            },
            Kind::UpperLeg | Kind::LowerLeg | Kind::Foot | Kind::Toes => match self.side {
                1 => Limb::LegL,
                -1 => Limb::LegR,
                _ => Limb::Unknown,
            },
            Kind::Other => Limb::Unknown,
        }
    }
}

fn strip_prefix(s: &str) -> &str {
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

fn finger_id(c: &str) -> Option<u8> {
    if c.contains("thumb") {
        Some(0)
    } else if c.contains("index") {
        Some(1)
    } else if c.contains("middle") {
        Some(2)
    } else if c.contains("ring") {
        Some(3)
    } else if c.contains("pinky") || c.contains("little") {
        Some(4)
    } else {
        None
    }
}

fn kind_of(c: &str) -> (Kind, u8) {
    if let Some(f) = finger_id(c) {
        return (Kind::Finger, f);
    }
    let k = match c {
        "root" | "armature" | "reference" | "rootnode" => Kind::Root,
        "hips" | "hip" | "pelvis" => Kind::Hips,
        "shoulder" | "clavicle" | "collar" => Kind::Shoulder,
        "arm" | "upperarm" => Kind::UpperArm,
        "forearm" | "lowerarm" => Kind::LowerArm,
        "hand" | "wrist" => Kind::Hand,
        "upleg" | "upperleg" | "thigh" => Kind::UpperLeg,
        "leg" | "lowerleg" | "calf" | "shin" => Kind::LowerLeg,
        "foot" => Kind::Foot,
        "toebase" | "toes" | "toe" | "ball" => Kind::Toes,
        _ => {
            if c.starts_with("spine") || c.starts_with("chest") || c.starts_with("upperchest") || c.starts_with("abdomen") || c.starts_with("torso") {
                Kind::Spine
            } else if c.starts_with("neck") {
                Kind::Neck
            } else if c.starts_with("head") {
                Kind::Head
            } else if c.starts_with("eye") || c.starts_with("jaw") || c.starts_with("tongue") || c.starts_with("teeth") {
                Kind::Face
            } else if c.starts_with("upperarm") {
                Kind::UpperArm
            } else if c.starts_with("forearm") || c.starts_with("lowerarm") {
                Kind::LowerArm
            } else if c.starts_with("upperleg") || c.starts_with("thigh") {
                Kind::UpperLeg
            } else if c.starts_with("lowerleg") || c.starts_with("calf") {
                Kind::LowerLeg
            } else if c.starts_with("toe") {
                Kind::Toes
            } else if c.starts_with("hand") {
                Kind::Hand
            } else {
                Kind::Other
            }
        }
    };
    (k, 0)
}

pub fn role(name: &str) -> Role {
    let lower = name.to_lowercase();
    let (stripped, side) = split_side(strip_prefix(&lower));
    let c: String = stripped.chars().filter(|ch| ch.is_alphanumeric()).collect();
    let c = c.strip_prefix("hand").filter(|r| finger_id(r).is_some()).map(str::to_string).unwrap_or(c);
    let (kind, finger) = kind_of(&c);
    Role { kind, side, finger, key: c }
}

pub fn mirror_map(roles: &[Role]) -> Vec<Option<usize>> {
    let mut by_key: HashMap<(&str, i8), usize> = HashMap::new();
    for (i, r) in roles.iter().enumerate() {
        by_key.entry((r.key.as_str(), r.side)).or_insert(i);
    }
    roles
        .iter()
        .enumerate()
        .map(|(i, r)| if r.side == 0 { Some(i) } else { by_key.get(&(r.key.as_str(), -r.side)).copied() })
        .collect()
}
