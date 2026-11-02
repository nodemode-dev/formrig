use glam::{Quat, Vec3};

use crate::data::{Frame, Rig};
use crate::roles::Kind;

pub struct Pose {
    pub name: String,
    pub group: &'static str,
    pub side: i8,
    pub rots: Vec<(usize, Quat)>,
    pub pivot: usize,
    pub patch: Vec<usize>,
    pub twist: Option<(usize, usize)>,
}

fn hinge(d: Vec3, t: Vec3, deg: f32) -> Quat {
    let mut a = d.cross(t);
    if a.length() < 0.2 * d.length() * t.length().max(1e-6) {
        let alt = if d.normalize_or_zero().dot(Vec3::Y).abs() < 0.9 { Vec3::Y } else { Vec3::X };
        a = d.cross(alt);
    }
    Quat::from_axis_angle(a.try_normalize().unwrap_or(Vec3::X), deg.to_radians())
}

fn about(axis: Vec3, deg: f32) -> Quat {
    Quat::from_axis_angle(axis.try_normalize().unwrap_or(Vec3::Y), deg.to_radians())
}

fn ortho(v: Vec3, d: Vec3) -> Vec3 {
    let n = d.normalize_or_zero();
    (v - n * v.dot(n)).normalize_or_zero()
}

pub fn build(rig: &Rig, f: &Frame, full: bool) -> Vec<Pose> {
    let mut out = Vec::new();
    let up = Vec3::Y;
    let hips = rig.find(Kind::Hips, 0);
    let spines = rig.all(Kind::Spine);
    for (side, label) in [(1i8, "left"), (-1, "right")] {
        let outward = f.lat * side as f32;
        let upper = rig.find(Kind::UpperArm, side);
        let lower = rig.find(Kind::LowerArm, side);
        let hand = rig.find(Kind::Hand, side);
        let clav = rig.find(Kind::Shoulder, side);
        if let (Some(u), Some(l), Some(h)) = (upper, lower, hand) {
            let mut sh_patch = vec![u];
            sh_patch.extend(clav);
            sh_patch.extend(spines.last().copied());
            let dir = rig.pos(l) - rig.pos(u);
            let target = if dir.normalize_or_zero().dot(up).abs() < 0.5 { up } else { outward };
            let mut shoulder = vec![(90.0, "shoulder raise 90", target)];
            if full {
                shoulder.push((150.0, "shoulder raise 150", target));
                shoulder.push((90.0, "shoulder forward 90", f.fwd));
            }
            for (deg, name, t) in shoulder {
                out.push(Pose { name: format!("{label} {name}"), group: "shoulder", side, rots: vec![(u, hinge(dir, t, deg))], pivot: u, patch: sh_patch.clone(), twist: None });
            }
            let mut elbows = vec![140.0];
            if full {
                elbows.push(90.0);
            }
            for deg in elbows {
                out.push(Pose { name: format!("{label} elbow {deg:.0}"), group: "elbow", side, rots: vec![(l, hinge(rig.pos(h) - rig.pos(l), f.fwd, deg))], pivot: l, patch: vec![l, u], twist: None });
            }
            let fd = rig.finger(side, 2).map_or(rig.pos(h) - rig.pos(l), |m| rig.pos(m) - rig.pos(h));
            let mut wrists = vec![(f.fwd, "forward")];
            if full {
                wrists.push((up, "up"));
            }
            for (t, tag) in wrists {
                let t = ortho(t, fd);
                if t != Vec3::ZERO {
                    out.push(Pose { name: format!("{label} wrist {tag} 70"), group: "wrist", side, rots: vec![(h, hinge(fd, t, 70.0))], pivot: h, patch: vec![h, l], twist: None });
                }
            }
            let mut twists = vec![90.0];
            if full {
                twists.push(180.0);
            }
            for deg in twists {
                out.push(Pose { name: format!("{label} forearm twist {deg:.0}"), group: "forearm_twist", side, rots: vec![(h, about(rig.pos(h) - rig.pos(l), deg))], pivot: h, patch: Vec::new(), twist: Some((l, h)) });
                out.push(Pose { name: format!("{label} upper arm twist {deg:.0}"), group: "upperarm_twist", side, rots: vec![(l, about(rig.pos(l) - rig.pos(u), deg))], pivot: l, patch: Vec::new(), twist: Some((u, l)) });
            }
        }
        let ul = rig.find(Kind::UpperLeg, side);
        let ll = rig.find(Kind::LowerLeg, side);
        let ft = rig.find(Kind::Foot, side);
        if let (Some(u), Some(l)) = (ul, ll) {
            let mut hip_patch = vec![u];
            hip_patch.extend(hips);
            let dir = rig.pos(l) - rig.pos(u);
            let mut flex = vec![(100.0, "hip flex 100", f.fwd)];
            if full {
                flex.push((45.0, "hip abduct 45", outward));
            }
            for (deg, name, t) in flex {
                out.push(Pose { name: format!("{label} {name}"), group: "hip", side, rots: vec![(u, hinge(dir, t, deg))], pivot: u, patch: hip_patch.clone(), twist: None });
            }
            if let Some(ft) = ft {
                out.push(Pose { name: format!("{label} knee 130"), group: "knee", side, rots: vec![(l, hinge(rig.pos(ft) - rig.pos(l), -f.fwd, 130.0))], pivot: l, patch: vec![l, u], twist: None });
            }
        }
    }
    if !spines.is_empty() {
        let n = spines.len() as f32;
        let mut patch = spines.clone();
        patch.extend(hips);
        let mut set = vec![("spine bend forward 30", hinge(up, f.fwd, 30.0 / n), "spine")];
        if full {
            set.push(("spine bend side 30", hinge(up, f.lat, 30.0 / n), "spine"));
            set.push(("spine twist 30", about(up, 30.0 / n), "spine"));
        }
        for (name, q, group) in set {
            out.push(Pose { name: name.into(), group, side: 0, rots: spines.iter().map(|j| (*j, q)).collect(), pivot: spines[0], patch: patch.clone(), twist: None });
        }
    }
    let mut chain = rig.all(Kind::Neck);
    chain.extend(rig.find(Kind::Head, 0));
    if !chain.is_empty() {
        let n = chain.len() as f32;
        let mut patch = chain.clone();
        patch.extend(spines.last().copied());
        let mut set = vec![("neck turn 60", about(up, 60.0 / n))];
        if full {
            set.push(("neck nod 40", hinge(up, f.fwd, 40.0 / n)));
            set.push(("neck tilt 30", hinge(up, f.lat, 30.0 / n)));
        }
        for (name, q) in set {
            out.push(Pose { name: name.into(), group: "neck", side: 0, rots: chain.iter().map(|j| (*j, q)).collect(), pivot: chain[0], patch: patch.clone(), twist: None });
        }
    }
    out
}
