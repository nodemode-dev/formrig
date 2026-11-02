use std::collections::HashMap;

use frg_core::{Document, Mesh};
use glam::{Mat4, Quat, Vec3};

use crate::skel::{rot_of, Skel};

pub fn morphed(mesh: &Mesh, weights: &[f32]) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
    for (k, m) in mesh.morphs.iter().enumerate() {
        let w = weights.get(k).copied().unwrap_or(0.0);
        if w == 0.0 {
            continue;
        }
        for (o, d) in out.iter_mut().zip(&m.positions) {
            *o += Vec3::from(*d) * w;
        }
    }
    out
}

pub fn influences(mesh: &Mesh, v: usize, limit: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
    mesh.skin.iter().flat_map(move |s| {
        let (j, w) = (s.joints.get(v).copied().unwrap_or([0; 4]), s.weights.get(v).copied().unwrap_or([0.0; 4]));
        (0..4).filter(move |k| w[*k] > 0.0 && (j[*k] as usize) < limit).map(move |k| (j[k] as usize, w[k]))
    })
}

pub fn lbs_with_morphs(doc: &Document, locals: &[Mat4], weights: &[Vec<f32>]) -> Vec<Vec<[f32; 3]>> {
    let skel = Skel::new(doc);
    let skin = skel.as_ref().map(|s| s.skin(locals));
    doc.meshes
        .iter()
        .enumerate()
        .map(|(mi, mesh)| {
            let base = morphed(mesh, weights.get(mi).map_or(&[][..], |w| w.as_slice()));
            let Some(skin) = skin.as_ref().filter(|_| mesh.skinned()) else { return base.iter().map(|p| p.to_array()).collect() };
            base.iter()
                .enumerate()
                .map(|(v, p)| {
                    let mut acc = Vec3::ZERO;
                    let mut total = 0.0;
                    for (j, w) in influences(mesh, v, skin.len()) {
                        acc += skin[j].transform_point3(*p) * w;
                        total += w;
                    }
                    if total <= 1e-9 {
                        p.to_array()
                    } else {
                        acc.to_array()
                    }
                })
                .collect()
        })
        .collect()
}

pub fn lbs(doc: &Document, locals: &[Mat4]) -> Vec<Vec<[f32; 3]>> {
    lbs_with_morphs(doc, locals, &[])
}

fn dual(m: &Mat4) -> (Quat, Quat) {
    let q = rot_of(m);
    let t = m.w_axis.truncate();
    let qe = Quat::from_xyzw(t.x, t.y, t.z, 0.0) * q * 0.5;
    (q, qe)
}

pub fn dqs_with_morphs(doc: &Document, locals: &[Mat4], weights: &[Vec<f32>]) -> Vec<Vec<[f32; 3]>> {
    let skel = Skel::new(doc);
    let skin = skel.as_ref().map(|s| s.skin(locals));
    let duals: Option<Vec<(Quat, Quat)>> = skin.as_ref().map(|s| s.iter().map(dual).collect());
    doc.meshes
        .iter()
        .enumerate()
        .map(|(mi, mesh)| {
            let base = morphed(mesh, weights.get(mi).map_or(&[][..], |w| w.as_slice()));
            let (Some(skin), Some(duals)) = (skin.as_ref().filter(|_| mesh.skinned()), duals.as_ref()) else { return base.iter().map(|p| p.to_array()).collect() };
            base.iter()
                .enumerate()
                .map(|(v, p)| {
                    let inf: Vec<(usize, f32)> = influences(mesh, v, skin.len()).collect();
                    let Some(lead) = inf.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)) else { return p.to_array() };
                    let pivot = duals[lead.0].0;
                    let (mut r, mut d) = (Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(0.0, 0.0, 0.0, 0.0));
                    for (j, w) in inf {
                        let (qr, qd) = duals[j];
                        let sign = if pivot.dot(qr) < 0.0 { -w } else { w };
                        r += qr * sign;
                        d += qd * sign;
                    }
                    let n = r.length();
                    if n < 1e-9 {
                        return p.to_array();
                    }
                    let (r, d) = (r * (1.0 / n), d * (1.0 / n));
                    let t = d * r.conjugate() * 2.0;
                    (r * *p + Vec3::new(t.x, t.y, t.z)).to_array()
                })
                .collect()
        })
        .collect()
}

pub fn dqs(doc: &Document, locals: &[Mat4]) -> Vec<Vec<[f32; 3]>> {
    dqs_with_morphs(doc, locals, &[])
}

pub struct Topo {
    pub rep: Vec<usize>,
    pub adj: Vec<Vec<usize>>,
    pub tris: Vec<[usize; 3]>,
}

pub fn topo(mesh: &Mesh) -> Topo {
    let n = mesh.positions.len();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in &mesh.positions {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let q = ((hi - lo).length() * 1e-5).max(1e-9);
    let mut seen: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut rep = vec![0usize; n];
    for (i, p) in mesh.positions.iter().enumerate() {
        let key = ((p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64);
        rep[i] = *seen.entry(key).or_insert(i);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut tris = Vec::with_capacity(mesh.indices.len() / 3);
    for t in mesh.indices.as_chunks::<3>().0 {
        let r = [rep[t[0] as usize], rep[t[1] as usize], rep[t[2] as usize]];
        tris.push(r);
        for k in 0..3 {
            let (a, b) = (r[k], r[(k + 1) % 3]);
            if a != b {
                adj[a].push(b);
                adj[b].push(a);
            }
        }
    }
    for a in adj.iter_mut() {
        a.sort_unstable();
        a.dedup();
    }
    Topo { rep, adj, tris }
}

fn smooth(t: &Topo, p: &[Vec3], iterations: usize) -> Vec<Vec3> {
    let mut cur: Vec<Vec3> = t.rep.iter().map(|r| p[*r]).collect();
    let mut next = cur.clone();
    for _ in 0..iterations {
        for (i, nb) in t.adj.iter().enumerate() {
            if nb.is_empty() {
                continue;
            }
            let mean = nb.iter().map(|k| cur[*k]).sum::<Vec3>() / nb.len() as f32;
            next[i] = cur[i] * 0.5 + mean * 0.5;
        }
        std::mem::swap(&mut cur, &mut next);
    }
    cur
}

fn frames(t: &Topo, s: &[Vec3]) -> Vec<[Vec3; 3]> {
    let mut nrm = vec![Vec3::ZERO; s.len()];
    for tri in &t.tris {
        let n = (s[tri[1]] - s[tri[0]]).cross(s[tri[2]] - s[tri[0]]);
        for k in tri {
            nrm[*k] += n;
        }
    }
    (0..s.len())
        .map(|i| {
            let n = nrm[i].try_normalize().unwrap_or(Vec3::Y);
            let e = t.adj[i].first().map_or(Vec3::X, |k| s[*k] - s[i]);
            let tan = (e - n * n.dot(e)).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
            [tan, n.cross(tan), n]
        })
        .collect()
}

pub fn delta_mush(doc: &Document, posed: &[Vec<[f32; 3]>], iterations: usize) -> Vec<Vec<[f32; 3]>> {
    doc.meshes
        .iter()
        .enumerate()
        .map(|(mi, mesh)| {
            let Some(pose) = posed.get(mi).filter(|p| p.len() == mesh.positions.len()) else { return Vec::new() };
            if !mesh.skinned() || iterations == 0 {
                return pose.clone();
            }
            let t = topo(mesh);
            let rest: Vec<Vec3> = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
            let sr = smooth(&t, &rest, iterations);
            let fr = frames(&t, &sr);
            let cur: Vec<Vec3> = pose.iter().map(|p| Vec3::from(*p)).collect();
            let sp = smooth(&t, &cur, iterations);
            let fp = frames(&t, &sp);
            (0..rest.len())
                .map(|i| {
                    let r = t.rep[i];
                    let d = rest[i] - sr[r];
                    let (a, b) = (&fr[r], &fp[r]);
                    let local = Vec3::new(d.dot(a[0]), d.dot(a[1]), d.dot(a[2]));
                    (sp[r] + b[0] * local.x + b[1] * local.y + b[2] * local.z).to_array()
                })
                .collect()
        })
        .collect()
}
