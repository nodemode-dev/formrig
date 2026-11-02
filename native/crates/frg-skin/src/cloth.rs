use std::collections::{HashMap, VecDeque};

use glam::Vec3;

use crate::comp::Comp;
use crate::surf::{cg, laplacian};
use crate::voxel::Sparse;

pub struct BodyMesh {
    pub pos: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    pub weights: Vec<Sparse>,
}

pub struct BodyIndex<'a> {
    body: &'a BodyMesh,
    cell: f32,
    grid: HashMap<[i32; 3], Vec<u32>>,
    normals: Vec<Vec3>,
}

fn key(p: Vec3, cell: f32) -> [i32; 3] {
    [(p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32]
}

pub fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, [f32; 3]) {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

impl<'a> BodyIndex<'a> {
    pub fn new(body: &'a BodyMesh, cell: f32) -> BodyIndex<'a> {
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        let mut normals = Vec::with_capacity(body.tris.len());
        for (ti, t) in body.tris.iter().enumerate() {
            let p = [body.pos[t[0] as usize], body.pos[t[1] as usize], body.pos[t[2] as usize]];
            normals.push((p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero());
            let lo = p[0].min(p[1]).min(p[2]);
            let hi = p[0].max(p[1]).max(p[2]);
            let (k0, k1) = (key(lo, cell), key(hi, cell));
            for x in k0[0]..=k1[0] {
                for y in k0[1]..=k1[1] {
                    for z in k0[2]..=k1[2] {
                        grid.entry([x, y, z]).or_default().push(ti as u32);
                    }
                }
            }
        }
        BodyIndex { body, cell, grid, normals }
    }

    pub fn query(&self, p: Vec3, normal: Vec3, radius: f32, cos_limit: f32, signed: bool) -> Option<Sparse> {
        let k = key(p, self.cell);
        let reach = (radius / self.cell).ceil() as i32;
        let mut best: Option<(f32, usize, [f32; 3])> = None;
        for x in k[0] - reach..=k[0] + reach {
            for y in k[1] - reach..=k[1] + reach {
                for z in k[2] - reach..=k[2] + reach {
                    let Some(list) = self.grid.get(&[x, y, z]) else { continue };
                    for ti in list {
                        let t = self.body.tris[*ti as usize];
                        let (q, bary) = closest_on_triangle(p, self.body.pos[t[0] as usize], self.body.pos[t[1] as usize], self.body.pos[t[2] as usize]);
                        let d = (q - p).length();
                        if d > radius || best.is_some_and(|b| b.0 <= d) {
                            continue;
                        }
                        let dot = self.normals[*ti as usize].dot(normal);
                        let ok = if normal == Vec3::ZERO { true } else if signed { dot >= cos_limit } else { dot.abs() >= cos_limit };
                        if ok {
                            best = Some((d, *ti as usize, bary));
                        }
                    }
                }
            }
        }
        let (_, ti, bary) = best?;
        let t = self.body.tris[ti];
        let mut acc: Sparse = Vec::new();
        for c in 0..3 {
            for (j, w) in &self.body.weights[t[c] as usize] {
                match acc.iter_mut().find(|e| e.0 == *j) {
                    Some(e) => e.1 += bary[c] * w,
                    None => acc.push((*j, bary[c] * w)),
                }
            }
        }
        Some(acc)
    }
}

pub struct ClothOut {
    pub weights: Vec<Sparse>,
    pub transferred: usize,
    pub inpainted: usize,
    pub fallback: usize,
}

pub fn transfer(c: &Comp, index: &BodyIndex, radius: f32, fallback: impl Fn(Vec3) -> u16) -> ClothOut {
    let n = c.pos.len();
    let cos = 35f32.to_radians().cos();
    let run = |signed: bool| -> Vec<Option<Sparse>> { (0..n).map(|i| index.query(c.pos[i], c.nrm[i], radius, cos, signed)).collect() };
    let mut got = run(true);
    if got.iter().filter(|g| g.is_some()).count() * 10 < n {
        got = run(false);
    }
    let transferred = got.iter().filter(|g| g.is_some()).count();
    let mut reach = vec![false; n];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for i in 0..n {
        if got[i].is_some() {
            reach[i] = true;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for q in c.adj.of(i) {
            if !reach[*q as usize] {
                reach[*q as usize] = true;
                queue.push_back(*q as usize);
            }
        }
    }
    let mut out: Vec<Sparse> = vec![Vec::new(); n];
    let mut fallback_count = 0;
    for i in 0..n {
        if let Some(w) = got[i].take() {
            out[i] = w;
        } else if !reach[i] {
            out[i] = vec![(fallback(c.pos[i]), 1.0)];
            fallback_count += 1;
        }
    }
    let free: Vec<bool> = (0..n).map(|i| out[i].is_empty()).collect();
    let inpainted = free.iter().filter(|f| **f).count();
    if inpainted > 0 {
        let lap = laplacian(c);
        let zero = vec![0f32; n];
        let mut joints: Vec<u16> = out.iter().flat_map(|s| s.iter().filter(|e| e.1 > 1e-4).map(|e| e.0)).collect();
        joints.sort_unstable();
        joints.dedup();
        let mut result: Vec<Sparse> = vec![Vec::new(); n];
        for j in joints {
            let value = |i: usize| out[i].iter().find(|e| e.0 == j).map_or(0.0, |e| e.1);
            let known: Vec<f32> = (0..n).map(|i| if free[i] { 0.0 } else { value(i) }).collect();
            let mut kb = vec![0f32; n];
            lap.mul(&known, &mut kb, &zero);
            let b: Vec<f32> = (0..n).map(|i| if free[i] { -kb[i] } else { 0.0 }).collect();
            let mut x = vec![0f32; n];
            for i in 0..n {
                if free[i] {
                    let nb = c.adj.of(i);
                    let mut s = 0.0;
                    let mut cnt = 0;
                    for q in nb {
                        if !free[*q as usize] {
                            s += known[*q as usize];
                            cnt += 1;
                        }
                    }
                    x[i] = if cnt > 0 { s / cnt as f32 } else { 0.0 };
                }
            }
            cg(&lap, &zero, &b, &mut x, Some(&free), 400, 1e-4);
            for i in 0..n {
                if free[i] && x[i] > 1e-5 {
                    result[i].push((j, x[i]));
                }
            }
        }
        for i in 0..n {
            if free[i] {
                out[i] = std::mem::take(&mut result[i]);
                if out[i].is_empty() {
                    out[i] = vec![(fallback(c.pos[i]), 1.0)];
                    fallback_count += 1;
                }
            }
        }
    }
    ClothOut { weights: out, transferred, inpainted, fallback: fallback_count }
}
