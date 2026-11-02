use frg_core::{Template, TemplateKind};
use glam::Vec3;

use crate::cloud::{bbox, Cloud};

type Found = Vec<(String, [f32; 3], f32)>;

fn centroid<'a>(it: impl Iterator<Item = &'a Vec3>) -> Option<Vec3> {
    let (mut s, mut n) = (Vec3::ZERO, 0.0);
    for p in it {
        s += *p;
        n += 1.0;
    }
    (n > 0.0).then(|| s / n)
}

fn medial(c: &Cloud, z: f32, band: f32, min_y: f32) -> Option<Vec3> {
    bbox(c.pts.iter().filter(|p| (p.z - z).abs() < band && p.y > min_y)).map(|b| (b.0 + b.1) * 0.5)
}

pub fn guess(c: &Cloud, t: &Template) -> Found {
    let h = c.h;
    let (zmin, zmax) = c.pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, p| (a.0.min(p.z), a.1.max(p.z)));
    let len = (zmax - zmin).max(1e-4);
    let mut out: Vec<(String, Vec3, f32)> = Vec::new();
    let feet: Vec<Vec3> = c.range(0.0, 0.06 * h).to_vec();
    let fz_mid = bbox(feet.iter()).map_or((zmin + zmax) * 0.5, |b| (b.0.z + b.1.z) * 0.5);
    let foot = |sx: f32, front: bool| -> Vec3 {
        centroid(feet.iter().filter(|p| (p.x * sx > 0.0) && ((p.z > fz_mid) == front))).unwrap_or(Vec3::new(sx * 0.15 * len, 0.0, if front { zmin + 0.75 * len } else { zmin + 0.25 * len }))
    };
    let snout_pts = c.pts.iter().filter(|p| p.z > zmax - 0.04 * len);
    let snout_y = centroid(snout_pts).map_or(0.6 * h, |m| m.y);
    let head_m = medial(c, zmax - 0.13 * len, 0.05 * len, 0.35 * h).unwrap_or(Vec3::new(0.0, 0.8 * h, zmax - 0.13 * len));
    let front_z = (foot(1.0, true).z + foot(-1.0, true).z) * 0.5;
    let hind_z = (foot(1.0, false).z + foot(-1.0, false).z) * 0.5;
    let chest_m = medial(c, front_z, 0.03 * len, 0.3 * h).unwrap_or(Vec3::new(0.0, 0.62 * h, front_z));
    let pelvis_m = medial(c, hind_z, 0.03 * len, 0.3 * h).unwrap_or(Vec3::new(0.0, 0.62 * h, hind_z));
    let chest = Vec3::new(0.0, chest_m.y, front_z);
    let pelvis = Vec3::new(0.0, pelvis_m.y, hind_z);
    let head = Vec3::new(0.0, head_m.y, head_m.z);
    let neck_z = chest.z + 0.55 * (head.z - chest.z);
    let neck = medial(c, neck_z, 0.03 * len, 0.3 * h).map_or(chest.lerp(head, 0.5), |m| Vec3::new(0.0, m.y, neck_z));
    let low = 0.3;
    out.push(("head".into(), head, low));
    out.push(("neck".into(), neck, low));
    out.push(("chest".into(), chest, low));
    out.push(("pelvis".into(), pelvis, low));
    if t.kind == TemplateKind::Quadruped {
        out.push(("snout".into(), Vec3::new(0.0, snout_y, zmax - 0.02 * len), low));
        if t.tail > 0 {
            let tail_y = centroid(c.pts.iter().filter(|p| p.z < zmin + 0.04 * len)).map_or(0.5 * h, |m| m.y);
            out.push(("tail_tip".into(), Vec3::new(0.0, tail_y, zmin + 0.015 * len), low));
        }
        for (sfx, sx) in [("l", 1.0f32), ("r", -1.0)] {
            let f = foot(sx, true);
            let b = foot(sx, false);
            out.push((format!("shoulder_{sfx}"), Vec3::new(f.x * 0.85, 0.66 * h, f.z), low));
            out.push((format!("elbow_{sfx}"), Vec3::new(f.x, 0.4 * h, f.z - 0.02 * len), low));
            out.push((format!("front_ankle_{sfx}"), Vec3::new(f.x, 0.15 * h, f.z), low));
            out.push((format!("front_toe_{sfx}"), Vec3::new(f.x, 0.02 * h, f.z + 0.03 * len), low));
            out.push((format!("hip_{sfx}"), Vec3::new(b.x * 0.85, 0.66 * h, b.z), low));
            out.push((format!("stifle_{sfx}"), Vec3::new(b.x, 0.45 * h, b.z + 0.03 * len), low));
            out.push((format!("hock_{sfx}"), Vec3::new(b.x, 0.25 * h, b.z - 0.03 * len), low));
            out.push((format!("hind_toe_{sfx}"), Vec3::new(b.x, 0.02 * h, b.z + 0.03 * len), low));
        }
    } else {
        let beak_y = centroid(c.pts.iter().filter(|p| p.z > zmax - 0.04 * len)).map_or(0.7 * h, |m| m.y);
        out.push(("beak".into(), Vec3::new(0.0, beak_y, zmax - 0.01 * len), low));
        let tail_y = centroid(c.pts.iter().filter(|p| p.z < zmin + 0.04 * len)).map_or(0.4 * h, |m| m.y);
        out.push(("tail_tip".into(), Vec3::new(0.0, tail_y, zmin + 0.015 * len), low));
        let span = c.pts.iter().fold(0.0f32, |a, p| a.max(p.x.abs()));
        for (sfx, sx) in [("l", 1.0f32), ("r", -1.0)] {
            let feet_all: Vec<&Vec3> = feet.iter().filter(|p| p.x * sx > 0.0).collect();
            let f = centroid(feet_all.into_iter()).unwrap_or(Vec3::new(sx * 0.05 * h, 0.0, pelvis.z));
            let tip = c.pts.iter().filter(|p| p.x * sx > span * 0.9).fold(None::<Vec3>, |a, p| Some(a.map_or(*p, |q| if p.x * sx > q.x * sx { *p } else { q })));
            let tip = tip.unwrap_or(Vec3::new(sx * span, chest.y, chest.z));
            let root = Vec3::new(sx * 0.08 * span.max(0.1 * len), chest.y, chest.z);
            out.push((format!("wing_root_{sfx}"), root, low));
            out.push((format!("wing_elbow_{sfx}"), root.lerp(tip, 0.4), low));
            out.push((format!("wing_wrist_{sfx}"), root.lerp(tip, 0.7), low));
            out.push((format!("wing_tip_{sfx}"), tip, low));
            out.push((format!("hip_{sfx}"), Vec3::new(f.x, 0.5 * h, pelvis.z), low));
            out.push((format!("knee_{sfx}"), Vec3::new(f.x, 0.3 * h, pelvis.z + 0.04 * len), low));
            out.push((format!("ankle_{sfx}"), Vec3::new(f.x, 0.12 * h, f.z), low));
            out.push((format!("toe_{sfx}"), Vec3::new(f.x, 0.015 * h, f.z + 0.03 * len), low));
        }
    }
    out.into_iter().map(|(id, p, conf)| (id, c.to_world(p).to_array(), conf)).collect()
}

pub fn generic(c: &Cloud, t: &Template) -> Found {
    let h = c.h;
    let all = bbox(c.pts.iter());
    let mid = all.map_or(Vec3::ZERO, |b| (b.0 + b.1) * 0.5);
    let bottom = bbox(c.range(0.0, 0.05 * h).iter()).map_or(Vec3::ZERO, |b| (b.0 + b.1) * 0.5);
    let top = bbox(c.range(0.95 * h, h).iter()).map_or(Vec3::ZERO, |b| (b.0 + b.1) * 0.5);
    let mut out = vec![("root".to_string(), Vec3::new(bottom.x, 0.0, bottom.z), 0.3)];
    match t.kind {
        TemplateKind::Multileg | TemplateKind::Tentacle => out.push(("tip".into(), Vec3::new(top.x, h, top.z), 0.3)),
        _ => out.push(("body".into(), mid, 0.3)),
    }
    out.into_iter().map(|(id, p, conf)| (id, c.to_world(p).to_array(), conf)).collect()
}
