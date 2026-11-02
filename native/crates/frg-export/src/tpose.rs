use std::collections::BTreeSet;

use frg_core::Document;
use glam::{Mat4, Quat, Vec3};

use crate::slots::{joint_position, slot_map};

pub const LIMIT: f32 = 0.35;
const SIDES: [&str; 2] = ["left", "right"];
const CHAIN: [&str; 3] = ["UpperArm", "LowerArm", "Hand"];

pub fn arm_degrees(doc: &Document) -> Vec<(String, f32)> {
    let map = slot_map(doc);
    let world = doc.world_matrices();
    let at = |slot: String| map.get(&slot).and_then(|n| joint_position(doc, &world, n));
    let mut out = Vec::new();
    for side in SIDES {
        if let (Some(a), Some(h)) = (at(format!("{side}UpperArm")), at(format!("{side}Hand"))) {
            let d = h - a;
            if d.length() > 1e-6 {
                out.push((side.to_string(), (d.y.abs() / d.length()).clamp(0.0, 1.0).asin().to_degrees()));
            }
        }
    }
    out
}

pub fn needs_bake(doc: &Document) -> bool {
    let limit = LIMIT.asin().to_degrees();
    arm_degrees(doc).iter().any(|(_, d)| *d > limit)
}

#[derive(Debug, Clone, Copy)]
pub struct Bake {
    pub degrees: f32,
    pub dqs: bool,
}

impl Default for Bake {
    fn default() -> Self {
        Bake { degrees: 0.0, dqs: true }
    }
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub note: String,
    pub before: Vec<(String, f32)>,
    pub after: Vec<(String, f32)>,
    pub moved: usize,
    pub max_edge_stretch: f32,
    pub armpit_ratio: f32,
}

pub fn needs_bake_to(doc: &Document, degrees: f32) -> bool {
    if degrees <= 0.0 {
        return needs_bake(doc);
    }
    arm_degrees(doc).iter().any(|(_, d)| (*d - degrees).abs() > 3.0)
}

type Blend = (Mat4, Option<(Quat, Quat)>);

fn dual(m: &Mat4) -> (Quat, Quat) {
    let (_, r, t) = m.to_scale_rotation_translation();
    let r = r.normalize();
    (r, Quat::from_xyzw(t.x, t.y, t.z, 0.0) * r * 0.5)
}

fn subtree(doc: &Document, root: usize) -> Vec<usize> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        if seen.insert(i) {
            stack.extend(doc.nodes[i].children.iter().copied());
        }
    }
    seen.into_iter().collect()
}

pub fn bake(doc: &mut Document) -> Option<String> {
    bake_with(doc, &Bake::default()).map(|o| o.note)
}

pub fn bake_with(doc: &mut Document, opts: &Bake) -> Option<Outcome> {
    if !needs_bake_to(doc, opts.degrees) {
        return None;
    }
    let before = arm_degrees(doc);
    let map = slot_map(doc);
    let skeleton = doc.skeleton.as_ref()?;
    let node_of = |name: &str| skeleton.joints.iter().find(|j| j.name == name).map(|j| j.node);
    let old = doc.world_matrices();
    let mut world = old.clone();
    let mut chain_nodes: Vec<usize> = Vec::new();
    let mut moved: BTreeSet<usize> = BTreeSet::new();
    for side in SIDES {
        let nodes: Vec<usize> = CHAIN.iter().filter_map(|s| map.get(&format!("{side}{s}")).and_then(|n| node_of(n))).collect();
        if nodes.len() < 2 {
            continue;
        }
        let reach = world[*nodes.last()?].w_axis.truncate() - world[nodes[0]].w_axis.truncate();
        let outward = if reach.x < 0.0 { -1.0 } else { 1.0 };
        for (k, &node) in nodes.iter().enumerate() {
            let pivot = world[node].w_axis.truncate();
            let tip = match nodes.get(k + 1) {
                Some(&next) => Some(world[next].w_axis.truncate()),
                None => {
                    let kids: Vec<Vec3> = doc.nodes[node].children.iter().map(|c| world[*c].w_axis.truncate()).collect();
                    (!kids.is_empty()).then(|| kids.iter().copied().sum::<Vec3>() / kids.len() as f32)
                }
            };
            let Some(tip) = tip else { continue };
            let d = tip - pivot;
            if d.length() < 1e-6 {
                continue;
            }
            let flat = Vec3::new(d.x, 0.0, d.z);
            let level = if flat.length() > 0.2 * d.length() && flat.x * outward > 0.0 { flat.normalize() } else { Vec3::new(outward, 0.0, 0.0) };
            let drop = opts.degrees.to_radians();
            let aim = (level * drop.cos() - Vec3::Y * drop.sin()).normalize();
            let turn = Mat4::from_translation(pivot) * Mat4::from_quat(Quat::from_rotation_arc(d.normalize(), aim)) * Mat4::from_translation(-pivot);
            for i in subtree(doc, node) {
                world[i] = turn * world[i];
                moved.insert(i);
            }
            chain_nodes.push(node);
        }
    }
    if chain_nodes.is_empty() {
        return None;
    }
    for &node in &chain_nodes {
        let up = doc.nodes[node].parent.map_or(Mat4::IDENTITY, |p| world[p]);
        doc.nodes[node].set_matrix(up.inverse() * world[node]);
    }
    let skeleton = doc.skeleton.as_mut()?;
    let skin: Vec<Mat4> = skeleton
        .joints
        .iter()
        .map(|j| if moved.contains(&j.node) { world[j.node] * Mat4::from_cols_array(&j.inverse_bind) } else { Mat4::IDENTITY })
        .collect();
    for j in skeleton.joints.iter_mut().filter(|j| moved.contains(&j.node)) {
        let mut ibm = world[j.node].inverse().to_cols_array();
        ibm[3] = 0.0;
        ibm[7] = 0.0;
        ibm[11] = 0.0;
        ibm[15] = 1.0;
        j.inverse_bind = ibm;
    }
    let pairs: Vec<(Quat, Quat)> = skin.iter().map(dual).collect();
    let is_moved: Vec<bool> = doc.skeleton.as_ref()?.joints.iter().map(|j| moved.contains(&j.node)).collect();
    let (mut moved_v, mut stretch, mut shrink) = (0usize, 1.0f32, 1.0f32);
    for mesh in doc.meshes.iter_mut().filter(|m| m.skinned()) {
        let old = mesh.positions.clone();
        let mut mixed = vec![false; old.len()];
        let blend: Vec<Option<Blend>> = (0..old.len())
            .map(|v| {
                let mut sum = Mat4::ZERO;
                let mut total = 0.0f32;
                let (mut real, mut dual_part) = (Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(0.0, 0.0, 0.0, 0.0));
                let mut first: Option<Quat> = None;
                let mut moved_w = 0.0f32;
                for set in &mesh.skin {
                    if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                        for k in 0..4 {
                            if w[k] > 0.0 {
                                if let Some(m) = skin.get(j[k] as usize) {
                                    sum += *m * w[k];
                                    total += w[k];
                                    let (r, d) = pairs[j[k] as usize];
                                    let sign = match first {
                                        None => {
                                            first = Some(r);
                                            1.0
                                        }
                                        Some(f) if f.dot(r) < 0.0 => -1.0,
                                        Some(_) => 1.0,
                                    };
                                    real += r * (w[k] * sign);
                                    dual_part += d * (w[k] * sign);
                                    if is_moved.get(j[k] as usize).copied().unwrap_or(false) {
                                        moved_w += w[k];
                                    }
                                }
                            }
                        }
                    }
                }
                mixed[v] = total > 1e-9 && moved_w / total > 0.05 && moved_w / total < 0.95;
                if total <= 1e-9 {
                    return None;
                }
                let len = real.length();
                let dq = (opts.dqs && len > 1e-9).then(|| (real * (1.0 / len), dual_part * (1.0 / len)));
                Some((sum * (1.0 / total), dq))
            })
            .collect();
        for (v, b) in blend.iter().enumerate() {
            let Some((lin, dq)) = b else { continue };
            let apply_point = |p: Vec3| match dq {
                Some((r, d)) => *r * p + (*d * r.conjugate() * 2.0).xyz(),
                None => lin.transform_point3(p),
            };
            let apply_vector = |p: Vec3| match dq {
                Some((r, _)) => *r * p,
                None => lin.transform_vector3(p),
            };
            mesh.positions[v] = apply_point(Vec3::from(mesh.positions[v])).to_array();
            if let Some(n) = mesh.normals.get_mut(v) {
                *n = apply_vector(Vec3::from(*n)).try_normalize().unwrap_or(Vec3::Y).to_array();
            }
            for morph in mesh.morphs.iter_mut() {
                if let Some(p) = morph.positions.get_mut(v) {
                    *p = apply_vector(Vec3::from(*p)).to_array();
                }
                if let Some(n) = morph.normals.get_mut(v) {
                    *n = apply_vector(Vec3::from(*n)).to_array();
                }
            }
        }
        moved_v += (0..old.len()).filter(|v| (Vec3::from(old[*v]) - Vec3::from(mesh.positions[*v])).length() > 1e-6).count();
        for tri in mesh.indices.as_chunks::<3>().0 {
            for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                let (a, b) = (a as usize, b as usize);
                let was = (Vec3::from(old[a]) - Vec3::from(old[b])).length();
                if was < 1e-6 {
                    continue;
                }
                let ratio = (Vec3::from(mesh.positions[a]) - Vec3::from(mesh.positions[b])).length() / was;
                stretch = stretch.max(ratio);
                if mixed[a] || mixed[b] {
                    shrink = shrink.min(ratio);
                }
            }
        }
    }
    let after = arm_degrees(doc);
    let text = |rows: &[(String, f32)]| rows.iter().map(|(s, d)| format!("{s} {d:.0}")).collect::<Vec<_>>().join(", ");
    let word = if opts.degrees > 0.0 { format!("an A pose of {:.0} degrees", opts.degrees) } else { "a T pose".to_string() };
    let note = format!("baked {word} into the exported copy, arms off horizontal in degrees from ({}) to ({}); skin weights and shapes were kept and the open character is unchanged", text(&before), text(&after));
    Some(Outcome { note, before, after, moved: moved_v, max_edge_stretch: stretch, armpit_ratio: shrink })
}
