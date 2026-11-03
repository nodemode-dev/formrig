use glam::{Quat, Vec3};

use crate::rigfk::{Pose, Rig};
use crate::transfer::Leg;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Free,
    Ankle,
    Toe,
}

#[derive(Debug, Clone)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub phase: Phase,
}

pub fn percentile(values: &[f32], p: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[((v.len() - 1) as f32 * p).round() as usize]
}

fn speed(p: &[Vec3], fps: f32) -> Vec<f32> {
    let n = p.len();
    (0..n)
        .map(|f| {
            let a = f.saturating_sub(1);
            let b = (f + 1).min(n - 1);
            let dt = (b - a) as f32 / fps;
            if dt <= 0.0 {
                0.0
            } else {
                Vec3::new(p[b].x - p[a].x, 0.0, p[b].z - p[a].z).length() / dt
            }
        })
        .collect()
}

fn close_gaps(m: &mut [bool], gap: usize) {
    let n = m.len();
    let mut f = 0;
    while f < n {
        if !m[f] {
            let s = f;
            while f < n && !m[f] {
                f += 1;
            }
            if s > 0 && f < n && f - s <= gap {
                for slot in &mut m[s..f] {
                    *slot = true;
                }
            }
        } else {
            f += 1;
        }
    }
}

fn drop_short(m: &mut [bool], min: usize) {
    let n = m.len();
    let mut f = 0;
    while f < n {
        if m[f] {
            let s = f;
            while f < n && m[f] {
                f += 1;
            }
            if f - s < min {
                for slot in &mut m[s..f] {
                    *slot = false;
                }
            }
        } else {
            f += 1;
        }
    }
}

pub struct Thresholds {
    pub height: f32,
    pub speed: f32,
}

pub fn thresholds(leg_len: f32) -> Thresholds {
    Thresholds { height: 0.06 * leg_len, speed: 0.25 * leg_len }
}

fn gate(p: &[Vec3], floor: f32, v: &[f32], th: &Thresholds, hyst: bool) -> Vec<bool> {
    if !hyst {
        return (0..p.len()).map(|f| p[f].y - floor < th.height && v[f] < th.speed).collect();
    }
    let (mut on, mut left) = (false, false);
    (0..p.len())
        .map(|f| {
            let h = p[f].y - floor;
            if on {
                if h >= 1.5 * th.height || v[f] >= 1.5 * th.speed {
                    on = false;
                    left = true;
                }
            } else {
                let k = if left { 1.05 } else { 1.0 };
                on = h < k * th.height && v[f] < k * th.speed;
            }
            on
        })
        .collect()
}

pub fn detect_phases(ankle: &[Vec3], toe: Option<&[Vec3]>, ank_floor: f32, toe_floor: f32, th: &Thresholds, fps: f32, hyst: bool) -> Vec<Phase> {
    let n = ankle.len();
    let gap = ((0.07 * fps).round() as usize).max(1);
    let min = ((0.1 * fps).round() as usize).max(3);
    let va = speed(ankle, fps);
    let mut a: Vec<bool> = gate(ankle, ank_floor, &va, th, hyst);
    close_gaps(&mut a, gap);
    drop_short(&mut a, min);
    let mut t = vec![false; n];
    if let Some(toe) = toe {
        let vt = speed(toe, fps);
        let g = gate(toe, toe_floor, &vt, th, hyst);
        for f in 0..n {
            t[f] = !a[f] && g[f];
        }
        close_gaps(&mut t, gap);
        drop_short(&mut t, if hyst { min } else { (min * 2 / 3).max(2) });
    }
    (0..n).map(|f| if a[f] { Phase::Ankle } else if t[f] { Phase::Toe } else { Phase::Free }).collect()
}

pub fn runs_of(phases: &[Phase]) -> Vec<Run> {
    let mut out = Vec::new();
    let mut f = 0;
    while f < phases.len() {
        if phases[f] == Phase::Free {
            f += 1;
            continue;
        }
        let s = f;
        while f < phases.len() && phases[f] == phases[s] {
            f += 1;
        }
        out.push(Run { start: s, end: f - 1, phase: phases[s] });
    }
    out
}

pub fn weights(runs: &[Run], frames: usize, ramp: usize) -> Vec<Option<(usize, f32)>> {
    let mut out: Vec<Option<(usize, f32)>> = vec![None; frames];
    for (id, r) in runs.iter().enumerate() {
        for slot in out.iter_mut().take(r.end.min(frames - 1) + 1).skip(r.start) {
            *slot = Some((id, 1.0));
        }
    }
    for (id, r) in runs.iter().enumerate() {
        for d in 1..=ramp {
            let w = 1.0 - d as f32 / (ramp + 1) as f32;
            let before = r.start.checked_sub(d);
            let after = (r.end + d < frames).then_some(r.end + d);
            for f in [before, after].into_iter().flatten() {
                if out[f].is_none_or(|(_, cur)| cur < w) && !runs.iter().any(|o| o.start <= f && f <= o.end) {
                    out[f] = Some((id, w));
                }
            }
        }
    }
    out
}

pub fn need_offset(hip: Vec3, goal: Vec3, reach: f32) -> Vec3 {
    let d = goal - hip;
    let dist = d.length();
    let lim = 0.995 * reach;
    if dist <= lim {
        return Vec3::ZERO;
    }
    let dxz = Vec3::new(d.x, 0.0, d.z).length();
    let dy = hip.y - goal.y;
    if dxz < lim && dy > 0.0 {
        let keep = (lim * lim - dxz * dxz).sqrt();
        return Vec3::new(0.0, -(dy - keep).max(0.0), 0.0);
    }
    d / dist * (dist - lim)
}

pub fn smooth_offsets(raw: &[Vec3], half: usize) -> Vec<Vec3> {
    let n = raw.len();
    let dil: Vec<Vec3> = (0..n)
        .map(|f| {
            let lo = f.saturating_sub(half);
            let hi = (f + half).min(n - 1);
            raw[lo..=hi].iter().copied().fold(Vec3::ZERO, |best, v| if v.length_squared() > best.length_squared() { v } else { best })
        })
        .collect();
    (0..n)
        .map(|f| {
            let lo = f.saturating_sub(half);
            let hi = (f + half).min(n - 1);
            let sum: Vec3 = dil[lo..=hi].iter().copied().sum();
            sum / (hi - lo + 1) as f32
        })
        .collect()
}

pub fn limit_offsets(raw: &[Vec3], half: usize, cap: f32, rate: f32) -> Vec<Vec3> {
    let sm = smooth_offsets(raw, half);
    let n = sm.len();
    let mut out = vec![Vec3::ZERO; n];
    for c in 0..3 {
        let v: Vec<f32> = sm.iter().map(|p| p[c]).collect();
        let reach = if rate > 1e-9 { (v.iter().fold(0.0f32, |m, x| m.max(x.abs())) / rate).ceil() as usize + 1 } else { n };
        for (f, slot) in out.iter_mut().enumerate() {
            let lo = f.saturating_sub(reach);
            let hi = (f + reach).min(n - 1);
            let mut best = 0.0f32;
            for (g, x) in v.iter().enumerate().take(hi + 1).skip(lo) {
                let down = x.abs() - rate * f.abs_diff(g) as f32;
                if down > best.abs() {
                    best = down * x.signum();
                }
            }
            slot[c] = best.clamp(-cap, cap);
        }
    }
    out
}

fn arc(a: Vec3, b: Vec3) -> Quat {
    if a.length_squared() < 1e-14 || b.length_squared() < 1e-14 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(a.normalize(), b.normalize())
}

pub fn reach_of(rig: &Rig, leg: &Leg) -> (f32, f32) {
    if let Some(hock) = leg.hock_at {
        let len = |a: usize, b: usize| (rig.rest_pos(leg.chain[b]) - rig.rest_pos(leg.chain[a])).length();
        return (len(0, 1) + len(1, hock), len(hock, leg.ankle_at));
    }
    let h = rig.rest_pos(leg.hip);
    let k = rig.rest_pos(leg.knee);
    let a = rig.rest_pos(leg.ankle);
    ((k - h).length(), (a - k).length())
}

pub fn solve_leg(rig: &Rig, pose: &Pose, leg: &Leg, goal: Vec3, pole_prev: &mut Option<Vec3>, desired: &mut [Option<Quat>], grow: f32) {
    let (l1, l2) = reach_of(rig, leg);
    let (l1, l2) = (l1 * grow, l2 * grow);
    if l1 < 1e-6 || l2 < 1e-6 {
        return;
    }
    let h = pose.pos(rig, leg.hip);
    let k = pose.pos(rig, leg.knee);
    let a = pose.pos(rig, leg.ankle);
    let axis = (a - h).normalize_or_zero();
    let bend = k - h;
    let perp = bend - axis * bend.dot(axis);
    let pole = if perp.length() > 0.02 * l1 {
        perp.normalize()
    } else if let Some(p) = *pole_prev {
        p
    } else {
        let rh = rig.rest_pos(leg.hip);
        let rk = rig.rest_pos(leg.knee);
        let ra = rig.rest_pos(leg.ankle);
        let ra_axis = (ra - rh).normalize_or_zero();
        let rp = (rk - rh) - ra_axis * (rk - rh).dot(ra_axis);
        let swing = pose.rot(rig, leg.hip) * rig.rest_rot(leg.hip).inverse();
        let v = swing * rp;
        if v.length() > 1e-6 {
            v.normalize()
        } else {
            Vec3::Z
        }
    };
    *pole_prev = Some(pole);
    let to = goal - h;
    let dist = to.length().max(1e-6);
    let u = to / dist;
    let d = dist.clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let height = (l1 * l1 - along * along).max(0.0).sqrt();
    let pole = (pole - u * pole.dot(u)).normalize_or_zero();
    let pole = if pole.length_squared() < 0.5 { Vec3::Z } else { pole };
    let new_k = h + u * along + pole * height;
    let new_a = h + u * d;
    let q1 = arc(k - h, new_k - h);
    let q2 = arc(q1 * (a - k), new_a - new_k);
    for (i, &j) in leg.chain.iter().enumerate() {
        if i >= leg.ankle_at {
            break;
        }
        let cur = desired[j].unwrap_or_else(|| pose.rot(rig, j));
        let q = if i < leg.knee_at { q1 } else { q2 * q1 };
        desired[j] = Some((q * cur).normalize());
    }
}

pub fn control_pose(rig: &Rig, doc: &frg_core::Document) -> frg_control::Pose {
    let mut p = frg_control::Pose::new(doc);
    p.s = rig.rest_s.clone();
    p
}

pub fn solve_leg3(rig: &Rig, ctl: &mut frg_control::Pose, pose: &Pose, leg: &Leg, goal: Vec3, pole_prev: &mut Option<Vec3>, desired: &mut [Option<Quat>]) {
    let ids = &leg.chain;
    let p = [pose.pos(rig, ids[0]), pose.pos(rig, ids[1]), pose.pos(rig, ids[2]), pose.pos(rig, ids[leg.ankle_at])];
    let axis = (p[3] - p[0]).normalize_or_zero();
    let ob = p[1] - p[0];
    let perp = ob - axis * ob.dot(axis);
    let pole = if perp.length() > 0.02 * ob.length().max(1e-6) { Some(perp.normalize()) } else { *pole_prev };
    *pole_prev = pole;
    ctl.t.clone_from(&pose.lt);
    ctl.q.clone_from(&pose.lq);
    ctl.w.clone_from(&pose.wm);
    ctl.wq.clone_from(&pose.wq);
    let nodes: Vec<usize> = [ids[0], ids[1], ids[2], ids[leg.ankle_at]].iter().map(|j| rig.node_of[*j]).collect();
    let par = frg_control::Leg3Params { b: [1.0, leg.coupling as f64], hock_min: 2.0, hock_max: 175.0, soft: 1.0, stretch: 0.0, plain_stretch: 0.0, plain_soft: 0.0 };
    let end = pose.rot(rig, ids[leg.ankle_at]);
    let at = pose.pos(rig, ids[0]);
    let pole_point = pole.map_or(at, |v| at + v);
    if frg_control::leg3_solve(ctl, &nodes, goal, end, pole_point, &par).is_none() {
        return;
    }
    for i in 0..3 {
        desired[ids[i]] = Some(ctl.wq[nodes[i]].normalize());
    }
}
