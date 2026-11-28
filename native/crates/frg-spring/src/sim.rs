use frg_core::Document;
use frg_drive::Skel;
use glam::{Mat3, Mat4, Quat, Vec3};

use crate::model::{self, Shape};

pub(crate) const FIXED_STEP: f32 = 1.0 / 60.0;
const MAX_STEP: f32 = 0.05;

enum Hull {
    Sphere { offset: Vec3, radius: f32 },
    Capsule { offset: Vec3, tail: Vec3, radius: f32 },
}

struct ColliderPlan {
    joint: usize,
    hull: Hull,
}

struct Pair {
    head: usize,
    tail: usize,
    axis: Vec3,
    length: f32,
    rest_q: Quat,
    rest_s: Vec3,
    rest_t: Vec3,
    hit: f32,
    stiffness: f32,
    gravity: Vec3,
    drag: f32,
    min_len: f32,
    max_len: f32,
    relax: f32,
    prev: Vec3,
    cur: Vec3,
}

struct GridPlan {
    name: String,
    chains: Vec<usize>,
    links: Vec<(usize, usize)>,
    rest: Vec<Vec<f32>>,
    k: f32,
    iterations: usize,
    worst: f32,
    peak: f32,
    passes: usize,
}

const SIDEWAYS_GOAL: f32 = 0.035;
const MAX_PASSES: usize = 16;
const RESCUE_PASSES: usize = 48;

struct ChainPlan {
    name: String,
    center: Option<usize>,
    pairs: Vec<Pair>,
    colliders: Vec<usize>,
    ready: bool,
}

struct Plan {
    epoch: u64,
    skel: Skel,
    slot: Vec<usize>,
    chains: Vec<ChainPlan>,
    colliders: Vec<ColliderPlan>,
    grids: Vec<GridPlan>,
}

#[derive(Debug, Clone, Copy)]
pub struct Driven {
    pub joint: usize,
    pub local: Mat4,
    pub angle: f32,
    pub stretch: f32,
}

#[derive(Default)]
pub struct Sim {
    plan: Option<Plan>,
    last_dt: f32,
    steps: u64,
}

impl std::fmt::Debug for Sim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sim").field("chains", &self.plan.as_ref().map_or(0, |p| p.chains.len())).field("steps", &self.steps).finish()
    }
}

fn rot_of(m: &Mat4) -> Quat {
    let x = m.x_axis.truncate().normalize_or_zero();
    let y = m.y_axis.truncate().normalize_or_zero();
    let z = m.z_axis.truncate().normalize_or_zero();
    if x == Vec3::ZERO || y == Vec3::ZERO || z == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

fn vec3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32)
}

fn build(doc: &Document, epoch: u64, old: Option<Plan>) -> Result<Plan, String> {
    let cfg = model::load(doc);
    model::validate(doc, &cfg)?;
    let skel = Skel::new(doc).ok_or("the skeleton is missing or malformed")?;
    let rest_world = skel.world(&skel.rest);
    let mut slot = vec![0usize; skel.len()];
    for (k, j) in skel.order.iter().enumerate() {
        slot[*j] = k;
    }
    let index = |n: &str| skel.find(n).ok_or_else(|| format!("joint {n} is not in the skeleton"));
    let mut colliders = Vec::new();
    for c in &cfg.colliders {
        let hull = match &c.shape {
            Shape::Sphere { offset, radius } => Hull::Sphere { offset: vec3(*offset), radius: *radius as f32 },
            Shape::Capsule { offset, tail, radius } => Hull::Capsule { offset: vec3(*offset), tail: vec3(*tail), radius: *radius as f32 },
        };
        colliders.push(ColliderPlan { joint: index(&c.joint)?, hull });
    }
    let mut chains = Vec::new();
    for s in &cfg.springs {
        let joints: Vec<usize> = s.joints.iter().map(|j| index(&j.joint)).collect::<Result<_, _>>()?;
        let jiggle = cfg.jiggle.iter().find(|j| j.name == s.name);
        let mut pairs = Vec::new();
        for (k, def) in s.joints.iter().enumerate().take(joints.len() - 1) {
            let (head, tail) = (joints[k], joints[k + 1]);
            let hp = rest_world[head].w_axis.truncate();
            let tp = rest_world[tail].w_axis.truncate();
            let length = (tp - hp).length();
            let axis = rest_world[head].inverse().transform_point3(tp).normalize_or_zero();
            if length < 1e-9 || axis == Vec3::ZERO {
                return Err(format!("joints {} and {} of spring {} sit at the same place", def.joint, s.joints[k + 1].joint, s.name));
            }
            let (rest_s, rest_q, rest_t) = skel.rest[head].to_scale_rotation_translation();
            let gdir = vec3(def.gravity_dir).normalize_or_zero();
            pairs.push(Pair {
                head,
                tail,
                axis,
                length,
                rest_q: rest_q.normalize(),
                rest_s,
                rest_t,
                hit: def.hit_radius as f32,
                stiffness: def.stiffness as f32,
                gravity: gdir * def.gravity_power as f32,
                drag: def.drag_force as f32,
                min_len: length * (1.0 - jiggle.map_or(0.0, |j| j.max_squish as f32)),
                max_len: length * (1.0 + jiggle.map_or(0.0, |j| j.max_stretch as f32)),
                relax: if jiggle.is_some() { 0.9 } else { 1.0 },
                prev: Vec3::ZERO,
                cur: Vec3::ZERO,
            });
        }
        let mut listed: Vec<usize> = Vec::new();
        for g in cfg.collider_groups.iter().filter(|g| s.collider_groups.contains(&g.name)) {
            for n in &g.colliders {
                if let Some(ci) = cfg.colliders.iter().position(|c| &c.name == n) {
                    if !listed.contains(&ci) {
                        listed.push(ci);
                    }
                }
            }
        }
        let center = match &s.center {
            Some(c) => Some(index(c)?),
            None => None,
        };
        let mut chain = ChainPlan { name: s.name.clone(), center, pairs, colliders: listed, ready: false };
        if let Some(before) = old.as_ref().and_then(|o| o.chains.iter().find(|c| c.name == chain.name)) {
            let same = before.center == chain.center && before.ready && before.pairs.len() == chain.pairs.len() && before.pairs.iter().zip(&chain.pairs).all(|(a, b)| a.head == b.head && a.tail == b.tail);
            if same {
                for (b, a) in chain.pairs.iter_mut().zip(&before.pairs) {
                    b.prev = a.prev;
                    b.cur = a.cur;
                }
                chain.ready = true;
            }
        }
        chains.push(chain);
    }
    let mut grids = Vec::new();
    for g in &cfg.grids {
        let members: Vec<usize> = g.chains.iter().filter_map(|n| chains.iter().position(|c| &c.name == n)).collect();
        let m = members.len();
        if m < 2 {
            continue;
        }
        let mut links: Vec<(usize, usize)> = (0..m - 1).map(|i| (i, i + 1)).collect();
        if g.closed && m >= 3 {
            links.push((m - 1, 0));
        }
        let tail = |c: usize, level: usize| chains[members[c]].pairs.get(level).map(|p| rest_world[p.tail].w_axis.truncate());
        let levels = members.iter().map(|c| chains[*c].pairs.len()).max().unwrap_or(0);
        let rest: Vec<Vec<f32>> = links.iter().map(|(a, b)| (0..levels).map(|l| tail(*a, l).zip(tail(*b, l)).map_or(0.0, |(x, y)| x.distance(y))).collect()).collect();
        let n_s = g.iterations.max(1) as f32;
        grids.push(GridPlan { name: g.name.clone(), chains: members, links, rest, k: 1.0 - (1.0 - g.stiffness as f32).powf(1.0 / n_s), iterations: g.iterations.max(1) as usize, worst: 0.0, peak: 0.0, passes: 0 });
    }
    Ok(Plan { epoch, skel, slot, chains, colliders, grids })
}

fn spread(links: &[(usize, usize)], rest: &[Vec<f32>], level: usize, preds: &[Option<Pred>], at: impl Fn(usize) -> Vec3) -> f32 {
    let mut worst = 0.0f32;
    for (li, (a, b)) in links.iter().enumerate() {
        if preds[*a].is_none() || preds[*b].is_none() {
            continue;
        }
        let want = rest[li][level];
        if want > 1e-9 {
            worst = worst.max((at(*a).distance(at(*b)) / want - 1.0).abs());
        }
    }
    worst
}

fn refresh(skel: &Skel, slot: &[usize], locals: &[Mat4], w: &mut [Mat4], dirty: &mut [bool], from: usize) {
    dirty.iter_mut().for_each(|d| *d = false);
    let up = skel.parent[from].map_or(skel.root[from], |p| w[p]);
    w[from] = up * locals[from];
    dirty[from] = true;
    for &k in &skel.order[slot[from] + 1..] {
        if let Some(p) = skel.parent[k] {
            if dirty[p] {
                dirty[k] = true;
                w[k] = w[p] * locals[k];
            }
        }
    }
}

fn push_out(hull: &Hull, world: &Mat4, point: Vec3, radius: f32) -> Option<(Vec3, f32)> {
    let delta = match hull {
        Hull::Sphere { offset, .. } => point - world.transform_point3(*offset),
        Hull::Capsule { offset, tail, .. } => {
            let a = world.transform_point3(*offset);
            let ab = world.transform_point3(*tail) - a;
            let mut d = point - a;
            let dot = ab.dot(d);
            let sq = ab.length_squared();
            if dot >= 0.0 && sq > 0.0 {
                d -= if dot > sq { ab } else { ab * (dot / sq) };
            }
            d
        }
    };
    let r = match hull {
        Hull::Sphere { radius, .. } | Hull::Capsule { radius, .. } => *radius,
    };
    let dir = delta.try_normalize()?;
    Some((dir, delta.length() - r - radius))
}

struct Pred {
    pos: Vec3,
    rest_world: Mat4,
    next: Vec3,
}

fn ready(chain: &mut ChainPlan, w: &[Mat4], cinv: &Mat4) {
    if !chain.ready {
        for p in chain.pairs.iter_mut() {
            let at = cinv.transform_point3(w[p.tail].w_axis.truncate());
            p.cur = at;
            p.prev = at;
        }
        chain.ready = true;
    }
}

fn predict(p: &Pair, cm: &Mat4, w: &[Mat4], skel: &Skel, dt: f32, vel: f32) -> Pred {
    let parent_w = skel.parent[p.head].map_or(skel.root[p.head], |q| w[q]);
    let rest_world = parent_w * skel.rest[p.head];
    let pos = rest_world.w_axis.truncate();
    let cur = cm.transform_point3(p.cur);
    let prev = cm.transform_point3(p.prev);
    let inertia = (cur - prev) * vel * (1.0 - p.drag).powf(dt * 60.0);
    let stiffness = dt * (rot_of(&parent_w) * p.rest_q * p.axis) * p.stiffness;
    let external = dt * p.gravity;
    Pred { pos, rest_world, next: cur + inertia + stiffness + external }
}

fn along(p: &Pair, pr: &Pred, v: Vec3) -> Vec3 {
    let dir = v.try_normalize().unwrap_or(pr.rest_world.transform_vector3(p.axis).normalize_or_zero());
    let len = p.length + (v.length().clamp(p.min_len, p.max_len) - p.length) * p.relax;
    pr.pos + dir * len
}

fn settle(p: &Pair, pr: &Pred, from: Vec3, listed: &[usize], colliders: &[ColliderPlan], w: &[Mat4]) -> Vec3 {
    let mut next = along(p, pr, from - pr.pos);
    for &ci in listed {
        let c = &colliders[ci];
        if let Some((dir, dist)) = push_out(&c.hull, &w[c.joint], next, p.hit) {
            if dist < 0.0 {
                next = along(p, pr, next - dir * dist - pr.pos);
            }
        }
    }
    if !next.is_finite() {
        next = pr.pos + pr.rest_world.transform_vector3(p.axis).normalize_or_zero() * p.length;
    }
    next
}

#[allow(clippy::too_many_arguments)]
fn commit(skel: &Skel, slot: &[usize], locals: &mut [Mat4], w: &mut [Mat4], dirty: &mut [bool], p: &mut Pair, pr: &Pred, next: Vec3, cinv: &Mat4, out: &mut Vec<Driven>) {
    p.prev = p.cur;
    p.cur = cinv.transform_point3(next);
    let to = pr.rest_world.inverse().transform_point3(next).normalize_or_zero();
    let q = if to == Vec3::ZERO { p.rest_q } else { (p.rest_q * Quat::from_rotation_arc(p.axis, to)).normalize() };
    let flexible = p.max_len > p.length || p.min_len < p.length;
    let ratio = if flexible { (next - pr.pos).length() / p.length } else { 1.0 };
    let scale = if flexible { p.rest_s * (Vec3::ONE + (ratio - 1.0) * p.axis.abs()) } else { p.rest_s };
    locals[p.head] = Mat4::from_scale_rotation_translation(scale, q, p.rest_t);
    refresh(skel, slot, locals, w, dirty, p.head);
    out.push(Driven { joint: p.head, local: locals[p.head], angle: p.rest_q.angle_between(q).to_degrees(), stretch: ratio });
}

impl Sim {
    pub fn reset(&mut self) {
        self.plan = None;
        self.last_dt = 0.0;
    }

    pub fn active(&self) -> bool {
        self.plan.as_ref().is_some_and(|p| !p.chains.is_empty())
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn sideways(&self) -> Vec<(String, f32, f32, usize)> {
        self.plan.as_ref().map(|p| p.grids.iter().map(|g| (g.name.clone(), g.worst * 100.0, g.peak * 100.0, g.passes)).collect()).unwrap_or_default()
    }

    pub fn step(&mut self, doc: &Document, epoch: u64, pose: &[Mat4], dt: f32, reset: bool) -> Result<Vec<Driven>, String> {
        if reset {
            self.reset();
        }
        if self.plan.as_ref().is_none_or(|p| p.epoch != epoch) {
            let old = self.plan.take();
            self.plan = Some(build(doc, epoch, old)?);
        }
        let Some(plan) = self.plan.as_mut() else { return Ok(Vec::new()) };
        if plan.chains.is_empty() {
            return Ok(Vec::new());
        }
        let Plan { skel, slot, chains, colliders, grids, .. } = plan;
        let n = skel.len();
        if pose.len() != n {
            return Err(format!("locals holds {} matrices but the skeleton has {n} joints", pose.len()));
        }
        let dt = if dt.is_finite() { dt.clamp(1e-4, MAX_STEP) } else { FIXED_STEP };
        let vel = if self.last_dt > 0.0 { dt / self.last_dt } else { 1.0 };
        self.last_dt = dt;
        let mut locals = pose.to_vec();
        for chain in chains.iter() {
            for p in &chain.pairs {
                locals[p.head] = skel.rest[p.head];
            }
        }
        let mut w = skel.world(&locals);
        let mut dirty = vec![false; n];
        let mut out = Vec::new();
        let mut in_grid = vec![false; chains.len()];
        for g in grids.iter() {
            for c in &g.chains {
                in_grid[*c] = true;
            }
        }
        for (ci, chain) in chains.iter_mut().enumerate() {
            if in_grid[ci] {
                continue;
            }
            let cm = chain.center.map_or(Mat4::IDENTITY, |c| w[c]);
            let cinv = cm.inverse();
            ready(chain, &w, &cinv);
            let ChainPlan { pairs, colliders: listed, .. } = chain;
            for p in pairs.iter_mut() {
                let pr = predict(p, &cm, &w, skel, dt, vel);
                let next = settle(p, &pr, pr.next, listed, colliders, &w);
                commit(skel, slot, &mut locals, &mut w, &mut dirty, p, &pr, next, &cinv, &mut out);
            }
        }
        for g in grids.iter_mut() {
            let m = g.chains.len();
            let (mut worst, mut deepest) = (0.0f32, 0usize);
            let mut frames: Vec<(Mat4, Mat4)> = Vec::with_capacity(m);
            for &ci in &g.chains {
                let chain = &mut chains[ci];
                let cm = chain.center.map_or(Mat4::IDENTITY, |c| w[c]);
                let cinv = cm.inverse();
                ready(chain, &w, &cinv);
                frames.push((cm, cinv));
            }
            let levels = g.chains.iter().map(|c| chains[*c].pairs.len()).max().unwrap_or(0);
            for level in 0..levels {
                let preds: Vec<Option<Pred>> = g.chains.iter().enumerate().map(|(k, ci)| chains[*ci].pairs.get(level).map(|p| predict(p, &frames[k].0, &w, skel, dt, vel))).collect();
                let mut nexts: Vec<Vec3> = preds.iter().map(|p| p.as_ref().map_or(Vec3::ZERO, |p| p.next)).collect();
                let mut pass = 0usize;
                loop {
                    pass += 1;
                    let pull = if pass > MAX_PASSES { 1.0 } else { g.k };
                    for (li, (a, b)) in g.links.iter().enumerate() {
                        let (Some(_), Some(_)) = (&preds[*a], &preds[*b]) else { continue };
                        let d = nexts[*a] - nexts[*b];
                        let dist = d.length();
                        if dist < 1e-9 {
                            continue;
                        }
                        let corr = d / dist * ((dist - g.rest[li][level]) * 0.5 * pull);
                        nexts[*a] -= corr;
                        nexts[*b] += corr;
                    }
                    for k in 0..m {
                        if let Some(pr) = &preds[k] {
                            nexts[k] = along(&chains[g.chains[k]].pairs[level], pr, nexts[k] - pr.pos);
                        }
                    }
                    if pass >= g.iterations && (pass >= MAX_PASSES + RESCUE_PASSES || spread(&g.links, &g.rest, level, &preds, |k| nexts[k]) <= SIDEWAYS_GOAL) {
                        break;
                    }
                }
                deepest = deepest.max(pass);
                for k in 0..m {
                    let Some(pr) = &preds[k] else { continue };
                    let ChainPlan { pairs, colliders: listed, .. } = &mut chains[g.chains[k]];
                    let p = &mut pairs[level];
                    let next = settle(p, pr, nexts[k], listed, colliders, &w);
                    commit(skel, slot, &mut locals, &mut w, &mut dirty, p, pr, next, &frames[k].1, &mut out);
                }
                let tails: Vec<Option<Vec3>> = g.chains.iter().map(|ci| chains[*ci].pairs.get(level).map(|p| w[p.tail].w_axis.truncate())).collect();
                worst = worst.max(spread(&g.links, &g.rest, level, &preds, |k| tails[k].unwrap_or(Vec3::ZERO)));
            }
            g.worst = worst;
            g.peak = g.peak.max(worst);
            g.passes = deepest;
        }
        self.steps += 1;
        Ok(out)
    }
}
