use frg_core::{Marker, Rig, Side, Source, Stage, Template, TemplateKind};
use glam::Vec3;

pub fn normalize(mut t: Template) -> Template {
    t.fingers = match t.fingers {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 3,
        _ => 5,
    };
    t.spine = t.spine.clamp(1, 64);
    t.neck = t.neck.clamp(1, 4);
    t.tail = t.tail.min(32);
    if t.kind != TemplateKind::Humanoid {
        t.fingers = 0;
        t.face = false;
    }
    t
}

fn one(id: &str, label: &str, required: bool) -> Marker {
    Marker { id: id.into(), label: label.into(), side: Side::Center, mirror: None, required, position: None, source: Source::Guess }
}

fn pair(out: &mut Vec<Marker>, id: &str, label: &str, required: bool) {
    for (suffix, side, other, word) in [("_l", Side::Left, "_r", "Left"), ("_r", Side::Right, "_l", "Right")] {
        out.push(Marker {
            id: format!("{id}{suffix}"),
            label: format!("{word} {}", label.to_lowercase()),
            side,
            mirror: Some(format!("{id}{other}")),
            required,
            position: None,
            source: Source::Guess,
        });
    }
}

pub fn marker_set(t: &Template) -> Vec<Marker> {
    let mut out = Vec::new();
    match t.kind {
        TemplateKind::Humanoid => {
            out.push(one("chin", "Chin", true));
            out.push(one("neck", "Neck base", true));
            out.push(one("pelvis", "Pelvis", true));
            out.push(one("chest", "Chest", true));
            pair(&mut out, "shoulder", "Shoulder", true);
            pair(&mut out, "elbow", "Elbow", true);
            pair(&mut out, "wrist", "Wrist", true);
            pair(&mut out, "hip", "Hip", true);
            pair(&mut out, "knee", "Knee", true);
            pair(&mut out, "ankle", "Ankle", true);
            pair(&mut out, "toe", "Toe", true);
            out.push(one("head_top", "Head top", true));
            if t.fingers > 0 {
                pair(&mut out, "thumb", "Thumb tip", false);
                pair(&mut out, "fingers", "Middle fingertip", false);
            }
            if t.face {
                pair(&mut out, "eye", "Eye", false);
                pair(&mut out, "mouth", "Mouth corner", false);
                out.push(one("nose", "Nose tip", false));
                out.push(one("jaw", "Jaw pivot", false));
                pair(&mut out, "brow", "Brow", false);
            }
        }
        TemplateKind::Quadruped => {
            out.push(one("head", "Head", true));
            out.push(one("snout", "Snout", true));
            out.push(one("neck", "Neck base", true));
            out.push(one("chest", "Chest", true));
            out.push(one("pelvis", "Pelvis", true));
            if t.tail > 0 {
                out.push(one("tail_tip", "Tail tip", true));
            }
            pair(&mut out, "shoulder", "Shoulder", true);
            pair(&mut out, "elbow", "Elbow", true);
            pair(&mut out, "front_ankle", "Front ankle", true);
            pair(&mut out, "front_toe", "Front toe", true);
            pair(&mut out, "hip", "Hip", true);
            pair(&mut out, "stifle", "Stifle", true);
            pair(&mut out, "hock", "Hock", true);
            pair(&mut out, "hind_toe", "Hind toe", true);
        }
        TemplateKind::Bird => {
            out.push(one("head", "Head", true));
            out.push(one("beak", "Beak tip", true));
            out.push(one("neck", "Neck base", true));
            out.push(one("chest", "Chest", true));
            out.push(one("pelvis", "Pelvis", true));
            out.push(one("tail_tip", "Tail tip", true));
            pair(&mut out, "wing_root", "Wing root", true);
            pair(&mut out, "wing_elbow", "Wing elbow", true);
            pair(&mut out, "wing_wrist", "Wing wrist", true);
            pair(&mut out, "wing_tip", "Wing tip", true);
            pair(&mut out, "hip", "Hip", true);
            pair(&mut out, "knee", "Knee", true);
            pair(&mut out, "ankle", "Ankle", true);
            pair(&mut out, "toe", "Toe", true);
        }
        TemplateKind::Multileg | TemplateKind::Tentacle => {
            out.push(one("root", "Root", true));
            out.push(one("tip", "Tip", true));
        }
        TemplateKind::Prop | TemplateKind::Mechanical => {
            out.push(one("root", "Root", true));
            out.push(one("body", "Body", true));
        }
    }
    out
}

pub fn apply_template(rig: &mut Rig, t: Template) {
    let t = normalize(t);
    let old = std::mem::take(&mut rig.markers);
    let mut markers = marker_set(&t);
    for m in markers.iter_mut() {
        if let Some(prev) = old.iter().find(|o| o.id == m.id) {
            m.position = prev.position;
            m.source = prev.source;
        }
    }
    rig.markers = markers;
    rig.template = Some(t);
    if rig.stage == Stage::None {
        rig.stage = Stage::Markers;
    }
}

pub fn symmetry(rig: &Rig, skip: Option<&str>) -> (Vec3, Vec3) {
    let mut normal = Vec3::ZERO;
    let mut centre = Vec3::ZERO;
    let mut n = 0.0;
    for m in rig.markers.iter().filter(|m| m.side == Side::Left) {
        if Some(m.id.as_str()) == skip || m.mirror.as_deref() == skip {
            continue;
        }
        let (Some(a), Some(other)) = (m.position, m.mirror.as_deref().and_then(|o| rig.position(o))) else { continue };
        let (a, b) = (Vec3::from(a), Vec3::from(other));
        normal += a - b;
        centre += (a + b) * 0.5;
        n += 1.0;
    }
    if n == 0.0 {
        let mut c = Vec3::ZERO;
        let mut k = 0.0;
        for m in rig.markers.iter().filter(|m| m.side == Side::Center) {
            if let Some(p) = m.position {
                c += Vec3::from(p);
                k += 1.0;
            }
        }
        return (Vec3::X, if k > 0.0 { Vec3::new(c.x / k, 0.0, 0.0) } else { Vec3::ZERO });
    }
    let normal = Vec3::new(normal.x, 0.0, normal.z).try_normalize().unwrap_or(Vec3::X);
    (normal, centre / n)
}

pub fn mirror_point(p: Vec3, normal: Vec3, centre: Vec3) -> Vec3 {
    p - normal * (2.0 * (p - centre).dot(normal))
}
