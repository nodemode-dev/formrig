use std::collections::HashMap;

use frg_core::{Clip, Document};
use glam::{Mat4, Quat, Vec3};

use crate::fingers::{self, Finger};
use crate::foot::{self, Roll};
use crate::ik::{self, Params};
use crate::model::{Control, LimbRec, Rig};
use crate::pose::{motion, quat_of, rigid, rot_of, Pose};
use crate::spine;

#[derive(Default, Clone)]
pub struct Over {
    pub t: Option<[f32; 3]>,
    pub r: Option<[f32; 4]>,
    pub attrs: Vec<(String, f32)>,
    pub space: Option<String>,
}

pub struct Input<'a> {
    pub over: &'a HashMap<String, Over>,
    pub clip: Option<(&'a Clip, f32)>,
    pub joints: &'a [(usize, Quat)],
}

pub struct CtlOut {
    pub name: String,
    pub world: Mat4,
    pub frame: Mat4,
}

#[derive(Clone)]
pub struct Detail {
    pub space_m: Mat4,
    pub p: Vec3,
    pub base_pos: Vec3,
    pub base_rot: Quat,
    pub foot: Mat4,
}

pub struct Solved {
    pub pose: Pose,
    pub base: Pose,
    pub nodes: Vec<usize>,
    pub locals: Vec<Mat4>,
    pub controls: Vec<CtlOut>,
    pub detail: HashMap<String, Detail>,
}

pub struct Vals<'a> {
    pub over: &'a HashMap<String, Over>,
}

impl Vals<'_> {
    pub fn t(&self, c: &Control) -> Vec3 {
        Vec3::from(self.over.get(&c.name).and_then(|o| o.t).unwrap_or(c.t))
    }

    pub fn r(&self, c: &Control) -> Quat {
        quat_of(self.over.get(&c.name).and_then(|o| o.r).unwrap_or(c.r))
    }

    pub fn a(&self, c: &Control, name: &str, default: f32) -> f32 {
        if let Some(v) = self.over.get(&c.name).and_then(|o| o.attrs.iter().find(|a| a.0 == name)) {
            return v.1;
        }
        c.attr(name).unwrap_or(default)
    }

    pub fn space<'b>(&'b self, c: &'b Control) -> &'b str {
        self.over.get(&c.name).and_then(|o| o.space.as_deref()).unwrap_or(&c.space)
    }
}

struct Attrs {
    stretch: f32,
    soft: f32,
    roll: Roll,
    toe_bend: f32,
}

struct Run<'a> {
    doc: &'a Document,
    rig: &'a Rig,
    v: Vals<'a>,
    base: &'a Pose,
    cur: &'a mut Pose,
    names: HashMap<&'a str, usize>,
    motions: HashMap<String, Mat4>,
    mm: Mat4,
    outs: Vec<CtlOut>,
    detail: HashMap<String, Detail>,
}

fn joint_motion(cur: &Pose, base: &Pose, node: usize) -> Mat4 {
    cur.w[node] * base.w[node].inverse()
}

impl<'a> Run<'a> {
    fn node(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    fn space_m(&self, space: &str, limb: &str) -> Mat4 {
        match space {
            "world" => Mat4::IDENTITY,
            "master" => self.mm,
            "ik" => self.motions.get(&format!("{limb}:ik")).copied().unwrap_or(Mat4::IDENTITY),
            n => {
                if let Some(m) = self.motions.get(n) {
                    *m
                } else if let Some(&node) = self.names.get(n) {
                    joint_motion(self.cur, self.base, node)
                } else {
                    Mat4::IDENTITY
                }
            }
        }
    }

    fn anchored(&self, c: &Control, node: usize, pivot: Vec3) -> (Vec3, Vec3, Quat) {
        match &c.anchor {
            Some(a) if self.v.space(c) == "world" => (Vec3::from(a.p), Vec3::from(a.pos), quat_of(a.rot)),
            _ => (pivot, self.base.pos(node), self.base.wq[node]),
        }
    }

    fn place(&mut self, c: &Control, node: usize, pivot: Vec3) -> (Mat4, Vec3, Quat) {
        let space_m = self.space_m(self.v.space(c), &c.limb);
        let (p, bpos, brot) = self.anchored(c, node, pivot);
        let x = motion(space_m, p, self.v.t(c), self.v.r(c));
        self.outs.push(CtlOut { name: c.name.clone(), world: x * Mat4::from_translation(p), frame: space_m * Mat4::from_translation(p) });
        self.detail.insert(c.name.clone(), Detail { space_m, p, base_pos: bpos, base_rot: brot, foot: Mat4::IDENTITY });
        (x, x.transform_point3(bpos), rot_of(&x) * brot)
    }

    fn floor_origin(&self, hips: Option<usize>) -> Vec3 {
        let sk = self.doc.skeleton.as_ref();
        let low = sk.map(|s| s.joints.iter().map(|j| self.base.pos(j.node).y).fold(f32::INFINITY, f32::min)).unwrap_or(0.0);
        let h = hips.map(|n| self.base.pos(n)).unwrap_or(Vec3::ZERO);
        Vec3::new(h.x, if low.is_finite() { low } else { 0.0 }, h.z)
    }

    fn body_forward(&self, hips: Option<usize>, tip: Option<usize>) -> Vec3 {
        if let (Some(h), Some(t)) = (hips, tip) {
            let d = self.base.pos(t) - self.base.pos(h);
            let flat = Vec3::new(d.x, 0.0, d.z);
            if flat.length() > 0.3 * d.length() {
                return flat.normalize();
            }
        }
        Vec3::Z
    }

    fn go(&mut self) {
        let rig = self.rig;
        let spine_limb = rig.limbs.iter().find(|l| l.kind == "spine");
        let hips = spine_limb.and_then(|l| l.joints.first()).and_then(|n| self.node(n));
        let chain: Vec<usize> = spine_limb.map(|l| l.joints.iter().skip(1).filter_map(|n| self.node(n)).collect()).unwrap_or_default();
        let root_c = rig.controls.iter().find(|c| c.kind == "root");
        let root_node = root_c.and_then(|c| self.node(&c.joint));
        let p0 = self.floor_origin(hips);
        self.mm = Mat4::IDENTITY;
        if let Some(c) = rig.control("master") {
            self.mm = motion(Mat4::IDENTITY, p0, self.v.t(c), self.v.r(c));
            self.outs.push(CtlOut { name: c.name.clone(), world: self.mm * Mat4::from_translation(p0), frame: Mat4::from_translation(p0) });
        }
        self.motions.insert("root".into(), self.mm);
        for k in ["hips", "chest", "head"] {
            self.motions.insert(k.into(), Mat4::IDENTITY);
        }
        self.apply_fk();
        self.cur.fk();
        let sk = self.doc.skeleton.as_ref();
        if let Some(sk) = sk {
            let mm = self.mm;
            for j in sk.joints.iter().filter(|j| j.parent.is_none()) {
                if Some(j.node) == hips || Some(j.node) == root_node {
                    continue;
                }
                let pos = mm.transform_point3(self.cur.pos(j.node));
                let rot = rot_of(&mm) * self.cur.wq[j.node];
                self.cur.set_world(j.node, pos, rot);
            }
            self.cur.fk();
        }
        if let (Some(c), Some(n)) = (root_c, root_node) {
            let (_, pos, rot) = self.place(c, n, self.base.pos(n));
            self.cur.set_world(n, pos, rot);
            self.cur.fk();
            self.motions.insert("root".into(), joint_motion(self.cur, self.base, n));
        }
        if let (Some(c), Some(n)) = (rig.controls.iter().find(|c| c.kind == "hips"), hips) {
            let (_, pos, rot) = self.place(c, n, self.base.pos(n));
            self.cur.set_world(n, pos, rot);
            self.cur.fk();
            self.motions.insert("hips".into(), joint_motion(self.cur, self.base, n));
        } else if let Some(n) = hips {
            self.motions.insert("hips".into(), joint_motion(self.cur, self.base, n));
        }
        let chest = rig.controls.iter().find(|c| c.kind == "chest");
        if let (Some(c), Some(h), Some(&tip)) = (chest, hips, chain.last()) {
            let (_, pos, rot) = self.place(c, tip, self.base.pos(tip));
            spine::spline(self.cur, self.base, h, &chain, pos, rot);
        }
        if let Some(&tip) = chain.last() {
            self.motions.insert("chest".into(), joint_motion(self.cur, self.base, tip));
        } else if let Some(m) = self.motions.get("hips").copied() {
            self.motions.insert("chest".into(), m);
        }
        self.follow();
        self.hands();
        self.limbs(hips, chain.last().copied());
    }

    fn apply_fk(&mut self) {
        let rig = self.rig;
        for c in rig.controls.iter().filter(|c| c.is_fk() && c.kind != "chain") {
            if let Some(n) = self.node(&c.joint) {
                self.cur.q[n] = (self.base.q[n] * self.v.r(c)).normalize();
            }
        }
        for limb in rig.limbs.iter().filter(|l| l.kind == "tail" || l.kind == "tentacle") {
            let nodes: Vec<usize> = limb.joints.iter().filter_map(|n| self.node(n)).collect();
            let rots: Vec<(f32, Quat)> = rig
                .of_limb(&limb.id, "chain")
                .map(|c| (if c.of <= 1 { 0.5 } else { c.index as f32 / (c.of - 1) as f32 }, self.v.r(c)))
                .collect();
            spine::spread(self.cur, self.base, &nodes, &rots);
        }
    }

    fn follow(&mut self) {
        let rig = self.rig;
        let mut picks: Vec<&Control> = Vec::new();
        if let Some(c) = rig.controls.iter().find(|c| c.kind == "neck" && c.index <= 1) {
            picks.push(c);
        }
        if let Some(c) = rig.controls.iter().find(|c| c.kind == "head") {
            picks.push(c);
        }
        for c in picks {
            let f = self.v.a(c, "follow", 1.0).clamp(0.0, 1.0);
            let Some(n) = self.node(&c.joint) else { continue };
            if f < 0.999 {
                let par = self.cur.parent[n].map(|p| self.base.wq[p]).unwrap_or(Quat::IDENTITY);
                let reference = par * self.cur.q[n];
                let target = reference.slerp(self.cur.wq[n], f);
                self.cur.set_world_rot(n, target);
                self.cur.fk();
            }
            if c.kind == "head" {
                self.motions.insert("head".into(), joint_motion(self.cur, self.base, n));
            }
        }
    }

    fn hands(&mut self) {
        let rig = self.rig;
        for limb in rig.limbs.iter().filter(|l| !l.fingers.is_empty()) {
            let Some(hand) = limb.joints.last().and_then(|n| self.node(n)) else { continue };
            let props = rig.of_limb(&limb.id, "props").next();
            let fingers: Vec<Finger> = limb
                .fingers
                .iter()
                .map(|f| Finger { name: f.name.clone(), nodes: f.joints.iter().filter_map(|n| self.node(n)).collect(), thumb: f.thumb })
                .collect();
            let drive = fingers::Drive {
                curl: props.map_or(0.0, |p| self.v.a(p, "curl", 0.0)),
                spread: props.map_or(0.0, |p| self.v.a(p, "spread", 0.0)),
                fist: props.map_or(0.0, |p| self.v.a(p, "fist", 0.0)),
            };
            let fk_of: HashMap<usize, Quat> = rig.controls.iter().filter(|c| c.kind == "finger" && c.limb == limb.id).filter_map(|c| self.node(&c.joint).map(|n| (n, self.v.r(c)))).collect();
            let per = |name: &str| props.map_or(0.0, |p| self.v.a(p, &format!("curl_{name}"), 0.0));
            fingers::apply(self.cur, self.base, hand, &fingers, &drive, &per, &|n| fk_of.get(&n).copied().unwrap_or(Quat::IDENTITY));
        }
        self.cur.fk();
    }

    fn pole_base(&self, limb: &LimbRec, nodes: &[usize], forward: Vec3) -> Vec3 {
        let (a, b, c) = (self.base.pos(nodes[0]), self.base.pos(nodes[1]), self.base.pos(nodes[nodes.len() - 1]));
        let len = (self.base.pos(nodes[1]) - a).length() + (c - b).length();
        let dir = ik::bend_dir(a, b, c, 0.02).unwrap_or(match limb.kind.as_str() {
            "arm" | "foreleg" => -forward,
            _ => forward,
        });
        b + dir * 0.6 * len
    }

    fn limbs(&mut self, hips: Option<usize>, chest: Option<usize>) {
        let rig = self.rig;
        let forward = self.body_forward(hips, chest);
        for limb in rig.limbs.iter().filter(|l| matches!(l.kind.as_str(), "arm" | "leg" | "foreleg" | "hindleg")) {
            let Some(ikc) = rig.of_limb(&limb.id, "ik").next() else { continue };
            let nodes: Vec<usize> = limb.joints.iter().filter_map(|n| self.node(n)).collect();
            if nodes.len() < 3 {
                continue;
            }
            let props = rig.of_limb(&limb.id, "props").next();
            let pole_c = rig.of_limb(&limb.id, "pole").next();
            let end = nodes[nodes.len() - 1];
            let toes = limb.toes.as_deref().and_then(|n| self.node(n));
            let tip = limb.tip.as_deref().and_then(|n| self.node(n));
            let get = |n: &str, d: f32| props.map_or(d, |p| self.v.a(p, n, d));
            let w = get("ik", 0.0).clamp(0.0, 1.0);
            let attr = Attrs {
                stretch: get("stretch", 0.0).clamp(0.0, 1.0),
                soft: get("soft", 0.0).clamp(0.0, 0.9),
                roll: Roll { roll: get("roll", 0.0), brk: get("roll_break", 35.0), bank: get("bank", 0.0), heel_twist: get("heel_twist", 0.0), toe_twist: get("toe_twist", 0.0) },
                toe_bend: get("toe_bend", 0.0),
            };
            let geom = toes.map(|t| foot::geom(self.base.pos(end), Some(self.base.pos(t)), tip.map(|x| self.base.pos(x)), forward));
            let bend_pivot = self.base.pos(end);
            let pivot = geom.as_ref().map_or(bend_pivot, |g| Vec3::new(bend_pivot.x, g.floor, bend_pivot.z));
            let (x, pos_t0, rot_t0) = self.place(ikc, end, pivot);
            let (fm, tm) = match &geom {
                Some(g) => foot::matrices(g, &attr.roll),
                None => (Mat4::IDENTITY, Mat4::IDENTITY),
            };
            if let Some(d) = self.detail.get_mut(&ikc.name) {
                d.foot = fm;
            }
            self.motions.insert(format!("{}:ik", limb.id), x);
            let e = x * fm;
            let (bpos, brot) = (self.detail[&ikc.name].base_pos, self.detail[&ikc.name].base_rot);
            let _ = (pos_t0, rot_t0);
            let target = e.transform_point3(bpos);
            let end_rot = rot_of(&e) * brot;
            let pole_b = self.pole_base(limb, &nodes, forward);
            let pole_t = match pole_c {
                Some(pc) => {
                    let sm = self.space_m(self.v.space(pc), &limb.id);
                    let p = match &pc.anchor {
                        Some(an) if self.v.space(pc) == "world" => Vec3::from(an.p),
                        _ => pole_b,
                    };
                    self.outs.push(CtlOut { name: pc.name.clone(), world: sm * Mat4::from_translation(p + self.v.t(pc)), frame: sm * Mat4::from_translation(p) });
                    self.detail.insert(pc.name.clone(), Detail { space_m: sm, p, base_pos: p, base_rot: Quat::IDENTITY, foot: Mat4::IDENTITY });
                    sm.transform_point3(p + self.v.t(pc))
                }
                None => x.transform_point3(pole_b),
            };
            if w <= 1e-3 {
                continue;
            }
            let mut touched: Vec<usize> = nodes.clone();
            touched.extend(toes);
            let fk_q: Vec<Quat> = touched.iter().map(|&n| self.cur.q[n]).collect();
            for &n in &touched {
                self.cur.q[n] = self.base.q[n];
                self.cur.t[n] = self.base.t[n];
            }
            self.cur.fk();
            ik::two_bone(self.cur, &nodes, target, end_rot, pole_t, Params { stretch: attr.stretch, soft: attr.soft });
            if let (Some(tn), Some(g)) = (toes, &geom) {
                let tw = rot_of(&(x * tm)) * self.base.wq[tn];
                let bend = Quat::from_axis_angle(rot_of(&x) * g.side, attr.toe_bend.to_radians());
                let fkr = rig.controls.iter().find(|c| c.kind == "toes" && c.limb == limb.id).map_or(Quat::IDENTITY, |c| self.v.r(c));
                self.cur.set_world_rot(tn, (bend * tw).normalize());
                self.cur.q[tn] = (self.cur.q[tn] * fkr).normalize();
                self.cur.fk();
            }
            if w < 0.999 {
                for (i, &n) in touched.iter().enumerate() {
                    self.cur.q[n] = fk_q[i].slerp(self.cur.q[n], w).normalize();
                    self.cur.t[n] = self.base.t[n].lerp(self.cur.t[n], w);
                }
                self.cur.fk();
            }
        }
    }

    fn finish(&mut self) {
        let rig = self.rig;
        for c in rig.controls.iter().filter(|c| c.is_fk()) {
            let Some(n) = self.node(&c.joint) else { continue };
            let (pw, pq) = match self.cur.parent[n] {
                Some(p) => (self.cur.w[p], self.cur.wq[p]),
                None => (Mat4::IDENTITY, Quat::IDENTITY),
            };
            let f = rigid(pw.transform_point3(self.base.t[n]), pq * self.base.q[n]);
            self.outs.push(CtlOut { name: c.name.clone(), world: f * Mat4::from_quat(self.v.r(c)), frame: f });
        }
        for c in rig.controls.iter().filter(|c| c.kind == "props") {
            if let Some(n) = self.node(&c.joint) {
                let f = Mat4::from_translation(self.cur.pos(n));
                self.outs.push(CtlOut { name: c.name.clone(), world: f, frame: f });
            }
        }
    }
}

pub fn solve(doc: &Document, rig: Option<&Rig>, input: &Input) -> Result<Solved, String> {
    let sk = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()).ok_or("the document has no skeleton to pose")?;
    let mut base = Pose::new(doc);
    if let Some((clip, t)) = input.clip {
        base.apply_clip(doc, clip, t);
        base.fk();
    }
    let mut cur = base.clone();
    let mut controls = Vec::new();
    let mut detail = HashMap::new();
    if let Some(rig) = rig.filter(|r| !r.controls.is_empty()) {
        let mut names: HashMap<&str, usize> = HashMap::new();
        for j in &sk.joints {
            names.entry(j.name.as_str()).or_insert(j.node);
        }
        let mut run = Run {
            doc,
            rig,
            v: Vals { over: input.over },
            base: &base,
            cur: &mut cur,
            names,
            motions: HashMap::new(),
            mm: Mat4::IDENTITY,
            outs: Vec::new(),
            detail: HashMap::new(),
        };
        run.go();
        run.finish();
        controls = std::mem::take(&mut run.outs);
        detail = std::mem::take(&mut run.detail);
    }
    for (j, q) in input.joints {
        if let Some(joint) = sk.joints.get(*j) {
            cur.q[joint.node] = *q;
        }
    }
    cur.fk();
    let nodes: Vec<usize> = sk.joints.iter().map(|j| j.node).collect();
    let locals = nodes.iter().map(|n| cur.local_matrix(*n)).collect();
    Ok(Solved { pose: cur, base, nodes, locals, controls, detail })
}

pub fn world_from_locals(pose: &Pose, nodes: &[usize], locals: &[Mat4]) -> Vec<Mat4> {
    let mut lm: Vec<Option<Mat4>> = vec![None; pose.w.len()];
    for (j, n) in nodes.iter().enumerate() {
        if let Some(m) = locals.get(j) {
            lm[*n] = Some(*m);
        }
    }
    let mut w = vec![Mat4::IDENTITY; pose.w.len()];
    for &i in &pose.order {
        let pw = pose.parent[i].map(|p| w[p]).unwrap_or(Mat4::IDENTITY);
        w[i] = pw * lm[i].unwrap_or_else(|| pose.local_matrix(i));
    }
    nodes.iter().map(|n| w[*n]).collect()
}
