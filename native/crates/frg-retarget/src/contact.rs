use glam::Vec3;

use crate::plant::percentile;

#[derive(Debug, Clone, Default)]
pub struct LegContact {
    pub stances: usize,
    pub duty: f32,
    pub min_stance_s: f32,
    pub median_stance_s: f32,
    pub flagged_short: usize,
    pub floor_offset: f32,
    pub speed_threshold: f32,
    pub height_threshold: f32,
}

fn lowpass(p: &[Vec3], fps: f32, cutoff: f32) -> Vec<Vec3> {
    if p.len() < 3 || cutoff >= 0.45 * fps {
        return p.to_vec();
    }
    let dt = 1.0 / fps;
    let rc = 1.0 / (std::f32::consts::TAU * cutoff);
    let a = dt / (rc + dt);
    let mut f = p.to_vec();
    for i in 1..f.len() {
        f[i] = f[i - 1] + (f[i] - f[i - 1]) * a;
    }
    for i in (0..f.len() - 1).rev() {
        f[i] = f[i + 1] + (f[i] - f[i + 1]) * a;
    }
    f
}

fn velocity(p: &[Vec3], fps: f32) -> Vec<Vec3> {
    let n = p.len();
    (0..n)
        .map(|f| {
            let a = f.saturating_sub(1);
            let b = (f + 1).min(n - 1);
            if b == a {
                Vec3::ZERO
            } else {
                (p[b] - p[a]) * (fps / (b - a) as f32)
            }
        })
        .collect()
}

pub fn clip_floor(feet: &[&[Vec3]]) -> f32 {
    let ys: Vec<f32> = feet.iter().flat_map(|f| f.iter().map(|p| p.y)).collect();
    percentile(&ys, 0.05)
}

fn runs(m: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut f = 0;
    while f < m.len() {
        if m[f] {
            let s = f;
            while f < m.len() && m[f] {
                f += 1;
            }
            out.push((s, f - 1));
        } else {
            f += 1;
        }
    }
    out
}

const BACK_HEIGHT: f32 = 1.6;
const BACK_SHARE: f32 = 0.85;

pub fn detect(points: &[Vec3], floor: f32, leg_len: f32, fps: f32, fwd: Vec3, speed: f32) -> (Vec<bool>, LegContact) {
    let n = points.len();
    let mut info = LegContact::default();
    if n == 0 || leg_len <= 1e-9 || fps <= 0.0 {
        return (vec![false; n], info);
    }
    let p = lowpass(points, fps, 15.0);
    let raw: Vec<f32> = p.iter().map(|q| q.y - floor).collect();
    let b = percentile(&raw, 0.05);
    let h: Vec<f32> = raw.iter().map(|x| x - b).collect();
    let v: Vec<f32> = velocity(&p, fps).iter().map(|x| Vec3::new(x.x, 0.0, x.z).length()).collect();
    let l = leg_len;
    let ts = (0.12 * percentile(&v, 0.95)).clamp(0.15 * l, 0.6 * l);
    let th = (0.03 * l).max(0.2 * (percentile(&h, 0.95) - percentile(&h, 0.05)));
    let mut on = false;
    let mut m: Vec<bool> = (0..n)
        .map(|f| {
            if on {
                if h[f] >= 1.5 * th || v[f] >= 1.5 * ts {
                    on = false;
                }
            } else {
                on = h[f] < th && v[f] < ts;
            }
            on
        })
        .collect();
    if speed.abs() > 1e-6 {
        let vf: Vec<f32> = velocity(&p, fps).iter().map(|x| x.dot(fwd)).collect();
        for f in 0..n {
            if h[f] < BACK_HEIGHT * th && vf[f] < BACK_SHARE * speed {
                m[f] = true;
            }
        }
    }
    let min_len = ((0.04 * fps).ceil() as usize).max(2);
    let lift = th + 0.35 * (percentile(&h, 0.95) - percentile(&h, 0.05));
    let mut slow_on = false;
    let slow: Vec<bool> = (0..n)
        .map(|f| {
            if slow_on {
                slow_on = v[f] < 1.5 * ts;
            } else {
                slow_on = v[f] < ts;
            }
            slow_on
        })
        .collect();
    for (s, e) in runs(&slow) {
        if e - s + 1 >= min_len && h[s..=e].iter().all(|x| *x < lift) {
            for slot in &mut m[s..=e] {
                *slot = true;
            }
        }
    }
    let gap = ((0.03 * fps).round() as usize).max(1);
    let rs = runs(&m);
    for w in rs.windows(2) {
        let (a, b2) = (w[0].1, w[1].0);
        if b2 - a - 1 <= gap {
            let d = Vec3::new(p[b2].x - p[a].x, 0.0, p[b2].z - p[a].z).length();
            if d < 0.5 * th {
                for slot in &mut m[a + 1..b2] {
                    *slot = true;
                }
            }
        }
    }
    for (s, e) in runs(&m) {
        if e - s + 1 < min_len {
            for slot in &mut m[s..=e] {
                *slot = false;
            }
        }
    }
    let rs = runs(&m);
    let mut lens: Vec<usize> = rs.iter().map(|r| r.1 - r.0 + 1).collect();
    lens.sort_unstable();
    let median = lens.get(lens.len() / 2).copied().unwrap_or(0);
    info.stances = rs.len();
    info.duty = m.iter().filter(|x| **x).count() as f32 / n as f32;
    info.min_stance_s = lens.first().map_or(0.0, |x| *x as f32 / fps);
    info.median_stance_s = median as f32 / fps;
    info.flagged_short = lens.iter().filter(|x| (**x as f32) < 0.35 * median as f32).count();
    info.floor_offset = b;
    info.speed_threshold = ts;
    info.height_threshold = th;
    (m, info)
}

pub fn ground_speed(feet: &[Vec<Vec3>], fwd: Vec3, floor: f32, leg_len: f32, fps: f32) -> f32 {
    if feet.is_empty() || leg_len <= 1e-9 {
        return 0.0;
    }
    let mut low: Vec<f32> = Vec::new();
    let mut all_h: Vec<f32> = Vec::new();
    let per: Vec<(Vec<f32>, Vec<f32>)> = feet
        .iter()
        .map(|f| {
            let p = lowpass(f, fps, 15.0);
            let b = percentile(&p.iter().map(|q| q.y - floor).collect::<Vec<_>>(), 0.05);
            let h: Vec<f32> = p.iter().map(|q| q.y - floor - b).collect();
            let vf: Vec<f32> = velocity(&p, fps).iter().map(|x| x.dot(fwd)).collect();
            all_h.extend(&h);
            (h, vf)
        })
        .collect();
    let th = (0.03 * leg_len).max(0.15 * (percentile(&all_h, 0.95) - percentile(&all_h, 0.05)));
    for (h, vf) in &per {
        for f in 0..h.len() {
            if h[f] < th {
                low.push(vf[f]);
            }
        }
    }
    if low.is_empty() {
        return 0.0;
    }
    let mut speed = -percentile(&low, 0.5);
    for _ in 0..4 {
        let band = 0.35 * speed.abs() + 0.05 * leg_len;
        let set: Vec<f32> = low.iter().copied().filter(|x| (x + speed).abs() < band).collect();
        if set.is_empty() {
            break;
        }
        speed = -percentile(&set, 0.5);
    }
    if speed.abs() < 0.05 * leg_len {
        0.0
    } else {
        speed
    }
}

pub fn best_speed(feet: &[Vec<Vec3>], fwd: Vec3, floor: f32, leg_len: f32, fps: f32, guess: f32) -> f32 {
    if guess == 0.0 || feet.is_empty() {
        return guess;
    }
    let mut best = (guess, 0usize, f32::INFINITY);
    for k in 0..=40 {
        let v = guess * (0.5 + 0.05 * k as f32 * 1.0);
        let mut total = 0usize;
        let mut worst = 0.0f32;
        for f in feet {
            let shifted: Vec<Vec3> = f.iter().enumerate().map(|(i, p)| *p + fwd * (v * i as f32 / fps)).collect();
            let (_, info) = detect(&shifted, floor, leg_len, fps, fwd, v);
            total += (info.duty * f.len() as f32).round() as usize;
            worst = worst.max(info.duty);
        }
        if worst > 0.85 {
            continue;
        }
        let gap = (v - guess).abs();
        if total > best.1 || (total == best.1 && gap < best.2) {
            best = (v, total, gap);
        }
    }
    best.0
}
