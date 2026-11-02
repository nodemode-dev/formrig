use glam::{DQuat, DVec3, Quat, Vec3};

use crate::rigfk::Rig;

const SINGULAR: f64 = 1e-12;
const HOLD_NORM: f64 = 0.008_726_646;

pub fn swing_twist(q: DQuat, axis: DVec3) -> (DQuat, DQuat) {
    let q = if q.w < 0.0 { -q } else { q };
    let a = axis.normalize_or_zero();
    let p = a * DVec3::new(q.x, q.y, q.z).dot(a);
    let n2 = q.w * q.w + p.length_squared();
    if n2 < SINGULAR {
        return (q, DQuat::IDENTITY);
    }
    let n = n2.sqrt();
    let twist = DQuat::from_xyzw(p.x / n, p.y / n, p.z / n, q.w / n);
    ((q * twist.conjugate()).normalize(), twist)
}

pub fn twist_degrees(twist: DQuat, axis: DVec3) -> f64 {
    (2.0 * DVec3::new(twist.x, twist.y, twist.z).dot(axis.normalize_or_zero()).atan2(twist.w)).to_degrees()
}

fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let mut x = a % t;
    if x > std::f64::consts::PI {
        x -= t;
    } else if x <= -std::f64::consts::PI {
        x += t;
    }
    x
}

#[derive(Debug, Clone, Default)]
pub struct Twister {
    prev: Option<f64>,
}

impl Twister {
    pub fn step(&mut self, q: DQuat, axis: DVec3) -> (f64, DQuat) {
        let qc = if q.w < 0.0 { -q } else { q };
        let a = axis.normalize_or_zero();
        let p = a * DVec3::new(qc.x, qc.y, qc.z).dot(a);
        let norm = (qc.w * qc.w + p.length_squared()).sqrt();
        if norm < HOLD_NORM || norm * norm < SINGULAR {
            let held = self.prev.unwrap_or(0.0);
            let swing = (qc * DQuat::from_axis_angle(a, wrap(held)).conjugate()).normalize();
            return (held, swing);
        }
        let (swing, twist) = swing_twist(qc, a);
        let raw = twist_degrees(twist, a).to_radians();
        let angle = match self.prev {
            Some(prev) => prev + wrap(raw - prev),
            None => raw,
        };
        self.prev = Some(angle);
        (angle, swing)
    }
}

#[derive(Debug, Clone)]
pub struct TwistJoint {
    pub joint: usize,
    pub t: f32,
    pub w: f32,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub limb: String,
    pub upper: bool,
    pub a: usize,
    pub b: usize,
    pub axis: Vec3,
    pub joints: Vec<TwistJoint>,
    pub audit_mm: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub max_error_deg: f64,
    pub turns: f64,
}

fn dv(v: Vec3) -> DVec3 {
    DVec3::new(v.x as f64, v.y as f64, v.z as f64)
}

fn dq(q: Quat) -> DQuat {
    DQuat::from_xyzw(q.x as f64, q.y as f64, q.z as f64, q.w as f64).normalize()
}

fn fq(q: DQuat) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32).normalize()
}

fn path_nodes(rig: &Rig, from: usize, to: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let (a, mut up) = (rig.node_of[from], rig.parent[rig.node_of[to]]);
    while let Some(n) = up {
        if n == a {
            return out;
        }
        out.push(n);
        up = rig.parent[n];
    }
    Vec::new()
}

fn has_twist_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("twist") || n.contains("_tw")
}

pub fn find(rig: &Rig, slots: &[(String, [Option<usize>; 3])], mapped: &[bool]) -> Vec<Section> {
    let mut out = Vec::new();
    for (limb, j) in slots {
        for (upper, a, b) in [(true, j[0], j[1]), (false, j[1], j[2])] {
            let (Some(a), Some(b)) = (a, b) else { continue };
            let (pa, pb) = (rig.rest_pos(a), rig.rest_pos(b));
            let seg = pb - pa;
            let len = seg.length();
            if len < 1e-6 {
                continue;
            }
            let path = path_nodes(rig, a, b);
            let mut walk = rig.rest_pos(a);
            let mut path_len = 0.0f32;
            for &n in &path {
                let p = rig.rest_wm[n].w_axis.truncate();
                path_len += (p - walk).length();
                walk = p;
            }
            path_len += (pb - walk).length();
            let mut cands: Vec<usize> = path.iter().filter_map(|n| rig.joint_of[*n]).filter(|j| !mapped[*j]).collect();
            let (na, nb) = (rig.node_of[a], rig.node_of[b]);
            for (k, &is_mapped) in mapped.iter().enumerate() {
                if is_mapped || cands.contains(&k) || k == a || k == b {
                    continue;
                }
                let node = rig.node_of[k];
                let parent = rig.parent[node];
                let on_seg = parent.is_some_and(|p| p == na || p == nb || path.contains(&p));
                if on_seg && has_twist_name(&rig.names[k]) {
                    let v = rig.rest_pos(k) - pa;
                    let t = v.dot(seg) / (len * len);
                    let off = (v - seg * t).length();
                    if (-0.05..=1.05).contains(&t) && off < 0.3 * len {
                        cands.push(k);
                    }
                }
            }
            let joints = cands
                .into_iter()
                .map(|k| {
                    let t = ((rig.rest_pos(k) - pa).dot(seg) / (len * len)).clamp(0.0, 1.0);
                    TwistJoint { joint: k, t, w: if upper { 1.0 - t } else { t } }
                })
                .collect();
            out.push(Section { limb: limb.clone(), upper, a, b, axis: seg / len, joints, audit_mm: (path_len - len).abs() * 1000.0 });
        }
    }
    out
}

pub fn joints_of(sections: &[Section]) -> Vec<usize> {
    sections.iter().flat_map(|s| s.joints.iter().map(|j| j.joint)).collect()
}

pub fn states(sections: &[Section]) -> Vec<Twister> {
    vec![Twister::default(); sections.len()]
}

pub fn apply(sections: &[Section], state: &mut [Twister], rig: &Rig, desired: &mut [Option<Quat>], stats: &mut Stats) {
    let delta = |j: usize, d: &[Option<Quat>]| d[j].map(|q| dq(q) * dq(rig.rest_rot(j)).conjugate());
    for (si, sec) in sections.iter().enumerate() {
        if sec.joints.is_empty() {
            continue;
        }
        let axis = dv(sec.axis);
        let (base, rel) = if sec.upper {
            (DQuat::IDENTITY, delta(sec.a, desired))
        } else {
            match (delta(sec.a, desired), delta(sec.b, desired)) {
                (Some(da), Some(db)) => (da, Some(da.conjugate() * db)),
                _ => (DQuat::IDENTITY, None),
            }
        };
        let Some(rel) = rel else { continue };
        let (angle, swing) = state[si].step(rel, axis);
        stats.turns = stats.turns.max(angle.abs() / std::f64::consts::TAU);
        for tj in &sec.joints {
            let part = DQuat::from_axis_angle(axis, tj.w as f64 * angle);
            let world_delta = if sec.upper { swing * part } else { base * part };
            desired[tj.joint] = Some(fq(world_delta * dq(rig.rest_rot(tj.joint))));
            let back = world_delta * dq(rig.rest_rot(tj.joint)) * dq(rig.rest_rot(tj.joint)).conjugate();
            let rel_back = if sec.upper { swing.conjugate() * back } else { base.conjugate() * back };
            let (_, tw) = swing_twist(rel_back, axis);
            let got = twist_degrees(tw, axis);
            let want = wrap(tj.w as f64 * angle).to_degrees();
            let diff = (got - want + 540.0).rem_euclid(360.0) - 180.0;
            stats.max_error_deg = stats.max_error_deg.max(diff.abs());
        }
    }
}
