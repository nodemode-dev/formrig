use glam::{DQuat, DVec3, Vec3};

struct Model {
    l: [f64; 3],
    f1: f64,
    f2: f64,
    omega: f64,
    k: f64,
}

impl Model {
    fn points(&self, s: f64) -> [DVec3; 3] {
        let f1 = self.f1 + s;
        let f2 = self.f2 + self.k * s;
        let d2 = DVec3::new(f1.cos(), f1.sin(), 0.0);
        let e = DVec3::new(-f1.sin(), f1.cos(), 0.0);
        let d3 = d2 * f2.cos() + (e * self.omega.cos() + DVec3::Z * self.omega.sin()) * f2.sin();
        let sp = DVec3::X * self.l[0];
        let kp = sp + d2 * self.l[1];
        [sp, kp, kp + d3 * self.l[2]]
    }

    fn reach(&self, s: f64) -> f64 {
        self.points(s)[2].length()
    }
}

fn dv(v: Vec3) -> DVec3 {
    DVec3::new(v.x as f64, v.y as f64, v.z as f64)
}

fn fv(v: DVec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

fn angle(a: DVec3, b: DVec3) -> f64 {
    a.dot(b).clamp(-1.0, 1.0).acos()
}

fn bisect(m: &Model, lo: f64, hi: f64, want: f64) -> f64 {
    let (mut a, mut b) = (lo, hi);
    let below = m.reach(a) < want;
    for _ in 0..60 {
        let mid = 0.5 * (a + b);
        if (m.reach(mid) < want) == below {
            a = mid;
        } else {
            b = mid;
        }
    }
    0.5 * (a + b)
}

fn root(m: &Model, lo: f64, hi: f64, want: f64) -> f64 {
    const N: usize = 96;
    let xs: Vec<f64> = (0..=N).map(|i| lo + (hi - lo) * i as f64 / N as f64).collect();
    let rs: Vec<f64> = xs.iter().map(|x| m.reach(*x)).collect();
    let mut best: Option<f64> = None;
    for i in 0..N {
        let (ga, gb) = (rs[i] - want, rs[i + 1] - want);
        let s = if ga == 0.0 {
            Some(xs[i])
        } else if (ga < 0.0) != (gb < 0.0) && gb != 0.0 {
            Some(bisect(m, xs[i], xs[i + 1], want))
        } else {
            None
        };
        if let Some(s) = s {
            if best.is_none_or(|b| s.abs() < b.abs()) {
                best = Some(s);
            }
        }
    }
    best.unwrap_or_else(|| {
        let mut at = 0;
        for (i, r) in rs.iter().enumerate() {
            if (r - want).abs() < (rs[at] - want).abs() {
                at = i;
            }
        }
        xs[at]
    })
}

fn interval(f: f64, k: f64, lo: f64, hi: f64) -> (f64, f64) {
    if k.abs() < 1e-9 {
        return (f64::NEG_INFINITY, f64::INFINITY);
    }
    let (a, b) = ((lo - f) / k, (hi - f) / k);
    (a.min(b), a.max(b))
}

pub fn solve(p: [Vec3; 4], goal: Vec3, pole: Option<Vec3>, coupling: f64) -> Option<[Vec3; 3]> {
    let [h, s, k, e] = p.map(dv);
    let l = [(s - h).length(), (k - s).length(), (e - k).length()];
    let (d1, d2, d3) = ((s - h).try_normalize()?, (k - s).try_normalize()?, (e - k).try_normalize()?);
    let tv = dv(goal) - h;
    let dist = tv.length();
    if dist < 1e-9 {
        return None;
    }
    let dir = tv / dist;
    let pole_perp = pole.map(dv).and_then(|q| (q - dir * q.dot(dir)).try_normalize());
    let f1 = angle(d1, d2);
    let f2 = angle(d2, d3);
    let y = (d2 - d1 * d1.dot(d2)).try_normalize().filter(|_| f1 > 1e-5).unwrap_or_else(|| pole_perp.map(|q| q - d1 * q.dot(d1)).and_then(|v| v.try_normalize()).unwrap_or_else(|| d1.any_orthonormal_vector()));
    let z = d1.cross(y);
    let e_world = d1 * (-f1.sin()) + y * f1.cos();
    let omega = if f2 < 1e-5 { std::f64::consts::PI } else { d3.dot(z).atan2(d3.dot(e_world)) };
    let model = Model { l, f1, f2, omega, k: coupling };
    let (a1, b1) = interval(f1, 1.0, 2f64.to_radians().min(f1), 170f64.to_radians().max(f1));
    let (a2, b2) = interval(f2, coupling, 2f64.to_radians().min(f2), 175f64.to_radians().max(f2));
    let lo = a1.max(a2).clamp(-3.5, 0.0);
    let hi = b1.min(b2).clamp(0.0, 3.5);
    let reaches: Vec<f64> = (0..=96).map(|i| model.reach(lo + (hi - lo) * i as f64 / 96.0)).collect();
    let rmax = reaches.iter().cloned().fold(0.0, f64::max).max(model.reach(0.0));
    let rmin = reaches.iter().cloned().fold(f64::INFINITY, f64::min).min(model.reach(0.0));
    let want = dist.clamp(rmin, rmax);
    let sol = if (want - model.reach(0.0)).abs() < 1e-12 || hi - lo < 1e-12 { 0.0 } else { root(&model, lo, hi, want) };
    let local = model.points(sol);
    let world = local.map(|v| d1 * v.x + y * v.y + z * v.z);
    let tip = world[2];
    let tdir = tip.try_normalize()?;
    let q1 = DQuat::from_rotation_arc(tdir, dir);
    let s1 = q1 * world[0];
    let sp = s1 - dir * s1.dot(dir);
    let mut q = q1;
    if let (Some(tp), Some(a)) = (pole_perp, sp.try_normalize()) {
        let ang = dir.dot(a.cross(tp)).atan2(a.dot(tp));
        q = DQuat::from_axis_angle(dir, ang) * q1;
    }
    Some(world.map(|v| fv(h + q * v)))
}
