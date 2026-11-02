use frg_core::{Mesh, SkinSet};
use glam::Vec3;

pub type Infl = Vec<(u16, f32)>;

pub fn read(mesh: &Mesh, v: usize) -> Infl {
    let mut out: Infl = Vec::with_capacity(8);
    for set in &mesh.skin {
        for k in 0..4 {
            let w = set.weights[v][k];
            if w > 0.0 && w.is_finite() {
                let j = set.joints[v][k];
                match out.iter_mut().find(|e| e.0 == j) {
                    Some(e) => e.1 += w,
                    None => out.push((j, w)),
                }
            }
        }
    }
    out
}

pub fn cap_of(mesh: &Mesh) -> usize {
    if mesh.skin.len() > 1 && mesh.skin[1].weights.iter().any(|w| w.iter().any(|x| *x > 0.0)) {
        8
    } else {
        4
    }
}

pub fn write(mesh: &mut Mesh, v: usize, mut list: Infl, cap: usize) {
    list.retain(|e| e.1 > 0.0 && e.1.is_finite());
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    list.truncate(cap.min(8));
    let total: f64 = list.iter().map(|e| e.1 as f64).sum();
    let n = mesh.positions.len();
    let need = if list.len() > 4 { 2 } else { mesh.skin.len().max(1) };
    while mesh.skin.len() < need {
        mesh.skin.push(SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] });
    }
    let mut w = [0f32; 8];
    let mut j = [0u16; 8];
    if total > 0.0 {
        let mut rest = 0f64;
        for (k, e) in list.iter().enumerate().skip(1) {
            let x = ((e.1 as f64) / total) as f32;
            w[k] = x;
            rest += x as f64;
        }
        w[0] = (1.0 - rest) as f32;
        for (k, e) in list.iter().enumerate() {
            j[k] = e.0;
        }
    }
    for (s, set) in mesh.skin.iter_mut().enumerate().take(2) {
        for k in 0..4 {
            set.joints[v][k] = j[s * 4 + k];
            set.weights[v][k] = w[s * 4 + k];
        }
    }
}

fn get(list: &Infl, j: u16) -> f32 {
    list.iter().find(|e| e.0 == j).map_or(0.0, |e| e.1)
}

fn add(list: &mut Infl, j: u16, w: f32) {
    if w == 0.0 {
        return;
    }
    match list.iter_mut().find(|e| e.0 == j) {
        Some(e) => e.1 += w,
        None => list.push((j, w)),
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Volume {
    pub parent: u16,
    pub joint: u16,
    pub helper: u16,
    pub at: Vec3,
    pub radius: f32,
    pub share: f32,
    pub gamma: f32,
    pub pure: f32,
    pub pure_p: f32,
}

pub struct Twist {
    pub a: u16,
    pub from: Vec3,
    pub to: Vec3,
    pub chain: Vec<(u16, f32)>,
    pub bias: f32,
}

pub struct Crotch {
    pub legs: [u16; 2],
    pub hips: u16,
    pub mid: Vec3,
    pub normal: Vec3,
    pub half: f32,
    pub amount: f32,
    pub reach: f32,
}

pub fn crotch_apply(list: &mut Infl, pos: Vec3, op: &Crotch) {
    let dx = (pos - op.mid).dot(op.normal).abs();
    let r = op.amount * (1.0 - smooth(dx / (op.reach * op.half).max(1e-6)));
    if r <= 0.0 {
        return;
    }
    let mut moved = 0.0;
    for e in list.iter_mut() {
        if op.legs.contains(&e.0) {
            let t = e.1 * r;
            e.1 -= t;
            moved += t;
        }
    }
    add(list, op.hips, moved);
}

pub fn volume_apply(list: &mut Infl, pos: Vec3, op: &Volume) -> Option<f32> {
    let wp = get(list, op.parent);
    let wj = get(list, op.joint);
    let s = wp + wj;
    if s < 1e-4 {
        return None;
    }
    let beta = (2.0 * wp.min(wj) / s).clamp(0.0, 1.0);
    let gate = 1.0 - smooth((pos.distance(op.at) / op.radius.max(1e-6) - 0.5) * 2.0);
    let m = wp.min(wj);
    if m > 0.0 {
        let take = m * (op.share * gate * beta.powf(op.gamma - 1.0)).clamp(0.0, 1.0);
        for e in list.iter_mut() {
            if e.0 == op.parent || e.0 == op.joint {
                e.1 -= take;
            }
        }
        add(list, op.helper, 2.0 * take);
        return (take > 0.0).then_some(0.5);
    }
    let mix = if wj > 0.0 { op.pure } else { op.pure_p };
    let h = (op.share * s * mix * gate).min(s);
    if h <= 0.0 {
        return None;
    }
    for e in list.iter_mut() {
        if e.0 == op.parent || e.0 == op.joint {
            e.1 -= h * e.1 / s;
        }
    }
    add(list, op.helper, h);
    Some(wp / s)
}

pub fn twist_apply(list: &mut Infl, pos: Vec3, op: &Twist, cap: usize) {
    let wa = get(list, op.a);
    if wa < 1e-6 || op.chain.is_empty() {
        return;
    }
    let axis = op.to - op.from;
    let len2 = axis.length_squared();
    if len2 < 1e-12 {
        return;
    }
    let t = ((pos - op.from).dot(axis) / len2 + op.bias).clamp(0.0, 1.0);
    let mut nodes: Vec<(u16, f32)> = Vec::with_capacity(op.chain.len() + 1);
    nodes.push((op.a, 0.0));
    nodes.extend(op.chain.iter().copied());
    let last = nodes.len() - 1;
    let mut spread: Vec<(u16, f32)> = Vec::with_capacity(2);
    if t >= nodes[last].1 {
        spread.push((nodes[last].0, 1.0));
    } else {
        for k in 0..last {
            let (t0, t1) = (nodes[k].1, nodes[k + 1].1);
            if t >= t0 && t <= t1 {
                let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
                spread.push((nodes[k].0, 1.0 - u));
                spread.push((nodes[k + 1].0, u));
                break;
            }
        }
    }
    let others = list.iter().filter(|e| e.0 != op.a && e.1 > 0.0).count();
    if spread.len() == 2 && others + 2 > cap {
        let keep = if spread[1].1 > spread[0].1 { spread[1].0 } else { spread[0].0 };
        spread = vec![(keep, 1.0)];
    }
    for e in list.iter_mut() {
        if e.0 == op.a {
            e.1 = 0.0;
        }
    }
    for (j, share) in spread {
        add(list, j, wa * share);
    }
}

pub fn fold_back(list: &mut Infl, helper: u16, parent: u16, joint: u16, from_parent: f32) {
    let h = get(list, helper);
    if h <= 0.0 {
        return;
    }
    list.retain(|e| e.0 != helper);
    add(list, parent, h * from_parent);
    add(list, joint, h * (1.0 - from_parent));
}

pub fn fold_into(list: &mut Infl, helper: u16, target: u16) {
    let h = get(list, helper);
    if h <= 0.0 {
        return;
    }
    list.retain(|e| e.0 != helper);
    add(list, target, h);
}
