use std::collections::HashMap;

use glam::Vec3;
use serde_json::json;

use crate::data::lbs;
use crate::grade::*;
use crate::pose::Pose;
use crate::{Ctx, Section, Status, Worst};

fn normals(pos: &[Vec3], tris: &[u32]) -> Vec<Vec3> {
    let mut acc = vec![Vec3::ZERO; pos.len()];
    for t in tris.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        acc[a] += n;
        acc[b] += n;
        acc[c] += n;
    }
    acc.into_iter().map(|n| n.normalize_or_zero()).collect()
}

fn largest(c: &Ctx) -> usize {
    (0..c.comps.len()).max_by_key(|i| c.comps[*i].vertices).unwrap_or(0)
}

fn is_big(c: &Ctx, i: usize) -> bool {
    c.comps[i].vertices * 5 >= c.comps[largest(c)].vertices
}

pub fn cloth(c: &Ctx, poses: &[Pose]) -> Vec<(usize, f32)> {
    if c.comps.len() < 2 {
        return Vec::new();
    }
    let body = largest(c);
    let bm = c.comps[body].mesh;
    let cloths: Vec<usize> = (0..c.comps.len()).filter(|i| *i != body && c.comps[*i].mesh != bm && is_big(c, *i)).collect();
    if cloths.is_empty() {
        return Vec::new();
    }
    let bmd = &c.data[bm];
    let h = c.h;
    let cell = 0.03 * h;
    let key = |p: Vec3| ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32);
    let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
    for v in 0..bmd.pos.len() {
        if bmd.comp[v] as usize == body {
            grid.entry(key(c.rest[bm][v])).or_default().push(v as u32);
        }
    }
    let n0 = normals(&c.rest[bm], bmd.tris);
    let mut probes: Vec<(usize, usize, usize, usize)> = Vec::new();
    for &ci in &cloths {
        let mi = c.comps[ci].mesh;
        for v in 0..c.data[mi].pos.len() {
            if c.data[mi].comp[v] as usize != ci {
                continue;
            }
            let p = c.rest[mi][v];
            let k = key(p);
            let mut best: Option<(f32, usize)> = None;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(list) = grid.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                            for &b in list {
                                let d = c.rest[bm][b as usize].distance(p);
                                if best.is_none_or(|x| d < x.0) {
                                    best = Some((d, b as usize));
                                }
                            }
                        }
                    }
                }
            }
            if let Some((d, b)) = best {
                if d < 0.05 * h && (p - c.rest[bm][b]).dot(n0[b]) > 0.002 * h {
                    probes.push((ci, mi, v, b));
                }
            }
        }
    }
    let mut worst: HashMap<usize, f32> = HashMap::new();
    for pose in poses.iter().take(6) {
        let skin = c.rig.pose(&pose.rots);
        let body_pos = lbs(bmd, &skin);
        let n1 = normals(&body_pos, bmd.tris);
        let mut cache: HashMap<usize, Vec<Vec3>> = HashMap::new();
        let mut hits: HashMap<usize, (usize, usize)> = HashMap::new();
        for &(ci, mi, v, b) in &probes {
            let posed = cache.entry(mi).or_insert_with(|| lbs(&c.data[mi], &skin));
            let e = hits.entry(ci).or_default();
            e.1 += 1;
            if (posed[v] - body_pos[b]).dot(n1[b]) < -0.003 * h {
                e.0 += 1;
            }
        }
        for (ci, (hit, all)) in hits {
            let f = hit as f32 / all.max(1) as f32;
            let slot = worst.entry(ci).or_insert(0.0);
            *slot = slot.max(f);
        }
    }
    cloths.into_iter().map(|ci| (ci, worst.get(&ci).copied().unwrap_or(0.0))).collect()
}

pub fn parts(c: &Ctx, comp_max: &[f32], pen: &[(usize, f32)]) -> Section {
    let n = c.comps.len();
    if n <= 1 && c.statics == 0 {
        return Section::new("parts", "Parts", Status::Pass, 0.0, None, "Not scored: one connected piece.".into(), Vec::new(), json!({"applicable": false, "components": n}));
    }
    let big = if n == 0 { 0 } else { largest(c) };
    let mut rigid = vec![0usize; n];
    let mut first = vec![None; n];
    let mut lo = vec![Vec3::splat(f32::INFINITY); n];
    let mut hi = vec![Vec3::splat(f32::NEG_INFINITY); n];
    for (mi, md) in c.data.iter().enumerate() {
        for v in 0..md.pos.len() {
            let ci = md.comp[v] as usize;
            lo[ci] = lo[ci].min(c.rest[mi][v]);
            hi[ci] = hi[ci].max(c.rest[mi][v]);
            if md.peak[v] >= PART_RIGID {
                rigid[ci] += 1;
            }
            if first[ci].is_none() {
                first[ci] = Some((mi, v));
            }
        }
    }
    let (mut small, mut deformed, mut soft) = (0usize, 0usize, 0usize);
    let mut worst = Vec::new();
    let mut rows = Vec::new();
    for i in 0..n {
        if i == big || is_big(c, i) {
            continue;
        }
        small += 1;
        let frac = rigid[i] as f32 / c.comps[i].vertices.max(1) as f32;
        let stretch = comp_max.get(i).copied().unwrap_or(1.0);
        let ext = (hi[i] - lo[i]).to_array();
        let (e_min, e_max) = (ext.iter().cloned().fold(f32::INFINITY, f32::min), ext.iter().cloned().fold(0.0f32, f32::max));
        let compact = e_max <= PART_COMPACT * e_min.max(1e-6);
        let state = if stretch > PART_DEFORMED && compact {
            deformed += 1;
            "deformed"
        } else if frac < PART_RIGID_FRAC || stretch > PART_SOFT_STRETCH {
            soft += 1;
            "soft"
        } else {
            "rigid"
        };
        if state != "rigid" {
            if let Some((mi, v)) = first[i] {
                worst.push(Worst::at(c.rig, &c.data[mi], v, stretch.max(1.0 - frac), None));
            }
        }
        if rows.len() < 40 {
            rows.push(json!({"component": i, "mesh": c.data[c.comps[i].mesh].index, "vertices": c.comps[i].vertices, "rigid_fraction": frac, "max_stretch": stretch, "state": state}));
        }
    }
    let cloth_bad = pen.iter().filter(|p| p.1 >= CLOTH_PEN.1).count();
    let cloth_soft = pen.iter().filter(|p| p.1 >= CLOTH_PEN.0 && p.1 < CLOTH_PEN.1).count();
    let total = (small + pen.len() + c.statics).max(1);
    let bad = deformed + cloth_bad;
    let warn = soft + cloth_soft + c.statics;
    let status = if bad > 0 {
        Status::Fail
    } else if warn > 0 {
        Status::Warn
    } else {
        Status::Pass
    };
    let score = 100.0 * (1.0 - (bad as f32 + 0.5 * warn as f32) / total as f32).clamp(0.0, 1.0);
    let max_pen = pen.iter().map(|p| p.1).fold(0.0f32, f32::max);
    let detail = format!(
        "{small} small parts: {deformed} deform under range of motion poses, {soft} are not rigid. {} cloth pieces, worst penetration {:.1} percent of probed vertices. {} meshes carry no skin.",
        pen.len(),
        max_pen * 100.0,
        c.statics
    );
    let worst = {
        let mut w = worst;
        w.sort_by(|a, b| b.value.total_cmp(&a.value));
        w.truncate(10);
        w
    };
    Section::new("parts", "Parts", status, (bad + warn) as f64 / total as f64, Some(score), detail, worst, json!({"applicable": true, "components": n, "small": small, "deformed": deformed, "soft": soft, "cloth": pen.iter().map(|p| json!({"component": p.0, "penetration": p.1})).collect::<Vec<_>>(), "unskinned_meshes": c.statics, "rows": rows}))
}
