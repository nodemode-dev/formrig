use glam::{Mat4, Vec3, Vec4};
use serde_json::{json, Value};

use crate::scene::Scene;

pub const VIEW_NAMES: [&str; 5] = ["front", "left34", "right34", "up", "down"];
const YAW: [f32; 5] = [0.0, 35.0, -35.0, 0.0, 0.0];
const PITCH: [f32; 5] = [0.0, 0.0, 0.0, 20.0, -20.0];
const FOV_Y_DEG: f32 = 20.0;
const FILL: f32 = 0.72;

#[derive(Debug, Clone)]
pub struct Camera {
    pub name: &'static str,
    pub eye: Vec3,
    pub view: Mat4,
    pub proj: Mat4,
    pub width: u32,
    pub height: u32,
}

impl Camera {
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "width": self.width,
            "height": self.height,
            "eye": self.eye.to_array(),
            "view": self.view.to_cols_array(),
            "proj": self.proj.to_cols_array(),
            "fov_y_deg": FOV_Y_DEG
        })
    }

    pub fn ndc(&self, p: Vec3) -> Option<[f32; 3]> {
        let c = (self.proj * self.view) * p.extend(1.0);
        (c.w > 1e-6).then(|| [c.x / c.w, c.y / c.w, c.z / c.w])
    }
}

fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    let z = (eye - target).normalize_or_zero();
    let x = up.cross(z).normalize_or_zero();
    let y = z.cross(x);
    Mat4::from_cols(
        Vec4::new(x.x, y.x, z.x, 0.0),
        Vec4::new(x.y, y.y, z.y, 0.0),
        Vec4::new(x.z, y.z, z.z, 0.0),
        Vec4::new(-x.dot(eye), -y.dot(eye), -z.dot(eye), 1.0),
    )
}

fn gl_perspective(fov_y: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y * 0.5).tan();
    Mat4::from_cols(
        Vec4::new(f, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, (far + near) / (near - far), -1.0),
        Vec4::new(0.0, 0.0, 2.0 * far * near / (near - far), 0.0),
    )
}

pub fn cameras(scene: &Scene, count: usize, size: u32) -> Vec<Camera> {
    let up = Vec3::Y;
    let front = scene.forward;
    let left = up.cross(front).normalize_or_zero();
    let target = scene.center;
    let fov = FOV_Y_DEG.to_radians();
    let dist = (scene.height / FILL) / (2.0 * (fov * 0.5).tan());
    (0..count.min(VIEW_NAMES.len()))
        .map(|i| {
            let yaw = YAW[i].to_radians();
            let pitch = PITCH[i].to_radians();
            let dir = pitch.cos() * (yaw.cos() * front + yaw.sin() * left) + pitch.sin() * up;
            let eye = target + dir * dist;
            Camera {
                name: VIEW_NAMES[i],
                eye,
                view: look_at(eye, target, up),
                proj: gl_perspective(fov, dist * 0.2, dist * 3.0),
                width: size,
                height: size,
            }
        })
        .collect()
}
