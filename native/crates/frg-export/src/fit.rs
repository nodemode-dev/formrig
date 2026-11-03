use std::collections::HashMap;

use frg_core::Mesh;
use glam::{Mat4, Quat, Vec3};

const MAX_CLASSES: usize = 4;
const STEPS: [f32; 5] = [0.2, 0.1, 0.05, 0.025, 0.0125];

pub(crate) struct Setup<'a> {
    pub skin: &'a [Mat4],
    pub pairs: &'a [(Quat, Quat)],
    pub dqs: bool,
    pub rep: &'a [usize],
    pub adj: &'a [Vec<usize>],
    pub posed: &'a [[f32; 3]],
    pub sweeps: usize,
}

fn pose_at(p: Vec3, w: &[f32; MAX_CLASSES], cand: &[usize], s: &Setup) -> Vec3 {
    let mut total = 0.0f32;
    let mut sum = Mat4::ZERO;
    let (mut real, mut dual) = (Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(0.0, 0.0, 0.0, 0.0));
    let mut first: Option<Quat> = None;
    for (i, &j) in cand.iter().enumerate() {
        if w[i] <= 0.0 {
            continue;
        }
        total += w[i];
        sum += s.skin[j] * w[i];
        let (r, d) = s.pairs[j];
        let sign = match first {
            None => {
                first = Some(r);
                1.0
            }
            Some(f) if f.dot(r) < 0.0 => -1.0,
            Some(_) => 1.0,
        };
        real += r * (w[i] * sign);
        dual += d * (w[i] * sign);
    }
    if total <= 1e-9 {
        return p;
    }
    let len = real.length();
    if s.dqs && len > 1e-9 {
        let (r, d) = (real * (1.0 / len), dual * (1.0 / len));
        return r * p + (d * r.conjugate() * 2.0).xyz();
    }
    (sum * (1.0 / total)).transform_point3(p)
}

fn pen(x: f32) -> f32 {
    let l = x.max(1e-3).ln();
    4.0 * l * l + 200.0 * (0.75 - x).max(0.0).powi(2) + 100.0 * (x - 1.3).max(0.0).powi(2)
}

fn fan(a: Vec3, b: Vec3, d: Vec3, c: Vec3) -> f32 {
    (a - c).dot((b - c).cross(d - c)).abs() / 6.0
}

pub(crate) fn fit_weights(mesh: &mut Mesh, region: &[bool], s: &Setup) -> usize {
    let n = mesh.positions.len();
    let free: Vec<usize> = (0..n).filter(|v| s.rep[*v] == *v && region[*v] && !s.adj[*v].is_empty()).collect();
    if free.is_empty() {
        return 0;
    }
    let mut mass: HashMap<usize, f32> = HashMap::new();
    let rows: Vec<Vec<(usize, f32)>> = (0..n)
        .map(|v| {
            let mut m: HashMap<usize, f32> = HashMap::new();
            for set in &mesh.skin {
                if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                    for k in 0..4 {
                        if w[k] > 0.0 {
                            *m.entry(j[k] as usize).or_default() += w[k];
                        }
                    }
                }
            }
            m.into_iter().collect()
        })
        .collect();
    for &v in &free {
        for &(j, w) in &rows[v] {
            *mass.entry(j).or_default() += w;
        }
    }
    let same = |a: usize, b: usize| s.skin[a].to_cols_array().iter().zip(s.skin[b].to_cols_array()).all(|(x, y)| (x - y).abs() < 1e-6);
    let mut order: Vec<(usize, f32)> = mass.into_iter().filter(|(j, _)| *j < s.skin.len()).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut cand: Vec<usize> = Vec::new();
    for (j, _) in &order {
        if !cand.iter().any(|c| same(*c, *j)) && cand.len() < MAX_CLASSES {
            cand.push(*j);
        }
    }
    if cand.len() < 2 {
        return 0;
    }
    cand.sort_unstable();
    let class_of = |j: usize| cand.iter().position(|c| same(*c, j));
    let k = cand.len();
    let mut w: Vec<[f32; MAX_CLASSES]> = vec![[0.0; MAX_CLASSES]; n];
    for v in 0..n {
        for &(j, x) in &rows[s.rep[v]] {
            if let Some(c) = class_of(j) {
                w[v][c] += x;
            }
        }
        let t: f32 = w[v].iter().sum();
        if t > 1e-9 {
            w[v].iter_mut().for_each(|x| *x /= t);
        } else {
            w[v][0] = 1.0;
        }
    }
    let w0 = w.clone();
    let rest: Vec<Vec3> = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
    let mut now: Vec<Vec3> = s.posed.iter().map(|p| Vec3::from(*p)).collect();
    for &v in &free {
        now[v] = pose_at(rest[v], &w[v], &cand, s);
    }
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut of: Vec<Vec<usize>> = vec![Vec::new(); n];
    for t in mesh.indices.as_chunks::<3>().0 {
        let r = [s.rep[t[0] as usize], s.rep[t[1] as usize], s.rep[t[2] as usize]];
        if r[0] != r[1] && r[1] != r[2] && r[0] != r[2] && region[r[0]] && region[r[1]] && region[r[2]] {
            for x in r {
                of[x].push(tris.len());
            }
            tris.push(r);
        }
    }
    let members: Vec<usize> = (0..n).filter(|v| region[*v] && s.rep[*v] == *v).collect();
    let centre = |pos: &[Vec3]| members.iter().map(|v| pos[*v]).sum::<Vec3>() / members.len() as f32;
    let c0 = centre(&rest);
    let v0: f32 = tris.iter().map(|t| fan(rest[t[0]], rest[t[1]], rest[t[2]], c0)).sum();
    if v0 <= 1e-12 {
        return 0;
    }
    let tri_vol = |t: &[usize; 3], pos: &[Vec3], c: Vec3| fan(pos[t[0]], pos[t[1]], pos[t[2]], c);
    let local = |v: usize, wv: &[f32; MAX_CLASSES], p: Vec3, now: &[Vec3], w: &[[f32; MAX_CLASSES]], other: f32, c: Vec3| -> f32 {
        let mut e = 0.0f32;
        for &u in &s.adj[v] {
            let was = (rest[v] - rest[u]).length();
            if was > 1e-9 {
                e += pen((p - now[u]).length() / was);
            }
            e += 0.3 * (0..k).map(|i| (wv[i] - w[u][i]).powi(2)).sum::<f32>();
        }
        e += 0.05 * (0..k).map(|i| (wv[i] - w0[v][i]).powi(2)).sum::<f32>();
        let mut vol = other;
        let mut bad = 0.0f32;
        for &t in &of[v] {
            let tr = &tris[t];
            let at = |x: usize| if x == v { p } else { now[x] };
            vol += fan(at(tr[0]), at(tr[1]), at(tr[2]), c);
            let flip = (rest[tr[1]] - rest[tr[0]]).cross(rest[tr[2]] - rest[tr[0]]).dot((at(tr[1]) - at(tr[0])).cross(at(tr[2]) - at(tr[0]))) < 0.0;
            if flip {
                bad += 50.0;
            }
        }
        let r = vol / v0 - 1.0;
        e + 2500.0 * r * r + 60000.0 * (r.abs() - 0.03).max(0.0).powi(2) + bad
    };
    let reps = STEPS.len() * s.sweeps.max(1);
    for pass in 0..reps {
        let step = STEPS[pass / s.sweeps.max(1)];
        let c = centre(&now);
        for &v in &free {
            let mut total = 0.0f32;
            for &t in &of[v] {
                total += tri_vol(&tris[t], &now, c);
            }
            let all: f32 = tris.iter().map(|t| tri_vol(t, &now, c)).sum();
            let other = all - total;
            let mut best_w = w[v];
            let mut best_p = now[v];
            let mut best_e = local(v, &w[v], now[v], &now, &w, other, c);
            for i in 0..k {
                for j in 0..k {
                    if i == j || w[v][i] < 1e-6 {
                        continue;
                    }
                    let d = step.min(w[v][i]);
                    let mut trial = w[v];
                    trial[i] -= d;
                    trial[j] += d;
                    let p = pose_at(rest[v], &trial, &cand, s);
                    let e = local(v, &trial, p, &now, &w, other, c);
                    if e < best_e - 1e-7 {
                        best_e = e;
                        best_w = trial;
                        best_p = p;
                    }
                }
            }
            w[v] = best_w;
            now[v] = best_p;
        }
    }
    let worst = |pos: &[Vec3]| -> f32 {
        let mut m = 1.0f32;
        for &v in &free {
            for &u in &s.adj[v] {
                let was = (rest[v] - rest[u]).length();
                if was > 1e-9 {
                    let r = (pos[v] - pos[u]).length() / was;
                    m = m.max(r).max(1.0 / r.max(1e-3));
                }
            }
        }
        m
    };
    let before: Vec<Vec3> = s.posed.iter().map(|p| Vec3::from(*p)).collect();
    if worst(&now) >= worst(&before) {
        return 0;
    }
    let mut is_free = vec![false; n];
    for &v in &free {
        is_free[v] = true;
    }
    for v in 0..n {
        if !region[v] || !is_free[s.rep[v]] {
            continue;
        }
        let src = w[s.rep[v]];
        let mut row: Vec<(u16, f32)> = (0..k).filter(|i| src[*i] > 1e-4).map(|i| (cand[i] as u16, src[i])).collect();
        let sum: f32 = row.iter().map(|r| r.1).sum();
        row.iter_mut().for_each(|r| r.1 /= sum);
        for (si, set) in mesh.skin.iter_mut().enumerate() {
            set.joints[v] = [0; 4];
            set.weights[v] = [0.0; 4];
            if si == 0 {
                for (q, (j, x)) in row.iter().enumerate() {
                    set.joints[v][q] = *j;
                    set.weights[v][q] = *x;
                }
            }
        }
    }
    free.len()
}
