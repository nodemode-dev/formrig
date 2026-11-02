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
    if !needs_bake(doc) {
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
            let aim = if flat.length() > 0.2 * d.length() && flat.x * outward > 0.0 { flat.normalize() } else { Vec3::new(outward, 0.0, 0.0) };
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
    for mesh in doc.meshes.iter_mut().filter(|m| m.skinned()) {
        let blend: Vec<Option<Mat4>> = (0..mesh.positions.len())
            .map(|v| {
                let mut sum = Mat4::ZERO;
                let mut total = 0.0f32;
                for set in &mesh.skin {
                    if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                        for k in 0..4 {
                            if w[k] > 0.0 {
                                if let Some(m) = skin.get(j[k] as usize) {
                                    sum += *m * w[k];
                                    total += w[k];
                                }
                            }
                        }
                    }
                }
                (total > 1e-9).then(|| sum * (1.0 / total))
            })
            .collect();
        for (v, b) in blend.iter().enumerate() {
            let Some(b) = b else { continue };
            mesh.positions[v] = b.transform_point3(Vec3::from(mesh.positions[v])).to_array();
            if let Some(n) = mesh.normals.get_mut(v) {
                *n = b.transform_vector3(Vec3::from(*n)).try_normalize().unwrap_or(Vec3::Y).to_array();
            }
            for morph in mesh.morphs.iter_mut() {
                if let Some(p) = morph.positions.get_mut(v) {
                    *p = b.transform_vector3(Vec3::from(*p)).to_array();
                }
                if let Some(n) = morph.normals.get_mut(v) {
                    *n = b.transform_vector3(Vec3::from(*n)).to_array();
                }
            }
        }
    }
    let after = arm_degrees(doc);
    let text = |rows: &[(String, f32)]| rows.iter().map(|(s, d)| format!("{s} {d:.0}")).collect::<Vec<_>>().join(", ");
    Some(format!("baked a T pose into the exported copy, arms off horizontal in degrees from ({}) to ({}); skin weights and shapes were kept and the open character is unchanged", text(&before), text(&after)))
}
