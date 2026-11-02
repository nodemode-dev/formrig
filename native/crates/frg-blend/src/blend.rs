use frg_core::Document;
use serde_json::{json, Value};

use crate::graph::Graph;
use crate::infl::{self, Infl};
use crate::region::{self, Region};
use crate::source;
use crate::{fail, Fail};

const TOUCH: f32 = 1e-4;

fn r6(x: f32) -> f64 {
    (x as f64 * 1e6).round() / 1e6
}

fn mass(list: &Infl, joints: &[bool]) -> f32 {
    list.iter().filter(|e| joints.get(e.0 as usize).copied().unwrap_or(false)).map(|e| e.1).sum()
}

fn raw_mask(r: &Region, n_joints: usize, mi: usize, first: usize, live: &[Infl], src: &[Option<Infl>], g: &Graph) -> Option<Vec<f32>> {
    let n = live.len();
    let mut x = vec![0f32; n];
    match r {
        Region::Joints { joints, .. } => {
            let mut set = vec![false; n_joints];
            for j in joints {
                if *j < n_joints {
                    set[*j] = true;
                }
            }
            for v in 0..n {
                let a = mass(&live[v], &set);
                let b = src[v].as_ref().map_or(0.0, |s| mass(s, &set));
                x[v] = a.max(b).min(1.0);
            }
        }
        Region::Vertices { mesh, list, .. } => {
            if mesh.unwrap_or(first) != mi {
                return None;
            }
            for v in list {
                if (*v as usize) < n {
                    x[*v as usize] = 1.0;
                }
            }
        }
    }
    for v in 0..n {
        let r = g.rep[v] as usize;
        if r != v {
            x[r] = x[r].max(x[v]);
        }
    }
    for v in 0..n {
        x[v] = x[g.rep[v] as usize];
    }
    Some(x)
}

fn compose(old: &[Infl], src: &[Option<Infl>], k: &[f32], locked: &[bool], cap: usize) -> Vec<Infl> {
    (0..old.len())
        .map(|v| match (&src[v], k[v] >= TOUCH) {
            (Some(s), true) => infl::settle(&old[v], infl::mix(&old[v], 1.0 - k[v], s, k[v]), locked, cap),
            _ => old[v].clone(),
        })
        .collect()
}

struct Jump {
    edges: usize,
    l1: f32,
    ch: f32,
}

fn border(g: &Graph, mask: &[f32], w: &[Infl]) -> Jump {
    let mut j = Jump { edges: 0, l1: 0.0, ch: 0.0 };
    for (a, b) in g.edges() {
        if (mask[a] >= 0.5) != (mask[b] >= 0.5) {
            j.edges += 1;
            j.l1 = j.l1.max(infl::distance(&w[a], &w[b]));
            j.ch = j.ch.max(infl::max_diff(&w[a], &w[b]).0);
        }
    }
    j
}

fn everywhere(g: &Graph, w: &[Infl]) -> f32 {
    g.edges().map(|(a, b)| infl::max_diff(&w[a], &w[b]).0).fold(0.0, f32::max)
}

fn jump_json(j: &Jump) -> Value {
    json!({"edges": j.edges, "largest_weight_jump": r6(j.ch), "largest_distance": r6(j.l1)})
}

pub fn run(doc: &mut Document, args: &Value) -> Result<(Value, bool), Fail> {
    source::ready(doc)?;
    let from = args.get("from").ok_or_else(|| fail("bad_args", "from is required: a candidate index or geometric"))?;
    if from.as_str().is_some_and(|s| s.eq_ignore_ascii_case("live")) {
        return Err(fail("bad_args", "from is a candidate index or geometric"));
    }
    let amount = match args.get("amount") {
        None | Some(Value::Null) => 1.0,
        Some(v) => v.as_f64().filter(|x| x.is_finite() && (0.0..=1.0).contains(x)).ok_or_else(|| fail("bad_args", "amount must be between 0 and 1"))? as f32,
    };
    let falloff = match args.get("falloff") {
        None | Some(Value::Null) => 6,
        Some(v) => v.as_u64().filter(|x| *x <= 32).ok_or_else(|| fail("bad_args", "falloff is a ring count from 0 to 32"))? as usize,
    };
    let regions = region::parse(doc, args.get("regions").unwrap_or(&Value::Null))?;
    let src = source::resolve(doc, from)?;
    let n_joints = doc.skeleton.as_ref().map_or(0, |s| s.joints.len());
    let mut locked = vec![false; n_joints];
    for j in &doc.skin_locks {
        if *j < n_joints {
            locked[*j] = true;
        }
    }
    let covered: Vec<usize> = (0..doc.meshes.len()).filter(|i| src.weights[*i].is_some() && doc.meshes[*i].skinned()).collect();
    let first = *covered.first().ok_or_else(|| fail("mismatch", "the source holds no weights for a skinned mesh of this document"))?;
    let mut mesh_out = Vec::new();
    let mut changed_total = 0usize;
    for mi in covered {
        let Some(srcw) = src.weights[mi].as_ref() else { continue };
        let n = doc.meshes[mi].positions.len();
        if srcw.len() != n {
            return Err(fail("mismatch", format!("mesh {mi} has {n} vertices but the source has {}", srcw.len())));
        }
        let old: Vec<Infl> = (0..n).map(|v| infl::read(&doc.meshes[mi], v)).collect();
        let cap = infl::cap_of(&doc.meshes[mi]);
        let g = Graph::build(&doc.meshes[mi]);
        let mut raw_union = vec![0f32; n];
        let mut soft_union = vec![0f32; n];
        let mut per: Vec<(String, Vec<f32>)> = Vec::new();
        for r in &regions {
            let Some(raw) = raw_mask(r, n_joints, mi, first, &old, srcw, &g) else { continue };
            let mut soft = raw.clone();
            g.blur(&mut soft, falloff);
            for v in 0..n {
                raw_union[v] = raw_union[v].max(raw[v]);
                soft_union[v] = soft_union[v].max(soft[v]);
            }
            per.push((r.label().to_string(), soft));
        }
        if per.is_empty() {
            continue;
        }
        let k: Vec<f32> = (0..n).map(|v| if srcw[v].is_some() { amount * soft_union[v] } else { 0.0 }).collect();
        let kh: Vec<f32> = (0..n).map(|v| if srcw[v].is_some() && raw_union[v] >= 0.5 { amount } else { 0.0 }).collect();
        let new = compose(&old, srcw, &k, &locked, cap);
        let hard = compose(&old, srcw, &kh, &locked, cap);
        let mut changed = 0usize;
        for v in 0..n {
            if new[v] != old[v] {
                infl::write(&mut doc.meshes[mi], v, &new[v]);
                changed += 1;
            }
        }
        infl::trim(&mut doc.meshes[mi]);
        changed_total += changed;

        let mut regions_json = Vec::new();
        for (label, soft) in &per {
            let (mut cnt, mut a, mut b, mut c, mut worst) = (0usize, 0f64, 0f64, 0f64, 0f32);
            for v in 0..n {
                if soft[v] >= 0.5 {
                    if let Some(s) = &srcw[v] {
                        cnt += 1;
                        a += infl::distance(&old[v], &new[v]) as f64;
                        b += infl::distance(&old[v], s) as f64;
                        let d = infl::distance(&new[v], s);
                        c += d as f64;
                        worst = worst.max(d);
                    }
                }
            }
            let mean = |x: f64| if cnt > 0 { (x / cnt as f64 * 1e6).round() / 1e6 } else { 0.0 };
            regions_json.push(json!({"region": label, "vertices": cnt, "mean_change": mean(a), "mean_distance_to_source_before": mean(b), "mean_distance_to_source_after": mean(c), "largest_distance_to_source_after": r6(worst)}));
        }

        let mut k_step = 0f32;
        for (a, b) in g.edges() {
            k_step = k_step.max((k[a] - k[b]).abs());
        }
        let after: Vec<Infl> = (0..n).map(|v| infl::read(&doc.meshes[mi], v)).collect();
        let dense: Vec<Infl> = (0..n).map(|v| srcw[v].clone().unwrap_or_else(|| old[v].clone())).collect();
        let (mut sum_err, mut max_inf, mut over, mut lock_move) = (0f64, 0usize, 0usize, 0f32);
        for v in 0..n {
            let m = &doc.meshes[mi];
            let total: f64 = m.skin.iter().map(|s| s.weights[v].iter().map(|x| *x as f64).sum::<f64>()).sum();
            sum_err = sum_err.max((total - 1.0).abs());
            let count = after[v].len();
            max_inf = max_inf.max(count);
            if count > cap {
                over += 1;
            }
            for (j, l) in locked.iter().enumerate() {
                if *l {
                    lock_move = lock_move.max((infl::channel(&after[v], j as u16) - infl::channel(&old[v], j as u16)).abs());
                }
            }
        }
        mesh_out.push(json!({
            "mesh": mi,
            "vertices": n,
            "touched": k.iter().filter(|x| **x >= TOUCH).count(),
            "full": k.iter().filter(|x| **x >= amount * 0.999 && amount > 0.0).count(),
            "changed": changed,
            "regions": regions_json,
            "border": {"live": jump_json(&border(&g, &soft_union, &old)), "blended": jump_json(&border(&g, &soft_union, &after)), "hard_cut": jump_json(&border(&g, &raw_union, &hard))},
            "largest_blend_step_per_edge": r6(k_step),
            "largest_jump_anywhere": {"live": r6(everywhere(&g, &old)), "source": r6(everywhere(&g, &dense)), "blended": r6(everywhere(&g, &after))},
            "checks": {"cap": cap, "max_influences": max_inf, "vertices_over_cap": over, "largest_sum_error": sum_err, "largest_change_on_locked_joint": r6(lock_move)}
        }));
    }
    if changed_total > 0 {
        doc.rig.provisional_skin = false;
    }
    let out = json!({"from": src.label, "source": src.info, "amount": amount, "falloff": falloff, "regions": regions.iter().map(Region::label).collect::<Vec<_>>(), "changed": changed_total, "meshes": mesh_out});
    Ok((out, changed_total > 0))
}
