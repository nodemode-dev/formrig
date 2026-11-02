use crate::Status;

pub const BIND_WARN_FRAC: f32 = 1e-3;
pub const BIND_SUM_TOL: f32 = 2e-3;
pub const BLEED_MIN_WEIGHT: f32 = 0.003;
pub const BLEED_VERTEX: f32 = 0.10;
pub const SHOULDER_ZONE: f32 = 0.18;
pub const HIP_ZONE: f32 = 0.20;
pub const CENTRE_ZONE: f32 = 0.06;
pub const BLEED: (f32, f32) = (0.002, 0.03);
pub const VOLUME_DEV: (f32, f32) = (0.15, 0.40);
pub const STRETCH: (f32, f32) = (1.8, 3.5);
pub const RING: (f32, f32) = (0.70, 0.30);
pub const SYMMETRY: (f32, f32) = (0.06, 0.25);
pub const SYMMETRY_MIN_PAIRED: f32 = 0.5;
pub const SYMMETRY_TOL: f32 = 0.012;
pub const CAPS_LOSS: f32 = 0.02;
pub const CAPS: (f32, f32) = (0.005, 0.10);
pub const PART_RIGID: f32 = 0.98;
pub const PART_RIGID_FRAC: f32 = 0.9;
pub const PART_DEFORMED: f32 = 3.0;
pub const PART_SOFT_STRETCH: f32 = 1.30;
pub const PART_COMPACT: f32 = 3.5;
pub const CLOTH_PEN: (f32, f32) = (0.02, 0.15);
pub const WEIGHTS: [(&str, f32); 6] = [("binding", 2.0), ("bleed", 2.0), ("rom", 3.0), ("symmetry", 1.0), ("caps", 1.0), ("parts", 1.0)];

pub fn lo(v: f32, t: (f32, f32)) -> (Status, f32) {
    let (pass, fail) = t;
    let status = if v <= pass {
        Status::Pass
    } else if v >= fail {
        Status::Fail
    } else {
        Status::Warn
    };
    (status, 100.0 * (1.0 - ((v - pass) / (fail - pass)).clamp(0.0, 1.0)))
}

pub fn hi(v: f32, t: (f32, f32)) -> (Status, f32) {
    let (pass, fail) = t;
    let status = if v >= pass {
        Status::Pass
    } else if v <= fail {
        Status::Fail
    } else {
        Status::Warn
    };
    (status, 100.0 * (1.0 - ((pass - v) / (pass - fail)).clamp(0.0, 1.0)))
}

pub fn worse(a: Status, b: Status) -> Status {
    match (a, b) {
        (Status::Fail, _) | (_, Status::Fail) => Status::Fail,
        (Status::Warn, _) | (_, Status::Warn) => Status::Warn,
        _ => Status::Pass,
    }
}
