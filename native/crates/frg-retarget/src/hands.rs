use glam::Vec3;

use crate::rigfk::Rig;
use crate::transfer::Leg;

pub fn arm_length(rig: &Rig, arm: &Leg) -> f32 {
    (rig.rest_pos(arm.knee) - rig.rest_pos(arm.hip)).length() + (rig.rest_pos(arm.ankle) - rig.rest_pos(arm.knee)).length()
}

pub fn source_length(pos: &[Vec3], arm: &Leg) -> f32 {
    (pos[arm.src_knee] - pos[arm.src_hip]).length() + (pos[arm.src_ankle] - pos[arm.src_knee]).length()
}

pub struct Stat {
    pub fk: Vec<f32>,
    pub ik: Vec<f32>,
}

impl Stat {
    pub fn new() -> Stat {
        Stat { fk: Vec::new(), ik: Vec::new() }
    }

    pub fn json(&self, side: &str, unit: f32) -> serde_json::Value {
        let m = |v: &[f32]| (v.iter().copied().fold(0.0, f32::max) * unit * 10000.0).round() / 10.0;
        let a = |v: &[f32]| if v.is_empty() { 0.0 } else { (v.iter().sum::<f32>() / v.len() as f32 * unit * 10000.0).round() / 10.0 };
        serde_json::json!({"side": side, "goal_error_mm_fk": {"mean": a(&self.fk), "max": m(&self.fk)}, "goal_error_mm_ik": {"mean": a(&self.ik), "max": m(&self.ik)}})
    }
}
