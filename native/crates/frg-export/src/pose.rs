use std::collections::{BTreeSet, HashMap};

use frg_core::{Document, Mesh, Side};
use frg_rig::LimbKind;
use glam::{Mat4, Quat, Vec3};

use crate::slots::slot_map;
use crate::tpose::{arm_degrees, needs_bake_to, Axilla, Bake, Mode, Outcome, QuadReport, SideReport};

const SIDES: [&str; 2] = ["left", "right"];
const CHAIN: [&str; 3] = ["UpperArm", "LowerArm", "Hand"];
const SMOOTH_ITERATIONS: usize = 4;
const SMOOTH_STEP: f32 = 0.5;
const DDM_ITERATIONS: usize = 10;
const FIT_SWEEPS: usize = 3;
const HOT_LOW: f32 = 0.65;
const HOT_HIGH: f32 = 1.5;
const HOT_RINGS: usize = 2;
const LEG_CAP_DEG: f32 = 15.0;

type Blend = (Mat4, Option<(Quat, Quat)>);

fn dual(m: &Mat4) -> (Quat, Quat) {
    let (_, r, t) = m.to_scale_rotation_translation();
    let r = r.normalize();
    (r, Quat::from_xyzw(t.x, t.y, t.z, 0.0) * r * 0.5)
}

fn subtree(doc: &Document, root: usize) -> Vec<usize> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        if seen.insert(i) {
            stack.extend(doc.nodes[i].children.iter().copied());
        }
    }
    seen.into_iter().collect()
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 1.0;
    }
    sorted[((sorted.len() - 1) as f32 * p).round() as usize]
}

struct Frame {
    world: Vec<Mat4>,
    moved: BTreeSet<usize>,
    turned: Vec<usize>,
}

impl Frame {
    fn turn(&mut self, doc: &Document, node: usize, pivot: Vec3, q: Quat) {
        let m = Mat4::from_translation(pivot) * Mat4::from_quat(q) * Mat4::from_translation(-pivot);
        for i in subtree(doc, node) {
            self.world[i] = m * self.world[i];
            self.moved.insert(i);
        }
        self.turned.push(node);
    }

    fn pos(&self, node: usize) -> Vec3 {
        self.world[node].w_axis.truncate()
    }
}

fn arm_turns(doc: &Document, opts: &Bake, frame: &mut Frame) -> bool {
    let map = slot_map(doc);
    let Some(skeleton) = doc.skeleton.as_ref() else { return false };
    let node_of = |name: &str| skeleton.joints.iter().find(|j| j.name == name).map(|j| j.node);
    let mut any = false;
    for side in SIDES {
        let nodes: Vec<usize> = CHAIN.iter().filter_map(|s| map.get(&format!("{side}{s}")).and_then(|n| node_of(n))).collect();
        if nodes.len() < 2 {
            continue;
        }
        let Some(last) = nodes.last() else { continue };
        let reach = frame.pos(*last) - frame.pos(nodes[0]);
        let outward = if reach.x < 0.0 { -1.0 } else { 1.0 };
        for (k, &node) in nodes.iter().enumerate() {
            let pivot = frame.pos(node);
            let tip = match nodes.get(k + 1) {
                Some(&next) => Some(frame.pos(next)),
                None => {
                    let kids: Vec<Vec3> = doc.nodes[node].children.iter().map(|c| frame.pos(*c)).collect();
                    (!kids.is_empty()).then(|| kids.iter().copied().sum::<Vec3>() / kids.len() as f32)
                }
            };
            let Some(tip) = tip else { continue };
            let d = tip - pivot;
            if d.length() < 1e-6 {
                continue;
            }
            let flat = Vec3::new(d.x, 0.0, d.z);
            let level = if flat.length() > 0.2 * d.length() && flat.x * outward > 0.0 { flat.normalize() } else { Vec3::new(outward, 0.0, 0.0) };
            let drop = opts.degrees.to_radians();
            let aim = (level * drop.cos() - Vec3::Y * drop.sin()).normalize();
            frame.turn(doc, node, pivot, Quat::from_rotation_arc(d.normalize(), aim));
            any = true;
        }
    }
    any
}

pub fn quad_legs(doc: &Document) -> Vec<(String, Vec<usize>)> {
    let mut out = Vec::new();
    for l in frg_rig::limbs(doc) {
        let label = match (l.kind, l.side) {
            (LimbKind::FrontLeg, Side::Left) => "leftFront",
            (LimbKind::FrontLeg, Side::Right) => "rightFront",
            (LimbKind::HindLeg, Side::Left) => "leftHind",
            (LimbKind::HindLeg, Side::Right) => "rightHind",
            _ => continue,
        };
        if l.joints.len() >= 3 {
            out.push((label.to_string(), l.joints));
        }
    }
    out
}

fn tilt(world: &[Mat4], nodes: &[usize]) -> f32 {
    let (Some(a), Some(b)) = (nodes.first(), nodes.last()) else { return 0.0 };
    let v = world[*b].w_axis.truncate() - world[*a].w_axis.truncate();
    if v.length() < 1e-9 {
        return 0.0;
    }
    (-v.normalize().y).clamp(-1.0, 1.0).acos().to_degrees()
}

fn pitch(world: &[Mat4], first: usize, last: usize) -> f32 {
    let v = world[last].w_axis.truncate() - world[first].w_axis.truncate();
    if v.length() < 1e-9 {
        return 0.0;
    }
    v.normalize().y.clamp(-1.0, 1.0).asin().to_degrees()
}

pub fn quad_state(doc: &Document) -> Option<(f32, Vec<(String, f32)>)> {
    let legs = quad_legs(doc);
    if legs.is_empty() {
        return None;
    }
    let sk = doc.skeleton.as_ref()?;
    let world = doc.world_matrices();
    let nodes = |js: &[usize]| js.iter().map(|j| sk.joints[*j].node).collect::<Vec<_>>();
    let spine = frg_rig::limbs(doc).into_iter().find(|l| l.kind == LimbKind::Spine);
    let p = spine.filter(|s| s.joints.len() >= 2).map_or(0.0, |s| pitch(&world, sk.joints[s.joints[0]].node, sk.joints[*s.joints.last().unwrap_or(&s.joints[0])].node));
    Some((p, legs.iter().map(|(n, js)| (n.clone(), tilt(&world, &nodes(js)))).collect()))
}

fn quad_turns(doc: &Document, frame: &mut Frame) -> Option<QuadReport> {
    let legs = quad_legs(doc);
    if legs.is_empty() {
        return None;
    }
    let sk = doc.skeleton.as_ref()?;
    let node = |j: usize| sk.joints[j].node;
    let tips: Vec<usize> = legs.iter().map(|(_, js)| node(*js.last().unwrap_or(&js[0]))).collect();
    let sole_before = tips.iter().map(|t| frame.pos(*t).y).fold(f32::INFINITY, f32::min);
    let before_tilt: Vec<f32> = legs.iter().map(|(_, js)| tilt(&frame.world, &js.iter().map(|j| node(*j)).collect::<Vec<_>>())).collect();
    let spine = frg_rig::limbs(doc).into_iter().find(|l| l.kind == LimbKind::Spine).filter(|l| l.joints.len() >= 2);
    let mut spine_before = 0.0;
    let mut spine_after = 0.0;
    if let Some(s) = &spine {
        let (first, last) = (node(s.joints[0]), node(s.joints[s.joints.len() - 1]));
        spine_before = pitch(&frame.world, first, last);
        if spine_before.abs() > 2.0 {
            let v = frame.pos(last) - frame.pos(first);
            let flat = Vec3::new(v.x, 0.0, v.z);
            if flat.length() > 1e-6 {
                frame.turn(doc, first, frame.pos(first), Quat::from_rotation_arc(v.normalize(), flat.normalize()));
            }
        }
        spine_after = pitch(&frame.world, first, last);
    }
    let cap = LEG_CAP_DEG.to_radians();
    let capped = |q: Quat| -> Quat {
        let (axis, angle) = q.to_axis_angle();
        if angle > cap {
            Quat::from_axis_angle(axis, cap)
        } else {
            q
        }
    };
    let mut flagged = Vec::new();
    for (label, js) in &legs {
        let nodes: Vec<usize> = js.iter().map(|j| node(*j)).collect();
        let tip = nodes[nodes.len() - 1];
        for k in 0..2 {
            if tilt(&frame.world, &nodes) <= 0.5 {
                break;
            }
            let root = frame.pos(nodes[0]);
            let pivot = frame.pos(nodes[k]);
            let now = frame.pos(tip);
            let reach = (now - root).length();
            let want = root + Vec3::NEG_Y * reach;
            let (a, b) = (now - pivot, want - pivot);
            if a.length() < 1e-9 || b.length() < 1e-9 {
                break;
            }
            frame.turn(doc, nodes[k], pivot, capped(Quat::from_rotation_arc(a.normalize(), b.normalize())));
        }
        if tilt(&frame.world, &nodes) > 3.0 {
            flagged.push(label.clone());
        }
    }
    let sole_after = tips.iter().map(|t| frame.pos(*t).y).fold(f32::INFINITY, f32::min);
    let dy = sole_before - sole_after;
    if dy.abs() > 1e-6 {
        let shift = Mat4::from_translation(Vec3::new(0.0, dy, 0.0));
        for j in sk.joints.iter().filter(|j| j.parent.is_none()) {
            for i in subtree(doc, j.node) {
                frame.world[i] = shift * frame.world[i];
                frame.moved.insert(i);
            }
            frame.turned.push(j.node);
        }
    }
    let after_tilt: Vec<f32> = legs.iter().map(|(_, js)| tilt(&frame.world, &js.iter().map(|j| node(*j)).collect::<Vec<_>>())).collect();
    Some(QuadReport { spine_before, spine_after, legs: legs.iter().zip(before_tilt.iter().zip(after_tilt.iter())).map(|((n, _), (b, a))| (n.clone(), *b, *a)).collect(), flagged, sole_shift: dy })
}

struct Region {
    side: &'static str,
    mesh: usize,
    inside: Vec<bool>,
    weight: Vec<f32>,
    radius: f32,
}

fn weld(mesh: &Mesh) -> (Vec<usize>, Vec<Vec<usize>>) {
    let n = mesh.positions.len();
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in &mesh.positions {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let q = ((hi - lo).length() * 1e-5).max(1e-9);
    let mut seen: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut rep = vec![0usize; n];
    for (i, p) in mesh.positions.iter().enumerate() {
        rep[i] = *seen.entry(((p[0] / q).round() as i64, (p[1] / q).round() as i64, (p[2] / q).round() as i64)).or_insert(i);
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for t in mesh.indices.as_chunks::<3>().0 {
        let r = [rep[t[0] as usize], rep[t[1] as usize], rep[t[2] as usize]];
        for k in 0..3 {
            let (a, b) = (r[k], r[(k + 1) % 3]);
            if a != b {
                adj[a].push(b);
                adj[b].push(a);
            }
        }
    }
    for a in adj.iter_mut() {
        a.sort_unstable();
        a.dedup();
    }
    (rep, adj)
}

fn weight_of(mesh: &Mesh, v: usize, joint: usize) -> f32 {
    let mut w = 0.0;
    for set in &mesh.skin {
        if let (Some(j), Some(ws)) = (set.joints.get(v), set.weights.get(v)) {
            for k in 0..4 {
                if j[k] as usize == joint {
                    w += ws[k];
                }
            }
        }
    }
    w
}

fn find_regions(doc: &Document, bind: &Mat4, world: &[Mat4]) -> Vec<Region> {
    let map = slot_map(doc);
    let Some(sk) = doc.skeleton.as_ref() else { return Vec::new() };
    let index_of = |slot: &str| map.get(slot).and_then(|n| sk.joints.iter().position(|j| j.name == *n));
    let mut out = Vec::new();
    for (mi, mesh) in doc.meshes.iter().enumerate().filter(|(_, m)| m.skinned()) {
        for side in SIDES {
            let (Some(up), Some(lo)) = (index_of(&format!("{side}UpperArm")), index_of(&format!("{side}LowerArm"))) else { continue };
            let s = world[sk.joints[up].node].w_axis.truncate();
            let e = world[sk.joints[lo].node].w_axis.truncate();
            let axis = e - s;
            let len = axis.length();
            if len < 1e-9 {
                continue;
            }
            let axn = axis / len;
            let pw: Vec<Vec3> = mesh.positions.iter().map(|p| bind.transform_point3(Vec3::from(*p))).collect();
            let mut dists = Vec::new();
            let mut arm_w = vec![0.0f32; pw.len()];
            for v in 0..pw.len() {
                arm_w[v] = weight_of(mesh, v, up);
                let t = (pw[v] - s).dot(axn);
                if arm_w[v] > 0.9 && t > 0.3 * len && t < 0.7 * len {
                    dists.push((pw[v] - s - axn * t).length());
                }
            }
            if dists.is_empty() {
                continue;
            }
            dists.sort_by(|a, b| a.total_cmp(b));
            let r = dists[dists.len() / 2];
            let near = |v: usize| (pw[v] - s).length() < 2.5 * r;
            let mut under: Option<usize> = None;
            for (lo_w, hi_w) in [(0.15, 0.85), (0.05, 0.95)] {
                for v in 0..pw.len() {
                    if near(v) && arm_w[v] > lo_w && arm_w[v] < hi_w && under.is_none_or(|u| pw[v].y < pw[u].y) {
                        under = Some(v);
                    }
                }
                if under.is_some() {
                    break;
                }
            }
            let Some(u) = under else { continue };
            let inside: Vec<bool> = (0..pw.len()).map(|v| (pw[v] - pw[u]).length() < 1.5 * r).collect();
            let weight: Vec<f32> = (0..pw.len())
                .map(|v| {
                    let t = ((pw[v] - pw[u]).length() / r - 0.6).clamp(0.0, 0.9) / 0.9;
                    1.0 - t * t * (3.0 - 2.0 * t)
                })
                .collect();
            out.push(Region { side, mesh: mi, inside, weight, radius: r });
        }
    }
    out
}

fn hot_regions(mesh: &Mesh, posed: &[[f32; 3]], rep: &[usize], adj: &[Vec<usize>]) -> Vec<Vec<bool>> {
    let n = mesh.positions.len();
    let mut seed = vec![false; n];
    for t in mesh.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0] as usize, t[1] as usize), (t[1] as usize, t[2] as usize), (t[2] as usize, t[0] as usize)] {
            let was = (Vec3::from(mesh.positions[a]) - Vec3::from(mesh.positions[b])).length();
            if was > 1e-6 {
                let ratio = (Vec3::from(posed[a]) - Vec3::from(posed[b])).length() / was;
                if !(HOT_LOW..=HOT_HIGH).contains(&ratio) {
                    seed[rep[a]] = true;
                    seed[rep[b]] = true;
                }
            }
        }
    }
    let mut mark = seed.clone();
    for _ in 0..HOT_RINGS {
        let prev = mark.clone();
        for v in 0..n {
            if prev[v] {
                for &u in &adj[v] {
                    mark[u] = true;
                }
            }
        }
    }
    let mut done = vec![false; n];
    let mut out = Vec::new();
    for start in 0..n {
        if !seed[start] || done[start] {
            continue;
        }
        let mut comp = vec![false; n];
        let mut stack = vec![start];
        while let Some(v) = stack.pop() {
            if done[v] || !mark[v] {
                continue;
            }
            done[v] = true;
            comp[v] = true;
            stack.extend(adj[v].iter().copied());
        }
        for v in 0..n {
            comp[v] = comp[rep[v]];
        }
        out.push(comp);
    }
    out
}

fn prune_strays(mesh: &mut Mesh, joints: &[Vec3]) -> usize {
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in &mesh.positions {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let slack = 0.02 * (hi - lo).length();
    let mut changed = 0;
    for si in 0..mesh.skin.len() {
        for v in 0..mesh.positions.len() {
            let p = Vec3::from(mesh.positions[v]);
            let (js, ws) = (mesh.skin[si].joints[v], mesh.skin[si].weights[v]);
            let dist = |k: usize| joints.get(js[k] as usize).map_or(f32::INFINITY, |q| q.distance(p));
            let near = (0..4).filter(|k| ws[*k] > 0.0).map(dist).fold(f32::INFINITY, f32::min);
            if !near.is_finite() {
                continue;
            }
            let mut out = ws;
            for k in 0..4 {
                if ws[k] > 0.0 && dist(k) > 2.0 * near + slack {
                    out[k] = 0.0;
                }
            }
            let sum: f32 = out.iter().sum();
            if sum > 1e-6 && out != ws {
                for w in out.iter_mut() {
                    *w /= sum;
                }
                mesh.skin[si].weights[v] = out;
                changed += 1;
            }
        }
    }
    changed
}

fn smooth_weights(mesh: &mut Mesh, region: &[bool], iterations: usize) -> usize {
    let (rep, adj) = weld(mesh);
    let n = mesh.positions.len();
    let mut rows: Vec<Vec<(u16, f32)>> = (0..n)
        .map(|v| {
            let mut m: HashMap<u16, f32> = HashMap::new();
            for set in &mesh.skin {
                if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                    for k in 0..4 {
                        if w[k] > 0.0 {
                            *m.entry(j[k]).or_default() += w[k];
                        }
                    }
                }
            }
            m.into_iter().collect()
        })
        .collect();
    let border: Vec<bool> = (0..n).map(|v| rep[v] == v && region[v] && adj[v].iter().any(|u| !region[*u])).collect();
    let free: Vec<usize> = (0..n).filter(|v| rep[*v] == *v && region[*v] && !border[*v] && !adj[*v].is_empty()).collect();
    for _ in 0..iterations {
        let mut next: Vec<(usize, Vec<(u16, f32)>)> = Vec::with_capacity(free.len());
        for &v in &free {
            let mut acc: HashMap<u16, f32> = HashMap::new();
            for &(j, w) in &rows[v] {
                *acc.entry(j).or_default() += (1.0 - SMOOTH_STEP) * w;
            }
            let k = SMOOTH_STEP / adj[v].len() as f32;
            for &u in &adj[v] {
                for &(j, w) in &rows[u] {
                    *acc.entry(j).or_default() += k * w;
                }
            }
            let mut row: Vec<(u16, f32)> = acc.into_iter().filter(|(_, w)| *w > 1e-4).collect();
            row.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            row.truncate(4);
            let sum: f32 = row.iter().map(|r| r.1).sum();
            if sum > 1e-9 {
                for r in row.iter_mut() {
                    r.1 /= sum;
                }
            }
            next.push((v, row));
        }
        for (v, row) in next {
            rows[v] = row;
        }
    }
    let mut is_free = vec![false; n];
    for &v in &free {
        is_free[v] = true;
    }
    for v in 0..n {
        if !region[v] || !is_free[rep[v]] {
            continue;
        }
        let row = rows[rep[v]].clone();
        for (si, set) in mesh.skin.iter_mut().enumerate() {
            set.joints[v] = [0; 4];
            set.weights[v] = [0.0; 4];
            if si == 0 {
                for (k, (j, w)) in row.iter().enumerate() {
                    set.joints[v][k] = *j;
                    set.weights[v][k] = *w;
                }
            }
        }
    }
    free.len()
}

fn blends(mesh: &Mesh, skin: &[Mat4], pairs: &[(Quat, Quat)], is_moved: &[bool], dqs: bool) -> (Vec<Option<Blend>>, Vec<bool>) {
    let n = mesh.positions.len();
    let mut mixed = vec![false; n];
    let out = (0..n)
        .map(|v| {
            let mut sum = Mat4::ZERO;
            let mut total = 0.0f32;
            let (mut real, mut dual_part) = (Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::from_xyzw(0.0, 0.0, 0.0, 0.0));
            let mut first: Option<Quat> = None;
            let mut moved_w = 0.0f32;
            for set in &mesh.skin {
                if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                    for k in 0..4 {
                        if w[k] > 0.0 {
                            if let Some(m) = skin.get(j[k] as usize) {
                                sum += *m * w[k];
                                total += w[k];
                                let (r, d) = pairs[j[k] as usize];
                                let sign = match first {
                                    None => {
                                        first = Some(r);
                                        1.0
                                    }
                                    Some(f) if f.dot(r) < 0.0 => -1.0,
                                    Some(_) => 1.0,
                                };
                                real += r * (w[k] * sign);
                                dual_part += d * (w[k] * sign);
                                if is_moved.get(j[k] as usize).copied().unwrap_or(false) {
                                    moved_w += w[k];
                                }
                            }
                        }
                    }
                }
            }
            mixed[v] = total > 1e-9 && moved_w / total > 0.05 && moved_w / total < 0.95;
            if total <= 1e-9 {
                return None;
            }
            let len = real.length();
            let dq = (dqs && len > 1e-9).then(|| (real * (1.0 / len), dual_part * (1.0 / len)));
            Some((sum * (1.0 / total), dq))
        })
        .collect();
    (out, mixed)
}

fn point(b: &Blend, p: Vec3) -> Vec3 {
    match &b.1 {
        Some((r, d)) => *r * p + (*d * r.conjugate() * 2.0).xyz(),
        None => b.0.transform_point3(p),
    }
}

fn vector(b: &Blend, p: Vec3) -> Vec3 {
    match &b.1 {
        Some((r, _)) => *r * p,
        None => b.0.transform_vector3(p),
    }
}

fn posed(mesh: &Mesh, bl: &[Option<Blend>]) -> Vec<[f32; 3]> {
    mesh.positions.iter().zip(bl).map(|(p, b)| b.as_ref().map_or(*p, |b| point(b, Vec3::from(*p)).to_array())).collect()
}

fn volume(pos: &[Vec3], idx: &[u32], region: &[bool]) -> f32 {
    let members: Vec<usize> = (0..pos.len()).filter(|v| region[*v]).collect();
    if members.is_empty() {
        return 0.0;
    }
    let c = members.iter().map(|v| pos[*v]).sum::<Vec3>() / members.len() as f32;
    let mut total = 0.0f64;
    for t in idx.as_chunks::<3>().0 {
        let [a, b, d] = [t[0] as usize, t[1] as usize, t[2] as usize];
        if region[a] && region[b] && region[d] {
            total += f64::from((pos[a] - c).dot((pos[b] - c).cross(pos[d] - c)).abs()) / 6.0;
        }
    }
    total as f32
}

fn flips(rest: &[Vec3], now: &[Vec3], idx: &[u32], region: &[bool]) -> usize {
    let mut n = 0;
    for t in idx.as_chunks::<3>().0 {
        let [a, b, d] = [t[0] as usize, t[1] as usize, t[2] as usize];
        if region[a] && region[b] && region[d] {
            let n0 = (rest[b] - rest[a]).cross(rest[d] - rest[a]);
            let n1 = (now[b] - now[a]).cross(now[d] - now[a]);
            if n0.dot(n1) < 0.0 {
                n += 1;
            }
        }
    }
    n
}

fn edge_stats(rest: &[Vec3], now: &[Vec3], idx: &[u32], region: &[bool]) -> [f32; 4] {
    let mut ratios = Vec::new();
    for t in idx.as_chunks::<3>().0 {
        for (a, b) in [(t[0] as usize, t[1] as usize), (t[1] as usize, t[2] as usize), (t[2] as usize, t[0] as usize)] {
            if a < b && region[a] && region[b] {
                let was = (rest[a] - rest[b]).length();
                if was > 1e-9 {
                    ratios.push((now[a] - now[b]).length() / was);
                }
            }
        }
    }
    ratios.sort_by(|a, b| a.total_cmp(b));
    [percentile(&ratios, 0.0), percentile(&ratios, 0.01), percentile(&ratios, 0.99), percentile(&ratios, 1.0)]
}

fn measure(mesh: &Mesh, region: &Region, bind: &Mat4, pos: &[[f32; 3]]) -> (f32, [f32; 4], usize, f32) {
    let rest: Vec<Vec3> = mesh.positions.iter().map(|p| bind.transform_point3(Vec3::from(*p))).collect();
    let now: Vec<Vec3> = pos.iter().map(|p| bind.transform_point3(Vec3::from(*p))).collect();
    let v0 = volume(&rest, &mesh.indices, &region.inside);
    let v1 = volume(&now, &mesh.indices, &region.inside);
    (v1, edge_stats(&rest, &now, &mesh.indices, &region.inside), flips(&rest, &now, &mesh.indices, &region.inside), v0)
}

fn score(sides: &[SideReport]) -> f32 {
    sides
        .iter()
        .map(|s| {
            let off = (s.volume_after - 1.0).abs();
            let v = 3.0 * (off - 0.1).max(0.0) + 0.1 * off;
            v + (0.6 - s.edge_after[0]).max(0.0) * 2.0 + (s.edge_after[3] - 1.6).max(0.0) + (s.edge_after[2] - 1.3).max(0.0) + s.flips_after as f32 * 0.1
        })
        .sum()
}

fn is_humanoid(doc: &Document) -> bool {
    !arm_degrees(doc).is_empty() && quad_legs(doc).is_empty()
}

pub fn run(doc: &mut Document, opts: &Bake) -> Option<Outcome> {
    let humanoid = is_humanoid(doc);
    if humanoid {
        if !needs_bake_to(doc, opts.degrees) {
            return None;
        }
    } else {
        let (p, legs) = quad_state(doc)?;
        if p.abs() <= 2.0 && legs.iter().all(|(_, t)| *t <= 3.0) {
            return None;
        }
    }
    let regions = if humanoid && opts.mode == Mode::Repose {
        let sk = doc.skeleton.as_ref()?;
        let old = doc.world_matrices();
        let first = sk.joints.first()?;
        let ref_bind = old[first.node] * Mat4::from_cols_array(&first.inverse_bind);
        find_regions(doc, &ref_bind, &old)
    } else {
        Vec::new()
    };
    if opts.axilla != Axilla::Auto || regions.is_empty() || opts.mode != Mode::Repose {
        let fixed = if opts.axilla == Axilla::Auto {
            if humanoid || opts.mode != Mode::Repose { Axilla::Off } else { Axilla::Fit }
        } else {
            opts.axilla
        };
        return run_one(doc, &Bake { axilla: fixed, ..*opts }, &regions);
    }
    let mut best: Option<(f32, Document, Outcome)> = None;
    let mut tried: Vec<(String, f32)> = Vec::new();
    let mut plain: Vec<SideReport> = Vec::new();
    for (choice, iterations) in [(Axilla::Off, 0), (Axilla::Smooth, 1), (Axilla::Smooth, 2), (Axilla::Smooth, 4), (Axilla::Smooth, 8), (Axilla::Fit, 3), (Axilla::Fit, 8), (Axilla::Ddm, 2), (Axilla::Ddm, 5), (Axilla::Ddm, 10), (Axilla::Helper, 0)] {
        let mut trial = doc.clone();
        let Some(out) = run_one(&mut trial, &Bake { axilla: choice, iterations, ..*opts }, &regions) else { continue };
        let s = score(&out.sides);
        tried.push((if iterations > 0 { format!("{}{}", choice.name(), iterations) } else { choice.name().to_string() }, s));
        if choice == Axilla::Off {
            plain = out.sides.clone();
        }
        if best.as_ref().is_none_or(|b| s < b.0 - 1e-4) {
            best = Some((s, trial, out));
        }
    }
    let (_, chosen, mut out) = best?;
    for (side, base) in out.sides.iter_mut().zip(&plain) {
        side.volume_before = base.volume_after;
        side.edge_before = base.edge_after;
        side.flips_before = base.flips_after;
    }
    out.tried = tried;
    *doc = chosen;
    Some(out)
}

fn helper_turns(doc: &Document, frame: &mut Frame, old: &[Mat4]) {
    let Some(state) = doc.ext.get(frg_helpers::KEY) else { return };
    let Some(rows) = state.get("volume").and_then(|v| v.as_array()) else { return };
    let Some(sk) = doc.skeleton.as_ref() else { return };
    let node_of = |name: &str| sk.joints.iter().find(|j| j.name == name).map(|j| j.node);
    for row in rows {
        if row.get("kind").and_then(|k| k.as_str()) != Some("shoulders") {
            continue;
        }
        let (Some(arm), Some(helper)) = (row.get("joint").and_then(|v| v.as_str()).and_then(node_of), row.get("helper").and_then(|v| v.as_str()).and_then(node_of)) else { continue };
        let rot = |m: &Mat4| m.to_scale_rotation_translation().1.normalize();
        let delta = rot(&frame.world[arm]) * rot(&old[arm]).inverse();
        let axis = doc.nodes[arm].children.iter().map(|c| old[*c].w_axis.truncate() - old[arm].w_axis.truncate()).fold(Vec3::ZERO, |a, b| if b.length() > a.length() { b } else { a }).try_normalize();
        let swing = match axis {
            Some(a) => {
                let p = a * a.dot(Vec3::new(delta.x, delta.y, delta.z));
                let twist = Quat::from_xyzw(p.x, p.y, p.z, delta.w).normalize();
                (delta * twist.inverse()).normalize()
            }
            None => delta,
        };
        let half = Quat::IDENTITY.slerp(swing, 0.5);
        frame.turn(doc, helper, old[helper].w_axis.truncate(), half);
    }
}

fn run_one(doc: &mut Document, opts: &Bake, regions: &[Region]) -> Option<Outcome> {
    let humanoid = is_humanoid(doc);
    if humanoid && opts.axilla == Axilla::Helper && opts.mode == Mode::Repose {
        let o = frg_helpers::Options { twist: [0; 4], volume: [false, false, false, true, false], ..Default::default() };
        frg_helpers::add(doc, &o).ok()?;
    }
    let sk = doc.skeleton.as_ref()?;
    let joint_nodes: Vec<usize> = sk.joints.iter().map(|j| j.node).collect();
    let ibm_old: Vec<Mat4> = sk.joints.iter().map(|j| Mat4::from_cols_array(&j.inverse_bind)).collect();
    let old = doc.world_matrices();
    let bind: Vec<Mat4> = (0..joint_nodes.len()).map(|k| old[joint_nodes[k]] * ibm_old[k]).collect();
    let before = if humanoid { arm_degrees(doc) } else { quad_state(doc)?.1 };
    let mut frame = Frame { world: old.clone(), moved: BTreeSet::new(), turned: Vec::new() };
    let mut quad = None;
    if humanoid {
        if !arm_turns(doc, opts, &mut frame) {
            return None;
        }
        if opts.axilla == Axilla::Helper && opts.mode == Mode::Repose {
            helper_turns(doc, &mut frame, &old);
        }
    } else {
        quad = Some(quad_turns(doc, &mut frame)?);
    }
    if frame.turned.is_empty() {
        return None;
    }
    let world = frame.world.clone();
    for &node in &frame.turned {
        let up = doc.nodes[node].parent.map_or(Mat4::IDENTITY, |p| world[p]);
        doc.nodes[node].set_matrix(up.inverse() * world[node]);
    }
    let is_moved: Vec<bool> = joint_nodes.iter().map(|n| frame.moved.contains(n)).collect();
    let usable = |m: &Mat4| m.determinant().abs() > 1e-12;
    let mut bind_error = 0.0f32;
    let mut new_ibm: Vec<Option<[f32; 16]>> = vec![None; joint_nodes.len()];
    for k in 0..joint_nodes.len() {
        if !is_moved[k] || !usable(&world[joint_nodes[k]]) {
            continue;
        }
        let ibm = world[joint_nodes[k]].inverse() * bind[k];
        let mut a = ibm.to_cols_array();
        a[3] = 0.0;
        a[7] = 0.0;
        a[11] = 0.0;
        a[15] = 1.0;
        let back = world[joint_nodes[k]] * Mat4::from_cols_array(&a);
        let diff = back.to_cols_array().iter().zip(bind[k].to_cols_array()).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        bind_error = bind_error.max(diff);
        new_ibm[k] = Some(a);
    }
    let reorient = opts.mode == Mode::Reorient;
    let skin: Vec<Mat4> = (0..joint_nodes.len())
        .map(|k| {
            if reorient || !is_moved[k] || !usable(&bind[k]) {
                Mat4::IDENTITY
            } else {
                bind[k].inverse() * world[joint_nodes[k]] * ibm_old[k]
            }
        })
        .collect();
    let pairs: Vec<(Quat, Quat)> = skin.iter().map(dual).collect();
    let ref_bind = (0..joint_nodes.len()).find(|k| is_moved[*k]).map_or(Mat4::IDENTITY, |k| bind[k]);
    let want_smooth = !reorient && opts.axilla == Axilla::Smooth && !regions.is_empty();
    let want_fit = !reorient && opts.axilla == Axilla::Fit && !regions.is_empty();
    let smooth_n = if opts.iterations > 0 { opts.iterations } else if want_fit { FIT_SWEEPS } else { SMOOTH_ITERATIONS };
    let ddm_pos: Option<Vec<Vec<[f32; 3]>>> = (!reorient && opts.axilla == Axilla::Ddm && !regions.is_empty()).then(|| {
        let mut probe = doc.clone();
        let back = ref_bind.inverse();
        let joints: Vec<(Option<usize>, usize)> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| (j.parent.filter(|p| *p < s.joints.len()), j.node)).collect()).unwrap_or_default();
        let locals: Vec<Mat4> = joints
            .iter()
            .map(|(parent, node)| match parent {
                Some(p) => world[joints[*p].1].inverse() * world[*node],
                None => {
                    probe.nodes[*node].parent = None;
                    back * world[*node]
                }
            })
            .collect();
        frg_drive::delta_mush(&probe, &locals, if opts.iterations > 0 { opts.iterations } else { DDM_ITERATIONS }, SMOOTH_STEP)
    });
    let (mut moved_v, mut stretch, mut shrink) = (0usize, 1.0f32, 1.0f32);
    let mut sides: Vec<SideReport> = Vec::new();
    let mut smoothed_vertices = 0usize;
    if !reorient {
        for mi in 0..doc.meshes.len() {
            if !doc.meshes[mi].skinned() {
                continue;
            }
            let mesh_regions: Vec<&Region> = regions.iter().filter(|r| r.mesh == mi).collect();
            let mut original = doc.meshes[mi].clone();
            if quad.is_some() {
                smoothed_vertices += prune_strays(&mut original, &ibm_old.iter().map(|m| m.inverse().w_axis.truncate()).collect::<Vec<_>>());
            }
            let (bl_a, mixed) = blends(&original, &skin, &pairs, &is_moved, opts.dqs);
            let pos_a = posed(&original, &bl_a);
            let mut working = original.clone();
            let mut bl_b = bl_a.clone();
            if (want_smooth || want_fit) && !mesh_regions.is_empty() {
                let mut union = vec![false; original.positions.len()];
                for r in &mesh_regions {
                    for (u, i) in union.iter_mut().zip(&r.inside) {
                        *u |= *i;
                    }
                }
                if want_smooth {
                    smoothed_vertices += smooth_weights(&mut working, &union, smooth_n);
                } else {
                    let (rep, adj) = weld(&original);
                    for r in &mesh_regions {
                        smoothed_vertices += crate::fit::fit_weights(&mut working, &r.inside, &crate::fit::Setup { skin: &skin, pairs: &pairs, dqs: opts.dqs, rep: &rep, adj: &adj, posed: &pos_a, sweeps: smooth_n });
                    }
                }
                bl_b = blends(&working, &skin, &pairs, &is_moved, opts.dqs).0;
            }
            if quad.is_some() && opts.axilla == Axilla::Fit {
                let (rep, adj) = weld(&original);
                for hot in hot_regions(&original, &pos_a, &rep, &adj) {
                    smoothed_vertices += crate::fit::fit_weights(&mut working, &hot, &crate::fit::Setup { skin: &skin, pairs: &pairs, dqs: opts.dqs, rep: &rep, adj: &adj, posed: &pos_a, sweeps: smooth_n });
                }
                bl_b = blends(&working, &skin, &pairs, &is_moved, opts.dqs).0;
            }
            let mut pos_b = posed(&working, &bl_b);
            if let Some(ddm) = ddm_pos.as_ref().and_then(|d| d.get(mi)).filter(|d| d.len() == pos_b.len()) {
                let mut mask = vec![0.0f32; pos_b.len()];
                for r in &mesh_regions {
                    for (m, w) in mask.iter_mut().zip(&r.weight) {
                        *m = m.max(*w);
                    }
                }
                for v in 0..pos_b.len() {
                    if mask[v] > 0.0 && bl_b[v].is_some() {
                        let target = Vec3::from(ddm[v]);
                        pos_b[v] = Vec3::from(pos_b[v]).lerp(target, mask[v]).to_array();
                        smoothed_vertices += 1;
                    }
                }
            }
            for r in &mesh_regions {
                let (v_a, e_a, f_a, v0) = measure(&original, r, &ref_bind, &pos_a);
                let (v_b, e_b, f_b, _) = measure(&original, r, &ref_bind, &pos_b);
                let ratio = |v: f32| if v0.abs() > 1e-12 { v / v0 } else { 1.0 };
                sides.push(SideReport { side: r.side.to_string(), vertices: r.inside.iter().filter(|x| **x).count(), radius: r.radius, volume_before: ratio(v_a), volume_after: ratio(v_b), edge_before: e_a, edge_after: e_b, flips_before: f_a, flips_after: f_b });
            }
            let mesh = &mut doc.meshes[mi];
            mesh.skin = working.skin.clone();
            for (v, b) in bl_b.iter().enumerate() {
                let Some(b) = b else { continue };
                mesh.positions[v] = pos_b[v];
                if let Some(n) = mesh.normals.get_mut(v) {
                    *n = vector(b, Vec3::from(*n)).try_normalize().unwrap_or(Vec3::Y).to_array();
                }
                for morph in mesh.morphs.iter_mut() {
                    if let Some(p) = morph.positions.get_mut(v) {
                        *p = vector(b, Vec3::from(*p)).to_array();
                    }
                    if let Some(n) = morph.normals.get_mut(v) {
                        *n = vector(b, Vec3::from(*n)).to_array();
                    }
                }
            }
            moved_v += (0..original.positions.len()).filter(|v| (Vec3::from(original.positions[*v]) - Vec3::from(mesh.positions[*v])).length() > 1e-6).count();
            for tri in original.indices.as_chunks::<3>().0 {
                for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                    let (a, b) = (a as usize, b as usize);
                    let was = (Vec3::from(original.positions[a]) - Vec3::from(original.positions[b])).length();
                    if was < 1e-6 {
                        continue;
                    }
                    let ratio = (Vec3::from(mesh.positions[a]) - Vec3::from(mesh.positions[b])).length() / was;
                    stretch = stretch.max(ratio);
                    if mixed[a] || mixed[b] {
                        shrink = shrink.min(ratio);
                    }
                }
            }
        }
    }
    let skeleton = doc.skeleton.as_mut()?;
    for (j, a) in skeleton.joints.iter_mut().zip(new_ibm) {
        if let Some(a) = a {
            j.inverse_bind = a;
        }
    }
    let after = if humanoid { arm_degrees(doc) } else { quad_state(doc)?.1 };
    let text = |rows: &[(String, f32)]| rows.iter().map(|(s, d)| format!("{s} {d:.0}")).collect::<Vec<_>>().join(", ");
    let word = if !humanoid {
        "the quadruped reference pose".to_string()
    } else if opts.degrees > 0.0 {
        format!("an A pose of {:.0} degrees", opts.degrees)
    } else {
        "a T pose".to_string()
    };
    let what = if humanoid { "arms off horizontal in degrees" } else { "legs off vertical in degrees" };
    let tail = if reorient { "the mesh was not changed, joints were turned and their inverse bind matrices recomputed" } else { "skin weights and shapes were kept except in the axilla and the open character is unchanged" };
    let note = format!("baked {word} into the exported copy, {what} from ({}) to ({}); {tail}", text(&before), text(&after));
    Some(Outcome { note, before, after, moved: moved_v, max_edge_stretch: stretch, armpit_ratio: shrink, mode: opts.mode, axilla_mode: if reorient || (regions.is_empty() && (humanoid || opts.axilla != Axilla::Fit)) { Axilla::Off } else { opts.axilla }, axilla_vertices: smoothed_vertices, axilla_iterations: match opts.axilla { Axilla::Smooth | Axilla::Fit => smooth_n, Axilla::Ddm => if opts.iterations > 0 { opts.iterations } else { DDM_ITERATIONS }, _ => 0 }, sides, quad, bind_error, tried: Vec::new() })
}
