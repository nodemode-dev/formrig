use frg_core::Document;
use frg_drive::Skel;
use glam::{Quat, Vec3};
use serde_json::{json, Value};

use crate::model::{self, Shape};

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn round(x: f64) -> f64 {
    (x * 1e5).round() / 1e5
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

pub fn physbones(doc: &Document) -> Result<Value, String> {
    let cfg = model::load(doc);
    model::validate(doc, &cfg)?;
    let skel = if cfg.is_empty() { None } else { Some(Skel::new(doc).ok_or("the skeleton is missing or malformed")?) };
    let rest = skel.as_ref().map(|s| s.world(&s.rest));
    let parent = model::parents(doc);
    let mut chains: Vec<Value> = Vec::new();
    for s in &cfg.springs {
        let (Some(skel), Some(rest)) = (skel.as_ref(), rest.as_ref()) else { break };
        let driven = &s.joints[..s.joints.len() - 1];
        let idx: Vec<usize> = s.joints.iter().filter_map(|j| skel.find(&j.joint)).collect();
        let pull: Vec<f64> = driven.iter().map(|j| round(j.stiffness / (1.0 + j.stiffness))).collect();
        let momentum: Vec<f64> = driven.iter().map(|j| round(clamp01(1.0 - j.drag_force))).collect();
        let stiffness: Vec<f64> = driven.iter().map(|j| round(clamp01(j.stiffness / 4.0))).collect();
        let gravity: Vec<f64> = driven
            .iter()
            .map(|j| {
                let d = Vec3::new(j.gravity_dir[0] as f32, j.gravity_dir[1] as f32, j.gravity_dir[2] as f32).normalize_or_zero();
                round((j.gravity_power * (-d.y) as f64).clamp(-1.0, 1.0))
            })
            .collect();
        let radius: Vec<f64> = driven.iter().map(|j| round(j.hit_radius)).collect();
        let slanted = driven.iter().any(|j| {
            let d = Vec3::new(j.gravity_dir[0] as f32, j.gravity_dir[1] as f32, j.gravity_dir[2] as f32).normalize_or_zero();
            j.gravity_power != 0.0 && (d.x.abs() > 0.05 || d.z.abs() > 0.05)
        });
        let tip = *idx.last().unwrap_or(&0);
        let leaf = skel.children[tip].is_empty();
        let endpoint = if leaf && idx.len() >= 2 {
            let prev = idx[idx.len() - 2];
            let dir = (rest[tip].w_axis.truncate() - rest[prev].w_axis.truncate()).normalize_or_zero();
            let len = (rest[tip].w_axis.truncate() - rest[prev].w_axis.truncate()).length();
            let v = rest[tip].inverse().transform_vector3(dir * len);
            json!([round(v.x as f64), round(v.y as f64), round(v.z as f64)])
        } else {
            Value::Null
        };
        let mut ignore: Vec<String> = Vec::new();
        for (k, j) in idx.iter().enumerate().take(idx.len() - 1) {
            for c in &skel.children[*j] {
                if !idx.contains(c) && !(k + 1 < idx.len() && model::is_ancestor(&parent, *c, idx[k + 1])) {
                    ignore.push(skel.names[*c].clone());
                }
            }
        }
        let groups: Vec<&String> = cfg.collider_groups.iter().filter(|g| s.collider_groups.contains(&g.name)).flat_map(|g| g.colliders.iter()).collect();
        let mut notes = vec!["VRM stiffness is a force in metres per second, PhysBones Pull is a unitless ratio: the mapping is monotonic, tune by eye".to_string()];
        if slanted {
            notes.push("PhysBones gravity pulls straight down: the sideways part of gravityDir is lost".into());
        }
        if s.center.is_some() {
            notes.push("center has no PhysBones twin: Immobile (All Motion) is set to 0.5 as a stand-in".into());
        }
        if leaf {
            notes.push("the last joint has no child, Endpoint Position gives the extra end bone".into());
        }
        chains.push(json!({
            "name": s.name,
            "root_transform": s.joints[0].joint,
            "last_joint": s.joints[s.joints.len() - 1].joint,
            "integration_type": "Simplified",
            "pull": round(mean(&pull)),
            "spring": round(mean(&momentum)),
            "momentum": round(mean(&momentum)),
            "stiffness": round(mean(&stiffness)),
            "gravity": round(mean(&gravity)),
            "gravity_falloff": 0.0,
            "immobile_type": "AllMotion",
            "immobile": if s.center.is_some() { 0.5 } else { 0.0 },
            "radius": round(mean(&radius)),
            "allow_collision": "False",
            "colliders": groups,
            "limits": {"type": "None"},
            "endpoint_position": endpoint,
            "multi_child_type": if ignore.is_empty() { "Ignore" } else { "First" },
            "ignore_transforms": ignore,
            "parameter": s.name,
            "is_animated": !doc.clips.is_empty(),
            "max_stretch": cfg.jiggle.iter().find(|j| j.name == s.name).map(|j| round(j.max_stretch)),
            "max_squish": cfg.jiggle.iter().find(|j| j.name == s.name).map(|j| round(j.max_squish)),
            "stretch_motion": cfg.jiggle.iter().find(|j| j.name == s.name).map(|_| 0.5),
            "jiggle": cfg.jiggle.iter().find(|j| j.name == s.name).map(|j| j.preset.clone()),
            "grid": cfg.grids.iter().find(|g| g.chains.contains(&s.name)).map(|g| g.name.clone()),
            "curves": {"pull": pull, "spring": momentum, "momentum": momentum, "stiffness": stiffness, "gravity": gravity, "radius": radius},
            "notes": notes,
        }));
    }
    let colliders: Vec<Value> = cfg
        .colliders
        .iter()
        .map(|c| match &c.shape {
            Shape::Sphere { offset, radius } => json!({"name": c.name, "root_transform": c.joint, "shape_type": "Sphere", "radius": round(*radius), "position": offset.map(round), "rotation": [0.0, 0.0, 0.0, 1.0], "inside_bounds": false}),
            Shape::Capsule { offset, tail, radius } => {
                let a = Vec3::new(offset[0] as f32, offset[1] as f32, offset[2] as f32);
                let b = Vec3::new(tail[0] as f32, tail[1] as f32, tail[2] as f32);
                let axis = (b - a).normalize_or_zero();
                let q = if axis == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, axis) };
                let mid = (a + b) * 0.5;
                json!({"name": c.name, "root_transform": c.joint, "shape_type": "Capsule", "radius": round(*radius), "height": round((b - a).length() as f64 + 2.0 * *radius), "position": [round(mid.x as f64), round(mid.y as f64), round(mid.z as f64)], "rotation": [round(q.x as f64), round(q.y as f64), round(q.z as f64), round(q.w as f64)], "inside_bounds": false})
            }
        })
        .collect();
    let mut components: Vec<(String, usize)> = Vec::new();
    let mut grids: Vec<Value> = Vec::new();
    for g in &cfg.grids {
        let members: Vec<&model::Spring> = g.chains.iter().filter_map(|c| cfg.springs.iter().find(|s| &s.name == c)).collect();
        let transforms: usize = members.iter().map(|s| s.joints.len()).sum();
        let root = members.first().and_then(|s| skel.as_ref().and_then(|k| k.find(&s.joints[0].joint))).and_then(|j| parent.get(j).copied().flatten()).and_then(|p| skel.as_ref().map(|k| k.names[p].clone()));
        components.push((g.name.clone(), transforms + 1));
        grids.push(json!({"name": g.name, "root_transform": root, "multi_child_type": "Average", "chains": g.chains, "transforms": transforms + 1, "loop": g.closed, "allow_collision": "True", "note": "PhysBones averages the children of one root; it has no sideways link, the grid is the nearest twin"}));
    }
    for s in cfg.springs.iter().filter(|s| !cfg.grids.iter().any(|g| g.chains.contains(&s.name))) {
        components.push((s.name.clone(), s.joints.len()));
    }
    let over: Vec<Value> = components.iter().filter(|(_, n)| *n > 128).map(|(name, n)| json!({"component": name, "transforms": n, "limit": 128})).collect();
    let budget = json!({"transforms_per_component": 128, "components": components.iter().map(|(n, t)| json!({"name": n, "transforms": t})).collect::<Vec<_>>(), "over_budget": over, "global_colliders": cfg.colliders.len(), "global_collider_limit": 4, "ok": over.is_empty() && cfg.colliders.len() <= 4});
    let table = json!([
        {"vrm": "stiffness", "physbone": "Pull", "rule": "stiffness / (1 + stiffness)", "mode": "Simplified and Advanced"},
        {"vrm": "stiffness", "physbone": "Stiffness", "rule": "clamp(stiffness / 4, 0, 1)", "mode": "Advanced"},
        {"vrm": "dragForce", "physbone": "Spring", "rule": "1 - dragForce", "mode": "Simplified"},
        {"vrm": "dragForce", "physbone": "Momentum", "rule": "1 - dragForce", "mode": "Advanced"},
        {"vrm": "gravityPower, gravityDir", "physbone": "Gravity", "rule": "clamp(gravityPower * -gravityDir.y, -1, 1), positive pulls down", "mode": "both"},
        {"vrm": "hitRadius", "physbone": "Radius", "rule": "same metres", "mode": "both"},
        {"vrm": "center", "physbone": "Immobile (All Motion)", "rule": "0.5 when set", "mode": "both"},
        {"vrm": "springs[].joints", "physbone": "Root Transform, Endpoint Position, Ignore Transforms", "rule": "first joint is the root, a leaf tip gets an endpoint along the last bone", "mode": "both"},
        {"vrm": "colliderGroups", "physbone": "Colliders list with Allow Collision False", "rule": "union of the listed groups", "mode": "both"},
        {"vrm": "sphere collider", "physbone": "VRCPhysBoneCollider Sphere", "rule": "offset to Position, radius to Radius", "mode": "collider"},
        {"vrm": "capsule collider", "physbone": "VRCPhysBoneCollider Capsule", "rule": "Height = |tail - offset| + 2 radius, Position at the midpoint, Rotation turns Y onto the capsule axis", "mode": "collider"}
    ]);
    Ok(json!({
        "target": "VRChat PhysBones",
        "source": "https://creators.vrchat.com/common-components/physbones/",
        "approximate": true,
        "version": "1.0",
        "chains": chains,
        "grids": grids,
        "budget": budget,
        "colliders": colliders,
        "mapping": table,
    }))
}
