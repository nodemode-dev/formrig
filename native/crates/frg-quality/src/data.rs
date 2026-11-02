use std::collections::HashMap;

use frg_core::Document;
use glam::{Mat4, Quat, Vec3};

use crate::roles::{mirror_map, role, Kind, Limb, Role};

pub struct Rig {
    pub names: Vec<String>,
    pub parent: Vec<Option<usize>>,
    pub bind: Vec<Mat4>,
    pub ibm: Vec<Mat4>,
    pub local: Vec<Mat4>,
    pub order: Vec<usize>,
    pub roles: Vec<Role>,
    pub limbs: Vec<Limb>,
    pub mirror: Vec<Option<usize>>,
    lookup: HashMap<(Kind, i8), usize>,
    drive: Option<Document>,
}

impl Rig {
    pub fn new(doc: &Document) -> Option<Rig> {
        let sk = doc.skeleton.as_ref()?;
        let n = sk.joints.len();
        if n == 0 {
            return None;
        }
        let ibm: Vec<Mat4> = sk.joints.iter().map(|j| Mat4::from_cols_array(&j.inverse_bind)).collect();
        let bind: Vec<Mat4> = ibm.iter().map(|m| m.inverse()).collect();
        let parent: Vec<Option<usize>> = sk.joints.iter().map(|j| j.parent.filter(|p| *p < n)).collect();
        let local: Vec<Mat4> = (0..n).map(|j| parent[j].map_or(bind[j], |p| bind[p].inverse() * bind[j])).collect();
        let mut depth = vec![0usize; n];
        for j in 0..n {
            let mut d = 0;
            let mut at = parent[j];
            while let Some(p) = at {
                d += 1;
                if d > n {
                    break;
                }
                at = parent[p];
            }
            depth[j] = d;
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|j| depth[*j]);
        let names: Vec<String> = sk.joints.iter().map(|j| j.name.clone()).collect();
        let mut roles: Vec<Role> = names.iter().map(|n| role(n)).collect();
        for j in 0..n {
            let (base, tag) = if let Some(b) = names[j].strip_suffix("_vol") {
                (b, "vol".to_string())
            } else if let Some(at) = names[j].rfind("_twist_") {
                (&names[j][..at], format!("tw{}", &names[j][at + 7..]))
            } else {
                continue;
            };
            let up = role(base);
            roles[j] = Role { kind: up.kind, side: up.side, finger: up.finger, key: format!("{}{}", up.key, tag) };
        }
        let limbs = roles.iter().map(|r| r.limb()).collect();
        let mirror = mirror_map(&roles);
        let mut lookup = HashMap::new();
        for (i, r) in roles.iter().enumerate() {
            if r.kind != Kind::Other && r.kind != Kind::Finger {
                lookup.entry((r.kind, r.side)).or_insert(i);
            }
        }
        let driven = doc.ext.get("drive").and_then(|d| d.get("drivers")).and_then(|d| d.as_array()).is_some_and(|d| !d.is_empty());
        let stubs = doc.meshes.iter().map(|m| frg_core::Mesh { morphs: m.morphs.iter().map(|x| frg_core::Morph { name: x.name.clone(), ..Default::default() }).collect(), morph_weights: m.morph_weights.clone(), ..Default::default() }).collect();
        let drive = driven.then(|| Document { nodes: doc.nodes.clone(), skeleton: doc.skeleton.clone(), ext: doc.ext.clone(), meshes: stubs, ..Document::default() });
        Some(Rig { names, parent, bind, ibm, local, order, roles, limbs, mirror, lookup, drive })
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn pos(&self, j: usize) -> Vec3 {
        self.bind[j].w_axis.truncate()
    }

    pub fn find(&self, kind: Kind, side: i8) -> Option<usize> {
        self.lookup.get(&(kind, side)).copied()
    }

    pub fn all(&self, kind: Kind) -> Vec<usize> {
        (0..self.len()).filter(|j| self.roles[*j].kind == kind).collect()
    }

    pub fn finger(&self, side: i8, finger: u8) -> Option<usize> {
        (0..self.len()).find(|j| self.roles[*j].kind == Kind::Finger && self.roles[*j].side == side && self.roles[*j].finger == finger)
    }

    pub fn hop(&self, a: usize, b: usize) -> usize {
        let mut up: HashMap<usize, usize> = HashMap::new();
        let mut at = Some(a);
        let mut d = 0;
        while let Some(x) = at {
            up.insert(x, d);
            d += 1;
            if d > self.len() {
                break;
            }
            at = self.parent[x];
        }
        let mut at = Some(b);
        let mut e = 0;
        while let Some(x) = at {
            if let Some(da) = up.get(&x) {
                return da + e;
            }
            e += 1;
            if e > self.len() {
                break;
            }
            at = self.parent[x];
        }
        usize::MAX / 2
    }

    pub fn pose(&self, rots: &[(usize, Quat)]) -> Vec<Mat4> {
        self.pose_morph(rots).0
    }

    pub fn pose_morph(&self, rots: &[(usize, Quat)]) -> (Vec<Mat4>, Vec<Vec<f32>>) {
        let n = self.len();
        let mut weights: Vec<Vec<f32>> = Vec::new();
        let mut delta: Vec<Option<Quat>> = vec![None; n];
        for (j, q) in rots {
            if *j < n {
                delta[*j] = Some(*q);
            }
        }
        let mut world = vec![Mat4::IDENTITY; n];
        let mut posed = self.local.clone();
        for &j in &self.order {
            let base = self.parent[j].map_or(self.local[j], |p| world[p] * self.local[j]);
            world[j] = match delta[j] {
                Some(rw) => {
                    let rot = base.to_scale_rotation_translation().1;
                    let turn = Mat4::from_quat(rot.inverse() * rw * rot);
                    posed[j] = self.local[j] * turn;
                    base * turn
                }
                None => base,
            };
        }
        if let Some(doc) = &self.drive {
            weights = frg_drive::apply(doc, &mut posed);
            for &j in &self.order {
                world[j] = self.parent[j].map_or(posed[j], |p| world[p] * posed[j]);
            }
        }
        ((0..n).map(|j| world[j] * self.ibm[j]).collect(), weights)
    }

    pub fn posed_pos(&self, skin: &[Mat4], j: usize) -> Vec3 {
        skin[j].transform_point3(self.pos(j))
    }
}

pub struct MeshData<'a> {
    pub index: usize,
    pub pos: &'a [[f32; 3]],
    pub morphs: &'a [frg_core::Morph],
    pub tris: &'a [u32],
    pub j: Vec<[u16; 8]>,
    pub w: Vec<[f32; 8]>,
    pub dom: Vec<u16>,
    pub total: Vec<f32>,
    pub peak: Vec<f32>,
    pub edges: Vec<(u32, u32)>,
    pub comp: Vec<u32>,
}

pub struct Comp {
    pub mesh: usize,
    pub vertices: usize,
}

pub fn gather<'a>(doc: &'a Document, joints: usize) -> (Vec<MeshData<'a>>, Vec<Comp>, usize) {
    let mut out = Vec::new();
    let mut comps = Vec::new();
    let mut statics = 0;
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        if !mesh.skinned() {
            statics += 1;
            continue;
        }
        let n = mesh.positions.len();
        let mut j = vec![[0u16; 8]; n];
        let mut w = vec![[0f32; 8]; n];
        for (s, set) in mesh.skin.iter().take(2).enumerate() {
            for v in 0..n {
                for k in 0..4 {
                    j[v][s * 4 + k] = set.joints[v][k];
                    let x = set.weights[v][k];
                    w[v][s * 4 + k] = if x.is_finite() && x > 0.0 { x } else { 0.0 };
                }
            }
        }
        let mut dom = vec![0u16; n];
        let mut total = vec![0f32; n];
        let mut peak = vec![0f32; n];
        for v in 0..n {
            let mut best = (0u16, 0f32);
            for a in 0..8 {
                if w[v][a] <= 0.0 {
                    continue;
                }
                let ja = j[v][a];
                let mut sum = 0.0;
                for b in 0..8 {
                    if j[v][b] == ja {
                        sum += w[v][b];
                    }
                }
                if sum > best.1 && (ja as usize) < joints {
                    best = (ja, sum);
                }
                total[v] += w[v][a];
            }
            dom[v] = best.0;
            peak[v] = best.1;
        }
        let mut keys: Vec<u64> = Vec::with_capacity(mesh.indices.len());
        for t in mesh.indices.as_chunks::<3>().0 {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if a != b {
                    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                    keys.push(((lo as u64) << 32) | hi as u64);
                }
            }
        }
        keys.sort_unstable();
        keys.dedup();
        let edges: Vec<(u32, u32)> = keys.into_iter().map(|k| ((k >> 32) as u32, k as u32)).collect();
        let base = comps.len() as u32;
        let (comp, count) = components(&mesh.positions, &mesh.indices);
        let mut sizes = vec![0usize; count];
        for c in &comp {
            sizes[*c as usize] += 1;
        }
        for s in sizes {
            comps.push(Comp { mesh: out.len(), vertices: s });
        }
        let comp = comp.into_iter().map(|c| c + base).collect();
        out.push(MeshData { index: mi, pos: &mesh.positions, morphs: &mesh.morphs, tris: &mesh.indices, j, w, dom, total, peak, edges, comp });
    }
    (out, comps, statics)
}

fn find(p: &mut [u32], mut x: u32) -> u32 {
    while p[x as usize] != x {
        p[x as usize] = p[p[x as usize] as usize];
        x = p[x as usize];
    }
    x
}

fn components(pos: &[[f32; 3]], indices: &[u32]) -> (Vec<u32>, usize) {
    let n = pos.len();
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for p in pos {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let q = ((hi - lo).length() * 1e-5).max(1e-9);
    let mut weld: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut parent: Vec<u32> = (0..n as u32).collect();
    for (v, p) in pos.iter().enumerate() {
        let key = ((p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64);
        match weld.get(&key) {
            Some(first) => {
                let (a, b) = (find(&mut parent, *first), find(&mut parent, v as u32));
                parent[b as usize] = a;
            }
            None => {
                weld.insert(key, v as u32);
            }
        }
    }
    for t in indices.as_chunks::<3>().0 {
        for k in 1..3 {
            let (a, b) = (find(&mut parent, t[0]), find(&mut parent, t[k]));
            if a != b {
                parent[b as usize] = a;
            }
        }
    }
    let mut ids: HashMap<u32, u32> = HashMap::new();
    let mut out = vec![0u32; n];
    for (v, slot) in out.iter_mut().enumerate() {
        let r = find(&mut parent, v as u32);
        let next = ids.len() as u32;
        *slot = *ids.entry(r).or_insert(next);
    }
    (out, ids.len())
}

pub fn lbs(md: &MeshData, skin: &[Mat4]) -> Vec<Vec3> {
    lbs_w(md, skin, &[])
}

pub fn lbs_w(md: &MeshData, skin: &[Mat4], weights: &[f32]) -> Vec<Vec3> {
    let n = md.pos.len();
    let mut out = Vec::with_capacity(n);
    for v in 0..n {
        let mut p = Vec3::from(md.pos[v]);
        for (k, m) in md.morphs.iter().enumerate() {
            let x = weights.get(k).copied().unwrap_or(0.0);
            if x != 0.0 {
                p += Vec3::from(m.positions[v]) * x;
            }
        }
        let mut acc = Vec3::ZERO;
        let mut used = 0.0;
        for a in 0..8 {
            let w = md.w[v][a];
            if w > 0.0 {
                if let Some(m) = skin.get(md.j[v][a] as usize) {
                    acc += m.transform_point3(p) * w;
                    used += w;
                }
            }
        }
        out.push(if used > 1e-6 { acc / used } else { p });
    }
    out
}

pub struct Frame {
    pub lat: Vec3,
    pub fwd: Vec3,
    pub centre: Vec3,
}

pub fn frame(rig: &Rig) -> Option<Frame> {
    let pairs = [(Kind::UpperArm, 1.0), (Kind::UpperLeg, 1.0), (Kind::Hand, 0.5), (Kind::Foot, 0.5)];
    let mut lat = Vec3::ZERO;
    let mut centre = Vec3::ZERO;
    let mut count = 0.0;
    for (kind, weight) in pairs {
        if let (Some(l), Some(r)) = (rig.find(kind, 1), rig.find(kind, -1)) {
            let d = rig.pos(l) - rig.pos(r);
            lat += Vec3::new(d.x, 0.0, d.z) * weight;
            centre += (rig.pos(l) + rig.pos(r)) * 0.5 * weight;
            count += weight;
        }
    }
    let lat = lat.try_normalize()?;
    Some(Frame { lat, fwd: lat.cross(Vec3::Y), centre: centre / count })
}
