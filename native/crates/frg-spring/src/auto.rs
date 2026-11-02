use std::collections::HashMap;

use frg_core::Document;
use frg_rig::LimbKind;
use glam::{Mat4, Vec3};
use serde_json::{json, Value};

use crate::chain::replace_auto;
use crate::model::{self, Collider, Shape};
use crate::skelops;

const SKIP_MESH: [&str; 5] = ["hair", "lash", "brow", "beard", "fur"];

struct Target {
    joint: usize,
    tail: Option<usize>,
    group: usize,
    head: bool,
}

fn percentile(v: &mut [f32], p: f32) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f32 * p) as usize]
}

fn local(binds: &[Mat4], joint: usize, p: Vec3) -> [f64; 3] {
    let q = binds[joint].inverse().transform_point3(p);
    [q.x as f64, q.y as f64, q.z as f64]
}

pub fn auto_colliders(doc: &mut Document, attach: bool) -> Result<Value, String> {
    let names = model::joint_names(doc);
    if names.is_empty() {
        return Err("the model has no skeleton".into());
    }
    let binds = skelops::binds(doc);
    let pos = |j: usize| binds[j].w_axis.truncate();
    let limbs = frg_rig::limbs(doc);
    let mut targets: Vec<Target> = Vec::new();
    let head = limbs.iter().find(|l| l.kind == LimbKind::Head).and_then(|l| l.joints.first().copied());
    let neck = limbs.iter().find(|l| l.kind == LimbKind::Neck).and_then(|l| l.joints.first().copied());
    if let Some(h) = head {
        targets.push(Target { joint: h, tail: None, group: 0, head: true });
    }
    if let Some(n) = neck {
        targets.push(Target { joint: n, tail: head, group: 1, head: false });
    }
    if let Some(spine) = limbs.iter().find(|l| l.kind == LimbKind::Spine) {
        for (k, j) in spine.joints.iter().enumerate().skip(1) {
            let tail = spine.joints.get(k + 1).copied().or(neck).or(head);
            targets.push(Target { joint: *j, tail, group: 1, head: false });
        }
    }
    for arm in limbs.iter().filter(|l| l.kind == LimbKind::Arm && l.joints.len() >= 2) {
        targets.push(Target { joint: arm.joints[0], tail: Some(arm.joints[1]), group: 2, head: false });
    }
    if targets.is_empty() {
        return Err("no head, neck, spine or arm joints were found by name, add colliders by hand".into());
    }
    let wanted: HashMap<usize, usize> = targets.iter().enumerate().map(|(i, t)| (t.joint, i)).collect();
    let mut buckets: Vec<Vec<Vec3>> = vec![Vec::new(); targets.len()];
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        if !mesh.skinned() {
            continue;
        }
        let label = {
            let mut s = mesh.name.to_lowercase();
            for nd in doc.nodes.iter().filter(|n| n.meshes.contains(&mi)) {
                s.push(' ');
                s.push_str(&nd.name.to_lowercase());
            }
            s
        };
        if SKIP_MESH.iter().any(|w| label.contains(w)) {
            continue;
        }
        for v in 0..mesh.positions.len() {
            let mut best: Option<(u16, f32)> = None;
            for set in &mesh.skin {
                for (j, w) in set.joints[v].iter().zip(set.weights[v].iter()) {
                    if *w > best.map_or(0.0, |b| b.1) {
                        best = Some((*j, *w));
                    }
                }
            }
            if let Some((j, w)) = best {
                if w >= 0.5 {
                    if let Some(slot) = wanted.get(&(j as usize)) {
                        buckets[*slot].push(Vec3::from(mesh.positions[v]));
                    }
                }
            }
        }
    }
    let mut made: Vec<Collider> = Vec::new();
    let mut groups: Vec<(String, Vec<String>)> = vec![("auto_head".into(), Vec::new()), ("auto_body".into(), Vec::new()), ("auto_arms".into(), Vec::new())];
    let mut notes: Vec<Value> = Vec::new();
    for (i, t) in targets.iter().enumerate() {
        let short = names[t.joint].rsplit(':').next().unwrap_or(&names[t.joint]).to_string();
        let name = format!("auto_{short}");
        let pts = &buckets[i];
        let a = pos(t.joint);
        let shape = if t.head {
            if pts.len() < 8 {
                notes.push(json!({"joint": names[t.joint], "skipped": "fewer than 8 skinned vertices"}));
                continue;
            }
            let (lo, hi) = pts.iter().fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)), |m, p| (m.0.min(*p), m.1.max(*p)));
            let mut xs: Vec<f32> = pts.iter().map(|p| p.x).collect();
            let mut zs: Vec<f32> = pts.iter().map(|p| p.z).collect();
            let c = Vec3::new(percentile(&mut xs, 0.5), (lo.y + hi.y) * 0.5, percentile(&mut zs, 0.5));
            let mut radial: Vec<f32> = pts.iter().map(|p| ((p.x - c.x).powi(2) + (p.z - c.z).powi(2)).sqrt()).collect();
            let r = percentile(&mut radial, 0.25).max(0.005);
            if hi.y - lo.y > 2.0 * r {
                Shape::Capsule { offset: local(&binds, t.joint, Vec3::new(c.x, lo.y + r, c.z)), tail: local(&binds, t.joint, Vec3::new(c.x, hi.y - r, c.z)), radius: r as f64 }
            } else {
                Shape::Sphere { offset: local(&binds, t.joint, c), radius: r as f64 }
            }
        } else {
            let Some(tail) = t.tail else {
                notes.push(json!({"joint": names[t.joint], "skipped": "no joint to run the capsule to"}));
                continue;
            };
            let b = pos(tail);
            let ab = b - a;
            let sq = ab.length_squared();
            if sq < 1e-10 {
                notes.push(json!({"joint": names[t.joint], "skipped": "its tail sits at the same place"}));
                continue;
            }
            let mut dist: Vec<f32> = pts
                .iter()
                .filter_map(|p| {
                    let u = (*p - a).dot(ab) / sq;
                    (-0.1..=1.1).contains(&u).then(|| (*p - (a + ab * u.clamp(0.0, 1.0))).length())
                })
                .collect();
            let r = if dist.len() >= 6 { percentile(&mut dist, 0.2) } else { 0.25 * sq.sqrt() };
            Shape::Capsule { offset: local(&binds, t.joint, a), tail: local(&binds, t.joint, b), radius: r.max(0.005) as f64 }
        };
        notes.push(json!({"joint": names[t.joint], "collider": name, "samples": pts.len(), "radius": shape.radius()}));
        groups[t.group].1.push(name.clone());
        made.push(Collider { name, joint: names[t.joint].clone(), shape });
    }
    if made.is_empty() {
        return Err("no collider could be placed, the skinned vertices of the head, neck, spine and arms were not found".into());
    }
    let mut cfg = model::load(doc);
    replace_auto(&mut cfg, made, groups, attach);
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"colliders": notes, "groups": cfg.collider_groups.iter().filter(|g| g.name.starts_with("auto_")).map(|g| g.name.clone()).collect::<Vec<_>>()}))
}
