use frg_core::{Document, Mesh};
use glam::{Mat4, Quat, Vec3};

use crate::skel::{rot_of, Skel};
use crate::skin::{delta_mush, dqs_with_morphs, influences, lbs, lbs_with_morphs, topo, Topo};

pub struct Pack {
    pub welds: usize,
    pub rep: Vec<u32>,
    pub nbr_off: Vec<u32>,
    pub nbr: Vec<u32>,
    pub tri_off: Vec<u32>,
    pub tri: Vec<u32>,
    pub smoothed: Vec<f32>,
    pub delta: Vec<f32>,
    pub normal: Vec<f32>,
}

pub struct Evaluated {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub engine_diff: Option<f32>,
}

fn smooth(t: &Topo, p: &[Vec3], iterations: usize, step: f32) -> Vec<Vec3> {
    let mut cur: Vec<Vec3> = t.rep.iter().map(|r| p[*r]).collect();
    let mut next = cur.clone();
    for _ in 0..iterations {
        for (i, nb) in t.adj.iter().enumerate() {
            if nb.is_empty() {
                continue;
            }
            let mean = nb.iter().map(|k| cur[*k]).sum::<Vec3>() / nb.len() as f32;
            next[i] = cur[i] * (1.0 - step) + mean * step;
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

fn rest_normals(mesh: &Mesh) -> Vec<Vec3> {
    if mesh.normals.len() == mesh.positions.len() {
        return mesh.normals.iter().map(|n| Vec3::from(*n)).collect();
    }
    let mut copy = mesh.clone();
    copy.compute_normals();
    copy.normals.iter().map(|n| Vec3::from(*n)).collect()
}

fn local(d: Vec3, f: &[Vec3; 3]) -> Vec3 {
    Vec3::new(d.dot(f[0]), d.dot(f[1]), d.dot(f[2]))
}

fn flat(v: &[Vec3]) -> Vec<f32> {
    v.iter().flat_map(|p| p.to_array()).collect()
}

pub fn pack(mesh: &Mesh, iterations: usize, step: f32) -> Pack {
    let t = topo(mesh);
    let n = mesh.positions.len();
    let rest: Vec<Vec3> = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
    let sr = smooth(&t, &rest, iterations, step);
    let fr = frames(&t, &sr);
    let nrm = rest_normals(mesh);
    let mut nbr_off = Vec::with_capacity(n + 1);
    let mut nbr = Vec::new();
    for a in &t.adj {
        nbr_off.push(nbr.len() as u32);
        nbr.extend(a.iter().map(|k| *k as u32));
    }
    nbr_off.push(nbr.len() as u32);
    let mut per: Vec<Vec<[u32; 3]>> = vec![Vec::new(); n];
    for tri in &t.tris {
        let e = [tri[0] as u32, tri[1] as u32, tri[2] as u32];
        for k in tri {
            per[*k].push(e);
        }
    }
    let mut tri_off = Vec::with_capacity(n + 1);
    let mut tri = Vec::new();
    for list in &per {
        tri_off.push((tri.len() / 3) as u32);
        for e in list {
            tri.extend_from_slice(e);
        }
    }
    tri_off.push((tri.len() / 3) as u32);
    let mut delta = Vec::with_capacity(n * 3);
    let mut normal = Vec::with_capacity(n * 3);
    for i in 0..n {
        let r = t.rep[i];
        delta.extend_from_slice(&local(rest[i] - sr[r], &fr[r]).to_array());
        normal.extend_from_slice(&local(nrm[i], &fr[r]).to_array());
    }
    let smoothed: Vec<Vec3> = (0..n).map(|i| sr[t.rep[i]]).collect();
    Pack {
        welds: t.rep.iter().enumerate().filter(|(i, r)| i == *r).count(),
        rep: t.rep.iter().map(|r| *r as u32).collect(),
        nbr_off,
        nbr,
        tri_off,
        tri,
        smoothed: flat(&smoothed),
        delta,
        normal,
    }
}

fn dual(m: &Mat4) -> (Quat, Quat) {
    let q = rot_of(m);
    let t = m.w_axis.truncate();
    (q, Quat::from_xyzw(t.x, t.y, t.z, 0.0) * q * 0.5)
}

fn lbs_normals(mesh: &Mesh, skin: &[Mat4]) -> Vec<[f32; 3]> {
    let nrm = rest_normals(mesh);
    (0..nrm.len())
        .map(|v| {
            let mut acc = Vec3::ZERO;
            for (j, w) in influences(mesh, v, skin.len()) {
                acc += skin[j].transform_vector3(nrm[v]) * w;
            }
            acc.try_normalize().unwrap_or(nrm[v]).to_array()
        })
        .collect()
}

fn dqs_normals(mesh: &Mesh, skin: &[Mat4]) -> Vec<[f32; 3]> {
    let duals: Vec<(Quat, Quat)> = skin.iter().map(dual).collect();
    let nrm = rest_normals(mesh);
    (0..nrm.len())
        .map(|v| {
            let inf: Vec<(usize, f32)> = influences(mesh, v, skin.len()).collect();
            let Some(lead) = inf.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)) else { return nrm[v].to_array() };
            let pivot = duals[lead.0].0;
            let mut r = Quat::from_xyzw(0.0, 0.0, 0.0, 0.0);
            for (j, w) in inf {
                let qr = duals[j].0;
                r += qr * if pivot.dot(qr) < 0.0 { -w } else { w };
            }
            if r.length() < 1e-9 {
                return nrm[v].to_array();
            }
            (r.normalize() * nrm[v]).to_array()
        })
        .collect()
}

fn mush(mesh: &Mesh, pose: &[[f32; 3]], iterations: usize, step: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let t = topo(mesh);
    let rest: Vec<Vec3> = mesh.positions.iter().map(|p| Vec3::from(*p)).collect();
    let sr = smooth(&t, &rest, iterations, step);
    let fr = frames(&t, &sr);
    let nrm = rest_normals(mesh);
    let cur: Vec<Vec3> = pose.iter().map(|p| Vec3::from(*p)).collect();
    let sp = smooth(&t, &cur, iterations, step);
    let fp = frames(&t, &sp);
    let mut pos = Vec::with_capacity(rest.len());
    let mut out_n = Vec::with_capacity(rest.len());
    for i in 0..rest.len() {
        let r = t.rep[i];
        let d = local(rest[i] - sr[r], &fr[r]);
        let n = local(nrm[i], &fr[r]);
        let b = &fp[r];
        pos.push((sp[r] + b[0] * d.x + b[1] * d.y + b[2] * d.z).to_array());
        out_n.push((b[0] * n.x + b[1] * n.y + b[2] * n.z).to_array());
    }
    (pos, out_n)
}

pub struct Request<'a> {
    pub mesh: usize,
    pub method: &'a str,
    pub iterations: usize,
    pub step: f32,
    pub compare: bool,
}

pub fn evaluate(doc: &Document, locals: &[Mat4], morph: &[f32], req: &Request) -> Result<Evaluated, String> {
    let Request { mesh: mesh_index, method, iterations, step, compare } = *req;
    let mesh = doc.meshes.get(mesh_index).ok_or_else(|| format!("there is no mesh {mesh_index}"))?;
    if !mesh.skinned() {
        return Err(format!("mesh {mesh_index} carries no skin weights"));
    }
    let skel = Skel::new(doc).ok_or("the model has no skeleton")?;
    let skin = skel.skin(locals);
    let mut weights: Vec<Vec<f32>> = vec![Vec::new(); doc.meshes.len()];
    weights[mesh_index] = morph.to_vec();
    match method {
        "lbs" => {
            let positions = lbs_with_morphs(doc, locals, &weights).swap_remove(mesh_index);
            Ok(Evaluated { positions, normals: lbs_normals(mesh, &skin), engine_diff: None })
        }
        "dqs" => {
            let positions = dqs_with_morphs(doc, locals, &weights).swap_remove(mesh_index);
            Ok(Evaluated { positions, normals: dqs_normals(mesh, &skin), engine_diff: None })
        }
        "delta_mush" => {
            let iterations = iterations.max(1);
            let linear = lbs(doc, locals);
            let (positions, normals) = mush(mesh, &linear[mesh_index], iterations, step);
            let engine_diff = (compare && step == 0.5).then(|| {
                let reference = &delta_mush(doc, &linear, iterations)[mesh_index];
                reference.iter().zip(&positions).map(|(a, b)| (Vec3::from(*a) - Vec3::from(*b)).length()).fold(0.0f32, f32::max)
            });
            Ok(Evaluated { positions, normals, engine_diff })
        }
        other => Err(format!("method must be lbs, dqs or delta_mush, got {other}")),
    }
}
