use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use crate::map::{eye_centres, table};
use crate::scene::{Role, Scene};

const MIN_FACING: f32 = 0.15;
const DEFAULT_EYE_RADIUS: f32 = 0.0125;
const HEAD_HEIGHT: f32 = 0.23;

#[derive(Debug, Clone)]
pub struct ViewIn {
    pub view: Mat4,
    pub proj: Mat4,
    pub points: BTreeMap<usize, [f32; 2]>,
}

#[derive(Debug, Clone)]
pub struct Fused {
    pub name: &'static str,
    pub p: [f32; 3],
    pub confidence: f32,
    pub views: usize,
    pub spread: f32,
}

struct Hit {
    p: Vec3,
    n: Vec3,
    role: Role,
    tag: u16,
}

fn ray(view: &ViewIn, uv: [f32; 2]) -> Option<(Vec3, Vec3)> {
    let inv = (view.proj * view.view).inverse();
    if !inv.is_finite() {
        return None;
    }
    let (x, y) = (uv[0] * 2.0 - 1.0, 1.0 - uv[1] * 2.0);
    let near = inv * glam::Vec4::new(x, y, -1.0, 1.0);
    let far = inv * glam::Vec4::new(x, y, 1.0, 1.0);
    if near.w.abs() < 1e-12 || far.w.abs() < 1e-12 {
        return None;
    }
    let (a, b) = (near.truncate() / near.w, far.truncate() / far.w);
    let origin = view.view.inverse().w_axis.truncate();
    Some((origin, (b - a).normalize_or_zero()))
}

fn cast(scene: &Scene, origin: Vec3, dir: Vec3) -> Option<Hit> {
    let mut best: Option<(f32, usize, f32, f32)> = None;
    for (i, tri) in scene.tris.iter().enumerate() {
        if !matches!(tri.role, Role::Skin | Role::Eye) {
            continue;
        }
        let e1 = tri.p[1] - tri.p[0];
        let e2 = tri.p[2] - tri.p[0];
        let h = dir.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            continue;
        }
        let f = 1.0 / det;
        let s = origin - tri.p[0];
        let u = f * s.dot(h);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = f * dir.dot(q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = f * e2.dot(q);
        if t > 1e-6 && best.is_none_or(|b| t < b.0) {
            best = Some((t, i, u, v));
        }
    }
    let (t, i, u, v) = best?;
    let tri = &scene.tris[i];
    let geo = (tri.p[1] - tri.p[0]).cross(tri.p[2] - tri.p[0]).normalize_or_zero();
    if geo.dot(dir).abs() < MIN_FACING {
        return None;
    }
    let mut n = (tri.n[0] * (1.0 - u - v) + tri.n[1] * u + tri.n[2] * v).normalize_or_zero();
    if n.dot(dir) > 0.0 {
        n = -n;
    }
    Some(Hit { p: origin + dir * t, n, role: tri.role, tag: tri.tag })
}

fn median(values: &mut [f32]) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}

fn robust(pts: &[Vec3], tol: f32) -> (Vec3, usize, f32) {
    let axis = |k: usize| median(&mut pts.iter().map(|p| p[k]).collect::<Vec<_>>());
    let m = Vec3::new(axis(0), axis(1), axis(2));
    let mut dist: Vec<f32> = pts.iter().map(|p| (*p - m).length()).collect();
    let cut = (2.5 * median(&mut dist)).max(tol);
    let inside: Vec<Vec3> = pts.iter().copied().filter(|p| (*p - m).length() <= cut).collect();
    if inside.is_empty() {
        return (m, 0, 0.0);
    }
    let mean = inside.iter().copied().sum::<Vec3>() / inside.len() as f32;
    let rms = (inside.iter().map(|p| (*p - mean).length_squared()).sum::<f32>() / inside.len() as f32).sqrt();
    (mean, inside.len(), rms)
}

fn finish(name: &'static str, pts: &[Vec3], total: usize, scene: &Scene, weight: f32) -> Option<Fused> {
    if pts.is_empty() {
        return None;
    }
    let (p, support, rms) = robust(pts, 0.02 * scene.height);
    let support_part = support as f32 / total.max(1) as f32;
    let quality = 1.0 - (rms / (0.03 * scene.height)).min(1.0);
    let alone = if total < 2 { 0.5 } else { 1.0 };
    Some(Fused { name, p: p.to_array(), confidence: (support_part * quality * weight * alone).clamp(0.0, 1.0), views: support, spread: rms })
}

pub fn fuse(scene: &Scene, views: &[ViewIn]) -> Vec<Fused> {
    let mut out = Vec::new();
    for target in table() {
        let mut pts = Vec::new();
        for view in views {
            let mut hits = Vec::new();
            for index in target.indices {
                let Some(uv) = view.points.get(index) else { break };
                let Some((origin, dir)) = ray(view, *uv) else { break };
                let Some(hit) = cast(scene, origin, dir) else { break };
                hits.push(hit.p);
            }
            if hits.len() == target.indices.len() {
                pts.push(hits.iter().copied().sum::<Vec3>() / hits.len() as f32);
            }
        }
        out.extend(finish(target.name, &pts, views.len(), scene, target.weight));
    }
    let default_radius = DEFAULT_EYE_RADIUS * scene.height / HEAD_HEIGHT;
    for (name, index) in eye_centres() {
        let mut pts = Vec::new();
        for view in views {
            let Some(uv) = view.points.get(index) else { continue };
            let Some((origin, dir)) = ray(view, *uv) else { continue };
            let Some(hit) = cast(scene, origin, dir) else { continue };
            let centre = match (hit.role, scene.eyes.get(hit.tag as usize)) {
                (Role::Eye, Some(eye)) => eye.centre,
                _ => hit.p - hit.n * default_radius,
            };
            pts.push(centre);
        }
        out.extend(finish(name, &pts, views.len(), scene, 1.0));
    }
    out
}
