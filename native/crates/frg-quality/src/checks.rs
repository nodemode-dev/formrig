use std::collections::HashMap;

use glam::Vec3;
use serde_json::json;

use crate::grade::*;
use crate::roles::{Kind, Limb};
use crate::{Ctx, Section, Status, Worst};

fn top(mut v: Vec<Worst>, n: usize) -> Vec<Worst> {
    v.sort_by(|a, b| b.value.total_cmp(&a.value));
    v.truncate(n);
    v
}

pub fn binding(c: &Ctx) -> Section {
    let (mut verts, mut zero, mut off, mut bad_index, mut over4) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut worst = Vec::new();
    for md in c.data {
        for v in 0..md.pos.len() {
            verts += 1;
            let mut distinct = 0;
            let mut invalid = false;
            for a in 0..8 {
                if md.w[v][a] > 0.0 {
                    if md.j[v][a] as usize >= c.rig.len() {
                        invalid = true;
                    }
                    if (0..a).all(|b| md.w[v][b] <= 0.0 || md.j[v][b] != md.j[v][a]) {
                        distinct += 1;
                    }
                }
            }
            if distinct > 4 {
                over4 += 1;
            }
            let t = md.total[v];
            let bad = if invalid {
                bad_index += 1;
                true
            } else if t < 1e-6 {
                zero += 1;
                true
            } else if (t - 1.0).abs() > BIND_SUM_TOL {
                off += 1;
                true
            } else {
                false
            };
            if bad && worst.len() < 4000 {
                worst.push(Worst::at(c.rig, md, v, (t - 1.0).abs().max(if t < 1e-6 { 1.0 } else { 0.0 }), None));
            }
        }
    }
    let bad = zero + off + bad_index;
    let frac = bad as f32 / verts.max(1) as f32;
    let status = if bad == 0 {
        Status::Pass
    } else if frac < BIND_WARN_FRAC {
        Status::Warn
    } else {
        Status::Fail
    };
    let score = if bad == 0 { 100.0 } else { 100.0 * (1.0 - (frac / BIND_WARN_FRAC / 2.0).min(1.0)) };
    let detail = format!("{zero} vertices with no weight, {off} whose weights do not sum to one, {bad_index} with a joint outside the skeleton, of {verts}. {over4} use more than 4 influences.");
    Section::new("binding", "Binding", status, frac as f64, Some(score), detail, top(worst, 10), json!({"vertices": verts, "zero": zero, "not_normalised": off, "bad_index": bad_index, "over_four": over4}))
}

fn code(c: &Ctx, d: usize, j: usize) -> (u8, usize) {
    let (a, b) = (&c.rig.roles[d], &c.rig.roles[j]);
    let (la, lb) = (c.rig.limbs[d], c.rig.limbs[j]);
    if la == Limb::Unknown || lb == Limb::Unknown {
        return (if c.rig.hop(d, j) > 6 { 1 } else { 0 }, 0);
    }
    let arm = |l: Limb| matches!(l, Limb::ArmL | Limb::ArmR);
    let leg = |l: Limb| matches!(l, Limb::LegL | Limb::LegR);
    if la == lb && la != Limb::Core {
        return (if a.kind == Kind::Finger && b.kind == Kind::Finger && a.finger != b.finger { 1 } else { 0 }, 0);
    }
    if la == Limb::Core && lb == Limb::Core {
        return (0, 0);
    }
    let upper_arm = |side: i8| c.rig.find(Kind::UpperArm, side);
    if (la == Limb::Core && arm(lb)) || (lb == Limb::Core && arm(la)) {
        let (core, armj, armr) = if la == Limb::Core { (a, j, b) } else { (b, d, a) };
        if matches!(core.kind, Kind::Spine | Kind::Neck | Kind::Head) && matches!(armr.kind, Kind::Shoulder | Kind::UpperArm) {
            return (2, upper_arm(armr.side).unwrap_or(armj));
        }
        return (1, 0);
    }
    if (la == Limb::Core && leg(lb)) || (lb == Limb::Core && leg(la)) {
        let (core, legj, legr) = if la == Limb::Core { (a, j, b) } else { (b, d, a) };
        return match core.kind {
            Kind::Hips if legr.kind == Kind::UpperLeg => (0, 0),
            Kind::Spine if legr.kind == Kind::UpperLeg => (4, legj),
            _ => (1, 0),
        };
    }
    if (arm(la) && arm(lb)) || (leg(la) && leg(lb)) {
        return (3, 0);
    }
    (1, 0)
}

pub fn bleed(c: &Ctx) -> Section {
    let n = c.rig.len();
    let table: Vec<(u8, usize)> = (0..n * n).map(|i| code(c, i / n, i % n)).collect();
    let mut verts = 0usize;
    let mut bad = 0usize;
    let mut sum = 0.0f64;
    let mut worst = Vec::new();
    let mut pairs: HashMap<(Limb, Limb), usize> = HashMap::new();
    let h = c.h;
    for (mi, md) in c.data.iter().enumerate() {
        for v in 0..md.pos.len() {
            verts += 1;
            let d = md.dom[v] as usize;
            if d >= n {
                continue;
            }
            let p = c.rest[mi][v];
            let mut b = 0.0f32;
            let mut culprit = (0usize, 0.0f32);
            for a in 0..8 {
                let w = md.w[v][a];
                let j = md.j[v][a] as usize;
                if w < BLEED_MIN_WEIGHT || j >= n || j == d {
                    continue;
                }
                let (k, z) = table[d * n + j];
                let unrelated = match k {
                    0 => false,
                    1 => true,
                    2 => p.distance(c.rig.pos(z)) > SHOULDER_ZONE * h,
                    3 => c.frame.is_none_or(|f| (p - f.centre).dot(f.lat).abs() > CENTRE_ZONE * h),
                    _ => p.distance(c.rig.pos(z)) > HIP_ZONE * h,
                };
                if unrelated {
                    b += w;
                    if w > culprit.1 {
                        culprit = (j, w);
                    }
                }
            }
            sum += b as f64;
            if b > BLEED_VERTEX {
                bad += 1;
                *pairs.entry((c.rig.limbs[d], c.rig.limbs[culprit.0])).or_default() += 1;
                if worst.len() < 4000 {
                    worst.push(Worst::at(c.rig, md, v, b, Some(culprit.0)));
                }
            }
        }
    }
    let frac = bad as f32 / verts.max(1) as f32;
    let (status, score) = lo(frac, BLEED);
    let mut pair_list: Vec<_> = pairs.into_iter().collect();
    pair_list.sort_by_key(|p| std::cmp::Reverse(p.1));
    let names: Vec<_> = pair_list.iter().take(6).map(|((a, b), n)| json!({"from": format!("{a:?}"), "to": format!("{b:?}"), "vertices": n})).collect();
    let detail = format!("{bad} of {verts} vertices carry more than {:.0} percent weight from unrelated joints; mean unrelated weight {:.4}.", BLEED_VERTEX * 100.0, sum / verts.max(1) as f64);
    Section::new("bleed", "Bleed", status, frac as f64, Some(score), detail, top(worst, 10), json!({"bad_vertices": bad, "mean": sum / verts.max(1) as f64, "pairs": names}))
}

fn merged(md: &crate::data::MeshData, v: usize) -> Vec<(u16, f32)> {
    let mut out: Vec<(u16, f32)> = Vec::with_capacity(8);
    for a in 0..8 {
        let w = md.w[v][a];
        if w > 0.0 {
            match out.iter_mut().find(|e| e.0 == md.j[v][a]) {
                Some(e) => e.1 += w,
                None => out.push((md.j[v][a], w)),
            }
        }
    }
    out
}

pub fn symmetry(c: &Ctx) -> Section {
    let na = |why: &str| Section::new("symmetry", "Symmetry", Status::Pass, 0.0, None, format!("Not scored: {why}."), Vec::new(), json!({"applicable": false}));
    let Some(f) = c.frame else { return na("no left and right limbs found by name") };
    let h = c.h;
    let cell = (SYMMETRY_TOL * h).max(1e-6);
    let key = |p: Vec3| ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32);
    let (mut verts, mut paired, mut sum) = (0usize, 0usize, 0.0f64);
    let mut worst = Vec::new();
    let mut bad = 0usize;
    for (mi, md) in c.data.iter().enumerate() {
        let rest = &c.rest[mi];
        let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        for (v, p) in rest.iter().enumerate() {
            grid.entry(key(*p)).or_default().push(v as u32);
        }
        for (v, p) in rest.iter().enumerate() {
            verts += 1;
            let m = *p - 2.0 * (*p - f.centre).dot(f.lat) * f.lat;
            let k = key(m);
            let mut best: Option<(f32, usize)> = None;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(list) = grid.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                            for &u in list {
                                let d = rest[u as usize].distance(m);
                                if d < SYMMETRY_TOL * h && best.is_none_or(|b| d < b.0) {
                                    best = Some((d, u as usize));
                                }
                            }
                        }
                    }
                }
            }
            let Some((_, u)) = best else { continue };
            paired += 1;
            let a = merged(md, v);
            let b = merged(md, u);
            let mut diff = 0.0f32;
            let mut matched = vec![false; b.len()];
            for (j, w) in &a {
                let mj = c.rig.mirror.get(*j as usize).copied().flatten().map(|x| x as u16);
                let other = mj.and_then(|mj| b.iter().position(|e| e.0 == mj));
                match other {
                    Some(i) => {
                        matched[i] = true;
                        diff += (w - b[i].1).abs();
                    }
                    None => diff += w,
                }
            }
            for (i, e) in b.iter().enumerate() {
                if !matched[i] {
                    diff += e.1;
                }
            }
            let d = 0.5 * diff;
            sum += d as f64;
            if d > 0.25 {
                bad += 1;
                if worst.len() < 4000 {
                    let j = a.iter().max_by(|x, y| x.1.total_cmp(&y.1)).map(|e| e.0 as usize);
                    worst.push(Worst::at(c.rig, md, v, d, j));
                }
            }
        }
    }
    let share = paired as f32 / verts.max(1) as f32;
    if share < SYMMETRY_MIN_PAIRED {
        return na(&format!("only {:.0} percent of vertices have a mirrored partner, the mesh is not symmetric", share * 100.0));
    }
    let mean = (sum / paired.max(1) as f64) as f32;
    let (status, score) = lo(mean, SYMMETRY);
    let detail = format!("Mean weight difference between mirrored vertices {mean:.4}; {bad} pairs differ by more than 0.25; {:.0} percent of vertices paired.", share * 100.0);
    Section::new("symmetry", "Symmetry", status, mean as f64, Some(score), detail, top(worst, 10), json!({"applicable": true, "paired": paired, "mean": mean, "bad_pairs": bad}))
}

pub fn caps(c: &Ctx, targets: &[(String, usize)]) -> Section {
    let mut rows = Vec::new();
    let mut worst_frac = 0.0f32;
    let mut worst = Vec::new();
    let mut tight = usize::MAX;
    for (_, n) in targets {
        tight = tight.min(*n);
    }
    for (name, cap) in targets {
        let (mut verts, mut lossy, mut over, mut sum) = (0usize, 0usize, 0usize, 0.0f64);
        for md in c.data {
            for v in 0..md.pos.len() {
                verts += 1;
                let mut m = merged(md, v);
                if m.len() > *cap {
                    over += 1;
                    m.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let total: f32 = m.iter().map(|e| e.1).sum::<f32>().max(1e-9);
                    let lost: f32 = m[*cap..].iter().map(|e| e.1).sum::<f32>() / total;
                    sum += lost as f64;
                    if lost > CAPS_LOSS {
                        lossy += 1;
                        if *cap == tight && worst.len() < 4000 {
                            worst.push(Worst::at(c.rig, md, v, lost, Some(m[*cap].0 as usize)));
                        }
                    }
                }
            }
        }
        let frac = lossy as f32 / verts.max(1) as f32;
        worst_frac = worst_frac.max(frac);
        rows.push(json!({"target": name, "cap": cap, "over_cap": over, "lossy": lossy, "mean_loss": sum / verts.max(1) as f64, "fraction": frac}));
    }
    let (status, score) = lo(worst_frac, CAPS);
    let detail = rows.iter().map(|r| format!("{}: {} vertices over {} influences, {} lose more than {:.0} percent of their weight", r["target"].as_str().unwrap_or(""), r["over_cap"], r["cap"], r["lossy"], CAPS_LOSS * 100.0)).collect::<Vec<_>>().join("; ") + ".";
    Section::new("caps", "Influence caps", status, worst_frac as f64, Some(score), detail, top(worst, 10), json!({"targets": rows}))
}
