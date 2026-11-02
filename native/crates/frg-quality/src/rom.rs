use glam::Vec3;

use crate::data::{lbs_w, Comp, MeshData, Rig};
use crate::pose::Pose;
use crate::roles::{Kind, Limb};
use crate::Worst;

pub struct Row {
    pub pose: String,
    pub group: &'static str,
    pub side: i8,
    pub vol: Option<f32>,
    pub stretch: f32,
    pub ring: Option<f32>,
    pub worst: Option<Worst>,
}

pub struct Out {
    pub rows: Vec<Row>,
    pub comp_max: Vec<f32>,
}

pub fn run(rig: &Rig, data: &[MeshData], comps: &[Comp], rest: &[Vec<Vec3>], h: f32, poses: &[Pose]) -> Out {
    let mut comp_max = vec![1.0f32; comps.len()];
    let mut rows = Vec::new();
    let min_len = 2e-4 * h;
    for pose in poses {
        let (skin, morph) = rig.pose_morph(&pose.rots);
        let posed: Vec<Vec<Vec3>> = data.iter().map(|md| lbs_w(md, &skin, morph.get(md.index).map_or(&[][..], |w| w.as_slice()))).collect();
        let mut ratios: Vec<f32> = Vec::new();
        let mut top = (1.0f32, 0usize, 0usize);
        for (mi, md) in data.iter().enumerate() {
            for &(a, b) in &md.edges {
                let l0 = rest[mi][a as usize].distance(rest[mi][b as usize]);
                if l0 < min_len {
                    continue;
                }
                let r = posed[mi][a as usize].distance(posed[mi][b as usize]) / l0;
                let s = if r >= 1.0 { r } else { 1.0 / r.max(1e-6) };
                ratios.push(s);
                let c = md.comp[a as usize] as usize;
                if s > comp_max[c] {
                    comp_max[c] = s;
                }
                if s > top.0 {
                    top = (s, mi, a as usize);
                }
            }
        }
        let stretch = percentile(&mut ratios, 0.999);
        let worst = (top.0 > 1.0).then(|| {
            let md = &data[top.1];
            let j = md.dom[top.2] as usize;
            Worst { mesh: md.index, vertex: top.2, joint: Some(j), joint_name: rig.names.get(j).cloned(), value: top.0, pose: Some(pose.name.clone()) }
        });
        let vol = if pose.patch.is_empty() { None } else { volume(rig, data, rest, &posed, &skin, pose) };
        let ring = pose.twist.and_then(|(a, b)| ring(rig, data, rest, &posed, a, b));
        rows.push(Row { pose: pose.name.clone(), group: pose.group, side: pose.side, vol, stretch, ring, worst });
    }
    Out { rows, comp_max }
}

fn percentile(v: &mut [f32], q: f32) -> f32 {
    if v.is_empty() {
        return 1.0;
    }
    let k = (((v.len() - 1) as f32) * q) as usize;
    let (_, m, _) = v.select_nth_unstable_by(k, |a, b| a.total_cmp(b));
    *m
}

fn volume(rig: &Rig, data: &[MeshData], rest: &[Vec<Vec3>], posed: &[Vec<Vec3>], skin: &[glam::Mat4], pose: &Pose) -> Option<f32> {
    let mut inside = vec![false; rig.len()];
    for j in &pose.patch {
        inside[*j] = true;
    }
    for (j, name) in rig.names.iter().enumerate() {
        let helper = name.ends_with("_vol") || name.contains("_twist_");
        if helper && rig.parent[j].is_some_and(|p| pose.patch.contains(&p)) {
            inside[j] = true;
        }
    }
    let p0 = rig.pos(pose.pivot);
    let p1 = rig.posed_pos(skin, pose.pivot);
    let (mut v0, mut v1, mut count) = (0.0f64, 0.0f64, 0usize);
    for (mi, md) in data.iter().enumerate() {
        for t in md.tris.as_chunks::<3>().0 {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if inside[md.dom[a] as usize] && inside[md.dom[b] as usize] && inside[md.dom[c] as usize] {
                let r = &rest[mi];
                let q = &posed[mi];
                v0 += (r[a] - p0).dot((r[b] - p0).cross(r[c] - p0)) as f64;
                v1 += (q[a] - p1).dot((q[b] - p1).cross(q[c] - p1)) as f64;
                count += 1;
            }
        }
    }
    if count < 30 || v0.abs() < 1e-12 {
        return None;
    }
    Some((v1 / v0) as f32)
}

fn ring(rig: &Rig, data: &[MeshData], rest: &[Vec<Vec3>], posed: &[Vec<Vec3>], a: usize, b: usize) -> Option<f32> {
    let pa = rig.pos(a);
    let axis = rig.pos(b) - pa;
    let len = axis.length();
    if len < 1e-4 {
        return None;
    }
    let u = axis / len;
    let limb = rig.limbs[a];
    if !matches!(limb, Limb::ArmL | Limb::ArmR) {
        return None;
    }
    let mut s0 = [0.0f64; 9];
    let mut s1 = [0.0f64; 9];
    let mut n = [0usize; 9];
    for (mi, md) in data.iter().enumerate() {
        for v in 0..md.pos.len() {
            let d = md.dom[v] as usize;
            if rig.limbs[d] != limb || !matches!(rig.roles[d].kind, Kind::UpperArm | Kind::LowerArm | Kind::Hand) {
                continue;
            }
            let rel = rest[mi][v] - pa;
            let t = rel.dot(u) / len;
            if !(0.05..0.95).contains(&t) {
                continue;
            }
            let r0 = (rel - u * rel.dot(u)).length();
            if r0 > 0.5 * len {
                continue;
            }
            let rel1 = posed[mi][v] - pa;
            let r1 = (rel1 - u * rel1.dot(u)).length();
            let s = (((t - 0.05) / 0.1) as usize).min(8);
            s0[s] += r0 as f64;
            s1[s] += r1 as f64;
            n[s] += 1;
        }
    }
    (0..9).filter(|s| n[*s] >= 8 && s0[*s] > 0.0).map(|s| (s1[s] / s0[s]) as f32).min_by(|a, b| a.total_cmp(b))
}
