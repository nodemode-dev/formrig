use frg_core::{Rig, Template, TemplateKind};
use glam::Vec3;

pub struct JointDef {
    pub name: String,
    pub parent: Option<usize>,
    pub pos: Vec3,
}

struct B {
    out: Vec<JointDef>,
}

impl B {
    fn add(&mut self, name: impl Into<String>, parent: Option<usize>, pos: Vec3) -> usize {
        self.out.push(JointDef { name: name.into(), parent, pos });
        self.out.len() - 1
    }
}

fn get(rig: &Rig, id: &str) -> Result<Vec3, String> {
    rig.position(id).map(Vec3::from).ok_or_else(|| format!("marker {id} has no position"))
}

fn chain(b: &mut B, prefix: &str, parent: usize, from: Vec3, to: Vec3, count: usize, first_at_from: bool) -> usize {
    let mut last = parent;
    for k in 0..count {
        let t = if first_at_from { k as f32 / count as f32 } else { (k + 1) as f32 / (count + 1) as f32 };
        last = b.add(format!("{prefix}_{:02}", k + 1), Some(last), from.lerp(to, t));
    }
    last
}

pub fn joints(rig: &Rig) -> Result<Vec<JointDef>, String> {
    let t = rig.template.ok_or("no template")?;
    let mut b = B { out: Vec::new() };
    match t.kind {
        TemplateKind::Humanoid => humanoid(rig, &t, &mut b)?,
        TemplateKind::Quadruped => quadruped(rig, &t, &mut b)?,
        TemplateKind::Bird => bird(rig, &t, &mut b)?,
        TemplateKind::Multileg | TemplateKind::Tentacle => {
            let (r, tip) = (get(rig, "root")?, get(rig, "tip")?);
            let root = b.add("root", None, r);
            chain(&mut b, "bone", root, r, tip, t.spine as usize, false);
        }
        TemplateKind::Prop | TemplateKind::Mechanical => {
            let (r, body) = (get(rig, "root")?, get(rig, "body")?);
            let root = b.add("root", None, r);
            b.add("body", Some(root), body);
        }
    }
    Ok(b.out)
}

fn spine_names(n: usize) -> Vec<String> {
    match n {
        1 => vec!["spine".into()],
        2 => vec!["spine".into(), "chest".into()],
        _ => {
            let mut v = vec!["spine".to_string(), "chest".to_string()];
            for k in 4..=n {
                v.push(format!("spine_{k:02}"));
            }
            v.push("upperChest".into());
            v
        }
    }
}

fn humanoid(rig: &Rig, t: &Template, b: &mut B) -> Result<(), String> {
    let p = get(rig, "pelvis")?;
    let neck = get(rig, "neck")?;
    let chest = get(rig, "chest")?;
    let top = get(rig, "head_top")?;
    let sh = [get(rig, "shoulder_l")?, get(rig, "shoulder_r")?];
    let el = [get(rig, "elbow_l")?, get(rig, "elbow_r")?];
    let wr = [get(rig, "wrist_l")?, get(rig, "wrist_r")?];
    let hip = [get(rig, "hip_l")?, get(rig, "hip_r")?];
    let knee = [get(rig, "knee_l")?, get(rig, "knee_r")?];
    let ank = [get(rig, "ankle_l")?, get(rig, "ankle_r")?];
    let toe = [get(rig, "toe_l")?, get(rig, "toe_r")?];
    let height = (top.y - toe[0].y.min(toe[1].y)).max(0.1);
    let floor = toe[0].y.min(toe[1].y);
    let left = Vec3::new(sh[0].x - sh[1].x, 0.0, sh[0].z - sh[1].z).try_normalize().unwrap_or(Vec3::X);
    let fwd = {
        let f = (toe[0] - ank[0]) + (toe[1] - ank[1]);
        let f = Vec3::new(f.x, 0.0, f.z);
        f.try_normalize().unwrap_or_else(|| left.cross(Vec3::Y))
    };

    let root = b.add("root", None, Vec3::new(p.x, floor, p.z));
    let hips = b.add("hips", Some(root), p);
    let n = t.spine as usize;
    let names = spine_names(n);
    let tc = ((chest.y - p.y) / (neck.y - p.y).abs().max(1e-6)).clamp(0.3, 0.9);
    let mut top_spine = hips;
    let p1 = neck;
    for (k, name) in names.iter().enumerate() {
        let s = if n == 1 { 0.5 * tc } else { tc * (k + 1) as f32 / n as f32 };
        let pos = quad3(p, chest, p1, tc, s);
        top_spine = b.add(name.clone(), Some(top_spine), pos);
    }
    let head_pos = neck.lerp(top, 0.32);
    let m = t.neck as usize;
    let mut nk = top_spine;
    for k in 0..m {
        let name = if k == 0 { "neck".to_string() } else { format!("neck_{:02}", k + 1) };
        nk = b.add(name, Some(nk), neck.lerp(head_pos, k as f32 / m as f32));
    }
    let head = b.add("head", Some(nk), head_pos);
    let span = (top.y - head_pos.y).max(1e-3);
    if t.face {
        for (side, sx, sfx) in [("left", 1.0f32, "l"), ("right", -1.0, "r")] {
            let pos = rig.position(&format!("eye_{sfx}")).map(Vec3::from).unwrap_or(head_pos + left * (0.1 * span * sx) + Vec3::Y * (0.45 * span) + fwd * (0.45 * span));
            b.add(format!("{side}Eye"), Some(head), pos);
        }
        let jaw = rig.position("jaw").map(Vec3::from).unwrap_or(head_pos + Vec3::Y * (0.2 * span) - fwd * (0.05 * span));
        b.add("jaw", Some(head), jaw);
    }
    if t.tail > 0 {
        for k in 0..t.tail as usize {
            b.add(format!("tail_{:02}", k + 1), Some(hips), p - fwd * (0.03 * height * (k + 1) as f32) - Vec3::Y * (0.02 * height * (k + 1) as f32));
        }
    }
    for (i, (side, sfx)) in [("left", "l"), ("right", "r")].into_iter().enumerate() {
        let cl = Vec3::new(neck.x, sh[i].y, neck.z).lerp(sh[i], 0.3);
        let c = b.add(format!("{side}Shoulder"), Some(top_spine), cl);
        let ua = b.add(format!("{side}UpperArm"), Some(c), sh[i]);
        let la = b.add(format!("{side}LowerArm"), Some(ua), el[i]);
        let hand = b.add(format!("{side}Hand"), Some(la), wr[i]);
        if t.fingers > 0 {
            let dir = wr[i] - sh[i];
            let tip = rig.position(&format!("fingers_{sfx}")).map(Vec3::from).unwrap_or(wr[i] + dir.normalize_or_zero() * (0.106 * height));
            let thumb = rig.position(&format!("thumb_{sfx}")).map(Vec3::from).unwrap_or(wr[i] + (tip - wr[i]) * 0.7 + fwd * (0.04 * height));
            fingers(b, hand, side, t.fingers, wr[i], tip, thumb, fwd);
        }
    }
    for (i, side) in ["left", "right"].into_iter().enumerate() {
        let ul = b.add(format!("{side}UpperLeg"), Some(hips), hip[i]);
        let ll = b.add(format!("{side}LowerLeg"), Some(ul), knee[i]);
        let ft = b.add(format!("{side}Foot"), Some(ll), ank[i]);
        b.add(format!("{side}Toes"), Some(ft), toe[i]);
    }
    Ok(())
}

fn quad3(a: Vec3, c: Vec3, e: Vec3, tc: f32, t: f32) -> Vec3 {
    let l0 = (t - tc) * (t - 1.0) / ((0.0 - tc) * (0.0 - 1.0));
    let l1 = (t - 0.0) * (t - 1.0) / ((tc - 0.0) * (tc - 1.0));
    let l2 = (t - 0.0) * (t - tc) / ((1.0 - 0.0) * (1.0 - tc));
    a * l0 + c * l1 + e * l2
}

#[allow(clippy::too_many_arguments)]
fn fingers(b: &mut B, hand: usize, side: &str, lod: u8, w: Vec3, tip: Vec3, thumb: Vec3, fwd: Vec3) {
    let dm = tip - w;
    let hl = dm.length().max(1e-4);
    let d = dm / hl;
    let s = (thumb - tip - d * (thumb - tip).dot(d)).try_normalize().unwrap_or(fwd);
    let finger = |b: &mut B, name: &str, offset: f32, k: f32| {
        let base = w + s * (offset * hl);
        let fr = [0.43f32, 0.68, 0.85];
        let p = b.add(format!("{side}{name}Proximal"), Some(hand), base + d * (hl * fr[0] * k));
        let i = b.add(format!("{side}{name}Intermediate"), Some(p), base + d * (hl * fr[1] * k));
        b.add(format!("{side}{name}Distal"), Some(i), base + d * (hl * fr[2] * k));
    };
    if lod == 1 {
        b.add(format!("{side}MiddleProximal"), Some(hand), w + d * (hl * 0.43));
        return;
    }
    let b0 = w + d * (0.1 * hl) + s * (0.12 * hl);
    let m = b.add(format!("{side}ThumbMetacarpal"), Some(hand), b0);
    let pr = b.add(format!("{side}ThumbProximal"), Some(m), b0.lerp(thumb, 0.4));
    b.add(format!("{side}ThumbDistal"), Some(pr), b0.lerp(thumb, 0.72));
    finger(b, "Index", 0.14, 0.95);
    finger(b, "Middle", 0.0, 1.0);
    if lod >= 5 {
        finger(b, "Ring", -0.12, 0.93);
        finger(b, "Little", -0.24, 0.78);
    }
}

fn spine_chain(b: &mut B, pelvis_j: usize, p: Vec3, c: Vec3, n: usize) -> usize {
    let mut last = pelvis_j;
    for k in 0..n {
        last = b.add(format!("spine_{:02}", k + 1), Some(last), p.lerp(c, (k + 1) as f32 / n as f32));
    }
    last
}

fn neck_head(rig: &Rig, t: &Template, b: &mut B, last_spine: usize) -> Result<usize, String> {
    let neck = get(rig, "neck")?;
    let head = get(rig, "head")?;
    let m = t.neck as usize;
    let mut nk = last_spine;
    for k in 0..m {
        nk = b.add(format!("neck_{:02}", k + 1), Some(nk), neck.lerp(head, k as f32 / m as f32));
    }
    Ok(b.add("head", Some(nk), head))
}

fn quadruped(rig: &Rig, t: &Template, b: &mut B) -> Result<(), String> {
    let p = get(rig, "pelvis")?;
    let c = get(rig, "chest")?;
    let floor = ["front_toe_l", "front_toe_r", "hind_toe_l", "hind_toe_r"].iter().filter_map(|id| rig.position(id)).map(|v| v[1]).fold(p.y, f32::min);
    let root = b.add("root", None, Vec3::new(p.x, floor, p.z));
    let pelvis = b.add("pelvis", Some(root), p);
    let last = spine_chain(b, pelvis, p, c, t.spine as usize);
    let head = neck_head(rig, t, b, last)?;
    b.add("snout", Some(head), get(rig, "snout")?);
    if t.tail > 0 {
        chain(b, "tail", pelvis, p, get(rig, "tail_tip")?, t.tail as usize, false);
    }
    for sfx in ["l", "r"] {
        let g = |id: &str| get(rig, &format!("{id}_{sfx}"));
        let a = b.add(format!("front_upperleg_{sfx}"), Some(last), g("shoulder")?);
        let a = b.add(format!("front_lowerleg_{sfx}"), Some(a), g("elbow")?);
        let a = b.add(format!("front_foot_{sfx}"), Some(a), g("front_ankle")?);
        b.add(format!("front_toes_{sfx}"), Some(a), g("front_toe")?);
        let h = b.add(format!("hind_upperleg_{sfx}"), Some(pelvis), g("hip")?);
        let h = b.add(format!("hind_lowerleg_{sfx}"), Some(h), g("stifle")?);
        let h = b.add(format!("hind_foot_{sfx}"), Some(h), g("hock")?);
        b.add(format!("hind_toes_{sfx}"), Some(h), g("hind_toe")?);
    }
    Ok(())
}

fn bird(rig: &Rig, t: &Template, b: &mut B) -> Result<(), String> {
    let p = get(rig, "pelvis")?;
    let c = get(rig, "chest")?;
    let floor = ["toe_l", "toe_r"].iter().filter_map(|id| rig.position(id)).map(|v| v[1]).fold(p.y, f32::min);
    let root = b.add("root", None, Vec3::new(p.x, floor, p.z));
    let pelvis = b.add("pelvis", Some(root), p);
    let last = spine_chain(b, pelvis, p, c, t.spine as usize);
    let head = neck_head(rig, t, b, last)?;
    b.add("beak", Some(head), get(rig, "beak")?);
    let tail_n = if t.tail > 0 { t.tail as usize } else { 1 };
    chain(b, "tail", pelvis, p, get(rig, "tail_tip")?, tail_n, false);
    for sfx in ["l", "r"] {
        let g = |id: &str| get(rig, &format!("{id}_{sfx}"));
        let w = b.add(format!("wing_01_{sfx}"), Some(last), g("wing_root")?);
        let w = b.add(format!("wing_02_{sfx}"), Some(w), g("wing_elbow")?);
        let w = b.add(format!("wing_03_{sfx}"), Some(w), g("wing_wrist")?);
        b.add(format!("wing_04_{sfx}"), Some(w), g("wing_tip")?);
        let l = b.add(format!("upperleg_{sfx}"), Some(pelvis), g("hip")?);
        let l = b.add(format!("lowerleg_{sfx}"), Some(l), g("knee")?);
        let l = b.add(format!("foot_{sfx}"), Some(l), g("ankle")?);
        b.add(format!("toes_{sfx}"), Some(l), g("toe")?);
    }
    Ok(())
}
