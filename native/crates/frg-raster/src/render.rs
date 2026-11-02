use glam::Vec3;

use crate::camera::Camera;
use crate::scene::{Role, Scene};

const SUPER: usize = 2;
const BACKGROUND: [f32; 3] = [0.70, 0.72, 0.75];
const SKIN: [f32; 3] = [0.86, 0.66, 0.55];
const BROW: [f32; 3] = [0.22, 0.15, 0.11];
const MOUTH: [f32; 3] = [0.86, 0.78, 0.74];
const SCLERA: [f32; 3] = [0.94, 0.93, 0.91];
const IRIS: [f32; 3] = [0.30, 0.19, 0.10];
const PUPIL: [f32; 3] = [0.03, 0.03, 0.03];

pub fn render(scene: &Scene, camera: &Camera) -> Vec<u8> {
    let size = camera.width as usize * SUPER;
    let rows = camera.height as usize * SUPER;
    let mut colour = vec![BACKGROUND; size * rows];
    let mut depth = vec![f32::INFINITY; size * rows];
    let vp = camera.proj * camera.view;
    let inv = camera.view.inverse();
    let right = inv.x_axis.truncate();
    let up = inv.y_axis.truncate();
    let back = inv.z_axis.truncate();
    let key = (back * 0.8 + up * 0.5 + right * 0.3).normalize();
    for tri in &scene.tris {
        let mut sx = [0.0f32; 3];
        let mut sy = [0.0f32; 3];
        let mut sz = [0.0f32; 3];
        let mut iw = [0.0f32; 3];
        let mut ok = true;
        for k in 0..3 {
            let c = vp * tri.p[k].extend(1.0);
            if c.w <= 1e-5 {
                ok = false;
                break;
            }
            let (x, y, z) = (c.x / c.w, c.y / c.w, c.z / c.w);
            sx[k] = (x * 0.5 + 0.5) * size as f32;
            sy[k] = (0.5 - y * 0.5) * rows as f32;
            sz[k] = z;
            iw[k] = 1.0 / c.w;
        }
        if !ok {
            continue;
        }
        let area = (sx[1] - sx[0]) * (sy[2] - sy[0]) - (sx[2] - sx[0]) * (sy[1] - sy[0]);
        if area.abs() < 1e-8 {
            continue;
        }
        let x0 = sx.iter().copied().fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
        let x1 = (sx.iter().copied().fold(f32::NEG_INFINITY, f32::max).ceil().max(0.0) as usize).min(size - 1);
        let y0 = sy.iter().copied().fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
        let y1 = (sy.iter().copied().fold(f32::NEG_INFINITY, f32::max).ceil().max(0.0) as usize).min(rows - 1);
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let w0 = ((sx[1] - fx) * (sy[2] - fy) - (sx[2] - fx) * (sy[1] - fy)) / area;
                let w1 = ((sx[2] - fx) * (sy[0] - fy) - (sx[0] - fx) * (sy[2] - fy)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * sz[0] + w1 * sz[1] + w2 * sz[2];
                let at = py * size + px;
                if z >= depth[at] || !(-1.0..=1.0).contains(&z) {
                    continue;
                }
                let (p0, p1, p2) = (w0 * iw[0], w1 * iw[1], w2 * iw[2]);
                let norm = 1.0 / (p0 + p1 + p2);
                let (b0, b1, b2) = (p0 * norm, p1 * norm, p2 * norm);
                let world = tri.p[0] * b0 + tri.p[1] * b1 + tri.p[2] * b2;
                let mut n = (tri.n[0] * b0 + tri.n[1] * b1 + tri.n[2] * b2).normalize_or_zero();
                let to_eye = (camera.eye - world).normalize_or_zero();
                if n.dot(to_eye) < 0.0 {
                    n = -n;
                }
                let light = (0.30 + 0.45 * n.dot(key).max(0.0) + 0.30 * n.dot(to_eye).max(0.0)).min(1.0);
                let base = match tri.role {
                    Role::Skin => SKIN,
                    Role::Brow => BROW,
                    Role::Mouth => MOUTH,
                    Role::Eye => eye_colour(scene, tri.tag as usize, world),
                };
                depth[at] = z;
                colour[at] = [base[0] * light, base[1] * light, base[2] * light];
            }
        }
    }
    let mut out = Vec::with_capacity(camera.width as usize * camera.height as usize * 3);
    for y in 0..camera.height as usize {
        for x in 0..camera.width as usize {
            let mut acc = [0.0f32; 3];
            for sy in 0..SUPER {
                for sx in 0..SUPER {
                    let c = colour[(y * SUPER + sy) * size + x * SUPER + sx];
                    acc[0] += c[0];
                    acc[1] += c[1];
                    acc[2] += c[2];
                }
            }
            let k = 255.0 / (SUPER * SUPER) as f32;
            out.extend(acc.iter().map(|v| (v * k).round().clamp(0.0, 255.0) as u8));
        }
    }
    out
}

fn eye_colour(scene: &Scene, tag: usize, world: Vec3) -> [f32; 3] {
    let Some(eye) = scene.eyes.get(tag) else { return SCLERA };
    let facing = (world - eye.centre).normalize_or_zero().dot(scene.forward);
    if facing > 0.965 {
        PUPIL
    } else if facing > 0.87 {
        IRIS
    } else {
        SCLERA
    }
}
