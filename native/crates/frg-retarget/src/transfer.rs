use std::collections::HashMap;

use frg_anim::{detect, Convention, Motion};
use frg_core::Document;
use glam::{Quat, Vec3};

use crate::chains::{canon_names, source_chain, target_chains, Chain};
use crate::rigfk::Rig;
use crate::twist::Section;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoseMode {
    Auto,
    T,
    A,
}

#[derive(Debug, Clone, Copy)]
pub struct Xfer {
    pub a: usize,
    pub b: Option<(usize, f32)>,
    pub c: Quat,
}

#[derive(Debug, Clone)]
pub struct Leg {
    pub side: &'static str,
    pub hock_at: Option<usize>,
    pub coupling: f32,
    pub chain: Vec<usize>,
    pub knee_at: usize,
    pub ankle_at: usize,
    pub hip: usize,
    pub knee: usize,
    pub ankle: usize,
    pub toe: Option<usize>,
    pub src_hip: usize,
    pub src_knee: usize,
    pub src_ankle: usize,
    pub src_toe: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct ChainInfo {
    pub name: String,
    pub target: Vec<String>,
    pub source: Vec<String>,
    pub anchors: usize,
    pub edited: bool,
}

pub struct SrcFrame {
    pub d: Vec<Quat>,
    pub pos: Vec<Vec3>,
}

pub struct Plan {
    pub rig: Rig,
    pub x: Vec<Option<Xfer>>,
    pub hips_t: usize,
    pub hips_s: usize,
    pub yaw: Quat,
    pub yaw_deg: f32,
    pub legs: Vec<Leg>,
    pub chains: Vec<ChainInfo>,
    pub unmapped: Vec<String>,
    pub src_rest_rot: Vec<Quat>,
    pub twist: Vec<Section>,
    pub arms: Vec<Leg>,
}

pub fn plain(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

fn arc(a: Vec3, b: Vec3) -> Quat {
    if a.length_squared() < 1e-12 || b.length_squared() < 1e-12 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(a.normalize(), b.normalize())
}

pub fn forward(l: Vec3, r: Vec3) -> Option<Vec3> {
    let d = Vec3::new(l.x - r.x, 0.0, l.z - r.z);
    if d.length() < 1e-6 {
        None
    } else {
        Some(d.cross(Vec3::Y).normalize())
    }
}

fn side_sign(x: f32, hips_x: f32) -> f32 {
    if x - hips_x < 0.0 {
        -1.0
    } else {
        1.0
    }
}

pub fn build(doc: &Document, motion: &Motion, pose: PoseMode, target_canon: Option<Vec<Option<String>>>, quad: bool) -> Result<Plan, String> {
    let rig = Rig::new(doc)?;
    let n = rig.len();
    let tcanon = target_canon.unwrap_or_else(|| canon_names(&rig.names));
    let snames: Vec<String> = motion.joints.iter().map(|j| j.name.clone()).collect();
    let scanon = canon_names(&snames);
    let splain: Vec<String> = snames.iter().map(|s| plain(s)).collect();
    let cmu = detect(&snames) == Convention::Cmu;
    let ns = snames.len();
    let srest = motion.world(None);
    let spos0: Vec<Vec3> = srest.mat.iter().map(|m| m.w_axis.truncate()).collect();

    let find_t = |c: &str| (0..n).find(|j| tcanon[*j].as_deref() == Some(c));
    let find_s = |c: &str| (0..ns).find(|j| scanon[*j].as_deref() == Some(c));
    let spine_first = || frg_rig::limbs(doc).into_iter().find(|l| l.kind == frg_rig::LimbKind::Spine).and_then(|l| l.joints.first().copied());
    let hips_t = find_t("hips").or_else(|| quad.then(spine_first).flatten()).ok_or("the skeleton has no hips joint (name it hips or set its canonical name)")?;
    let roles = if quad && find_t("leftUpperLeg").is_none() {
        let parents: Vec<Option<usize>> = motion.joints.iter().map(|j| j.parent).collect();
        let qt = crate::quad::target(doc, &|j| rig.rest_pos(j));
        let qs = crate::quad::source(&snames, &parents, &spos0);
        qt.zip(qs)
    } else {
        None
    };
    let hips_s = roles
        .as_ref()
        .map(|r| r.1.hips)
        .or_else(|| find_s("hips"))
        .or_else(|| quad.then(|| (0..ns).find(|s| splain[*s] == plain(&rig.names[hips_t]))).flatten())
        .ok_or("the motion has no hips joint")?;

    let mut yaw = Quat::IDENTITY;
    if let Some((t, s)) = &roles {
        if t.forward.dot(s.forward) < 0.9998 {
            yaw = Quat::from_rotation_arc(s.forward, t.forward);
        }
    }
    for (l, r) in [("leftUpperLeg", "rightUpperLeg"), ("leftUpperArm", "rightUpperArm")] {
        if let (Some(tl), Some(tr), Some(sl), Some(sr)) = (find_t(l), find_t(r), find_s(l), find_s(r)) {
            if let (Some(ft), Some(fs)) = (forward(rig.rest_pos(tl), rig.rest_pos(tr)), forward(spos0[sl], spos0[sr])) {
                if ft.dot(fs) < 0.9998 {
                    yaw = Quat::from_rotation_arc(fs, ft);
                }
                break;
            }
        }
    }
    let yaw_deg = yaw.to_axis_angle().1.to_degrees();
    let spos: Vec<Vec3> = spos0.iter().map(|p| yaw * *p).collect();
    let src_rest_rot: Vec<Quat> = srest.rot.iter().map(|q| yaw * *q).collect();

    let tchains = target_chains(doc, &rig.names, &tcanon);
    let order: Vec<usize> = (0..ns).collect();
    let mut x: Vec<Option<Xfer>> = vec![None; n];
    let mut next_in: Vec<Option<usize>> = vec![None; n];
    let mut used = vec![false; ns];
    let mut infos: Vec<ChainInfo> = Vec::new();
    x[hips_t] = Some(Xfer { a: hips_s, b: None, c: Quat::IDENTITY });
    used[hips_s] = true;

    let mut jobs: Vec<(Chain, Option<Vec<usize>>)> = Vec::new();
    if let Some((t, s)) = &roles {
        for (name, joints) in &t.chains {
            if let Some((_, sj)) = s.chains.iter().find(|c| c.0 == *name) {
                jobs.push((Chain { name: name.clone(), kind: "quad", slots: Vec::new(), joints: joints.clone(), edited: false }, Some(sj.clone())));
            }
        }
    }
    for chain in &tchains {
        jobs.push((chain.clone(), None));
    }
    for (chain, forced) in &jobs {
        if chain.joints.is_empty() {
            continue;
        }
        let sj = match forced {
            Some(list) => list.clone(),
            None => source_chain(chain, &splain, &scanon, &order),
        };
        if sj.is_empty() {
            continue;
        }
        let mut anchors: Vec<(usize, usize)> = Vec::new();
        if forced.is_some() && chain.joints.len() == sj.len() {
            anchors.extend((0..sj.len()).map(|k| (k, sj[k])));
        } else if forced.is_none() && !chain.edited && chain.kind != "tail" {
            for (k, &tj) in chain.joints.iter().enumerate() {
                if let Some(c) = &tcanon[tj] {
                    if let Some(&s) = sj.iter().find(|s| scanon[**s].as_deref() == Some(c.as_str())) {
                        anchors.push((k, s));
                    }
                }
            }
        } else {
            anchors.push((0, sj[0]));
            if chain.joints.len() > 1 && sj.len() > 1 {
                anchors.push((chain.joints.len() - 1, sj[sj.len() - 1]));
            }
        }
        if anchors.is_empty() {
            continue;
        }
        let between = find_s("head").and_then(|hs| motion.joints[hs].parent).filter(|m| {
            let mut up = motion.joints[*m].parent;
            let mut seen = *m == sj[0];
            while let (Some(p), false) = (up, seen) {
                seen = p == sj[0];
                up = motion.joints[p].parent;
            }
            seen
        });
        let mut cum = vec![0.0f32; chain.joints.len()];
        for k in 1..chain.joints.len() {
            cum[k] = cum[k - 1] + (rig.rest_pos(chain.joints[k]) - rig.rest_pos(chain.joints[k - 1])).length();
        }
        for (k, &tj) in chain.joints.iter().enumerate() {
            if x[tj].is_some() || tj == hips_t {
                continue;
            }
            let hit = anchors.iter().find(|a| a.0 == k);
            let prev = anchors.iter().rfind(|a| a.0 < k);
            let next = anchors.iter().find(|a| a.0 > k);
            let entry = match (hit, prev, next) {
                (Some(h), _, _) if forced.is_none() && chain.name == "neck" && chain.joints.len() == 1 && between.is_some_and(|m| m != h.1) => Xfer { a: h.1, b: between.map(|m| (m, 0.5)), c: Quat::IDENTITY },
                (Some(h), _, _) => Xfer { a: h.1, b: None, c: Quat::IDENTITY },
                (None, Some(p), Some(q)) => {
                    let span = cum[q.0] - cum[p.0];
                    let t = if span > 1e-9 { ((cum[k] - cum[p.0]) / span).clamp(0.0, 1.0) } else { 0.0 };
                    Xfer { a: p.1, b: Some((q.1, t)), c: Quat::IDENTITY }
                }
                (None, Some(p), None) => Xfer { a: p.1, b: None, c: Quat::IDENTITY },
                (None, None, Some(q)) => Xfer { a: q.1, b: None, c: Quat::IDENTITY },
                _ => continue,
            };
            x[tj] = Some(entry);
            next_in[tj] = chain.joints.get(k + 1).copied();
            used[entry.a] = true;
            if let Some((b, _)) = entry.b {
                used[b] = true;
            }
        }
        infos.push(ChainInfo {
            name: chain.name.clone(),
            target: chain.joints.iter().map(|j| rig.names[*j].clone()).collect(),
            source: sj.iter().map(|j| snames[*j].clone()).collect(),
            anchors: anchors.len(),
            edited: chain.edited,
        });
    }

    let chain_end = |name: &str| tchains.iter().find(|c| c.name == name).and_then(|c| c.joints.last().copied());
    let chain_start = |name: &str| tchains.iter().find(|c| c.name == name).and_then(|c| c.joints.first().copied());
    if let (Some(neck), Some(head)) = (chain_end("neck"), chain_start("head")) {
        if x[neck].is_some() && x[head].is_some() && next_in[neck].is_none() {
            next_in[neck] = Some(head);
        }
    }

    let mut by_plain: HashMap<&str, usize> = HashMap::new();
    for s in 0..ns {
        if !used[s] {
            by_plain.entry(splain[s].as_str()).or_insert(s);
        }
    }
    for (tj, slot) in x.iter_mut().enumerate() {
        if slot.is_none() {
            let key = plain(&rig.names[tj]);
            if let Some(&s) = by_plain.get(key.as_str()).filter(|s| !used[**s]) {
                *slot = Some(Xfer { a: s, b: None, c: Quat::IDENTITY });
                used[s] = true;
            }
        }
    }
    if x.iter().flatten().count() == 0 {
        return Err("no joint of the motion matches a joint of the skeleton".into());
    }

    let at = |xf: &Xfer| match xf.b {
        None => spos[xf.a],
        Some((b, t)) => spos[xf.a].lerp(spos[b], t),
    };
    let hips_tx = rig.rest_pos(hips_t).x;
    let hips_sx = spos[hips_s].x;
    let mut k_arc: Vec<Option<Quat>> = vec![None; n];
    for &node in &rig.order {
        let Some(tj) = rig.joint_of[node] else { continue };
        let Some(xf) = x[tj] else { continue };
        let canon = tcanon[tj].as_deref().unwrap_or("");
        let mut k = None;
        if tj == hips_t {
            k = Some(Quat::IDENTITY);
        } else if let Some(nx) = next_in[tj].filter(|nx| x[*nx].is_some()) {
            if !(cmu && canon.ends_with("Foot")) {
                let nxf = x[nx].unwrap_or(xf);
                let dt = rig.rest_pos(nx) - rig.rest_pos(tj);
                let ds = at(&nxf) - at(&xf);
                if dt.length() > 1e-6 && ds.length() > 1e-6 {
                    let forced = pose != PoseMode::Auto && (canon.contains("UpperArm") || canon.contains("LowerArm"));
                    k = Some(if forced {
                        let dir = |sign: f32| match pose {
                            PoseMode::T => Vec3::new(sign, 0.0, 0.0),
                            _ => Vec3::new(sign * std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2, 0.0),
                        };
                        let ref_t = dir(side_sign(rig.rest_pos(tj).x, hips_tx));
                        let ref_s = dir(side_sign(at(&xf).x, hips_sx));
                        arc(ds, ref_s).inverse() * arc(dt, ref_t)
                    } else {
                        arc(dt, ds)
                    });
                }
            }
        }
        if k.is_none() {
            let mut up = rig.joint_ancestor(tj);
            while let Some(p) = up {
                if let Some(q) = k_arc[p] {
                    k = Some(q);
                    break;
                }
                up = rig.joint_ancestor(p);
            }
        }
        let k = k.unwrap_or(Quat::IDENTITY);
        k_arc[tj] = Some(k);
        x[tj] = Some(Xfer { c: k * rig.rest_rot(tj), ..xf });
    }

    let mut legs = Vec::new();
    for (side, name) in [("left", "leftLeg"), ("right", "rightLeg")] {
        let Some(chain) = tchains.iter().find(|c: &&Chain| c.name == name) else { continue };
        if chain.joints.len() < 3 {
            continue;
        }
        let ankle_at = chain
            .joints
            .iter()
            .position(|j| tcanon[*j].as_deref() == Some(format!("{side}Foot").as_str()))
            .unwrap_or(if chain.joints.len() == 3 { 2 } else { chain.joints.len() - 2 });
        if ankle_at < 2 || ankle_at >= chain.joints.len() {
            continue;
        }
        let hip = chain.joints[0];
        let ankle = chain.joints[ankle_at];
        let (ph, pa) = (rig.rest_pos(hip), rig.rest_pos(ankle));
        let line = (pa - ph).normalize_or_zero();
        let knee_at = (1..ankle_at)
            .max_by(|a, b| {
                let off = |k: usize| {
                    let v = rig.rest_pos(chain.joints[k]) - ph;
                    (v - line * v.dot(line)).length()
                };
                off(*a).partial_cmp(&off(*b)).unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(1);
        let knee = chain.joints[knee_at];
        let toe = chain.joints.get(ankle_at + 1).copied();
        let (Some(xh), Some(xk), Some(xa)) = (x[hip], x[knee], x[ankle]) else { continue };
        legs.push(Leg {
            side,
            hock_at: None,
            coupling: 1.0,
            chain: chain.joints.clone(),
            knee_at,
            ankle_at,
            hip,
            knee,
            ankle,
            toe,
            src_hip: xh.a,
            src_knee: xk.a,
            src_ankle: xa.a,
            src_toe: toe.and_then(|t| x[t]).map(|t| t.a),
        });
    }

    if legs.is_empty() && quad {
        let kind = doc.rig.template.map(|t| t.kind);
        for limb in frg_rig::limbs(doc) {
            let leg_kind = matches!(limb.kind, frg_rig::LimbKind::FrontLeg | frg_rig::LimbKind::HindLeg | frg_rig::LimbKind::Leg);
            let ids = &limb.joints;
            if !leg_kind || !(3..=4).contains(&ids.len()) {
                continue;
            }
            let (hip, knee, ankle) = (ids[0], ids[1], ids[ids.len() - 1]);
            let (Some(xh), Some(xk), Some(xa)) = (x[hip], x[knee], x[ankle]) else { continue };
            let front = limb.kind == frg_rig::LimbKind::FrontLeg;
            let label = match (limb.side, front) {
                (frg_core::Side::Left, true) => "leftFront",
                (frg_core::Side::Left, false) => "leftHind",
                (frg_core::Side::Right, true) => "rightFront",
                (frg_core::Side::Right, false) => "rightHind",
                (_, true) => "front",
                (_, false) => "hind",
            };
            let hock_at = (ids.len() == 4).then_some(2);
            let seg = |a: usize, b: usize| ids.get(b).map_or(0.0, |_| (rig.rest_pos(ids[b]) - rig.rest_pos(ids[a])).length());
            let lengths = [seg(0, 1), seg(1, 2), seg(2, 3)];
            let coupling = if hock_at.is_some() { frg_rig::coupling_preset(kind, lengths) } else { 1.0 };
            legs.push(Leg {
                side: label,
                hock_at,
                coupling,
                chain: ids.clone(),
                knee_at: 1,
                ankle_at: ids.len() - 1,
                hip,
                knee,
                ankle,
                toe: None,
                src_hip: xh.a,
                src_knee: xk.a,
                src_ankle: xa.a,
                src_toe: None,
            });
        }
    }
    let mapped: Vec<bool> = x.iter().map(Option::is_some).collect();
    let mut slots: Vec<(String, [Option<usize>; 3])> = Vec::new();
    for side in ["left", "right"] {
        for (limb, parts) in [("Arm", ["UpperArm", "LowerArm", "Hand"]), ("Leg", ["UpperLeg", "LowerLeg", "Foot"])] {
            slots.push((format!("{side}{limb}"), parts.map(|p| find_t(&format!("{side}{p}")))));
        }
    }
    let twist = crate::twist::find(&rig, &slots, &mapped);
    let unmapped: Vec<String> = (0..ns).filter(|s| !used[*s]).map(|s| snames[s].clone()).collect();
    let mut arms = Vec::new();
    for side in ["left", "right"] {
        let (Some(up), Some(lo), Some(hand)) = (find_t(&format!("{side}UpperArm")), find_t(&format!("{side}LowerArm")), find_t(&format!("{side}Hand"))) else { continue };
        let (Some(xu), Some(xl), Some(xh)) = (x[up], x[lo], x[hand]) else { continue };
        arms.push(Leg {
            side,
            hock_at: None,
            coupling: 1.0,
            chain: vec![up, lo, hand],
            knee_at: 1,
            ankle_at: 2,
            hip: up,
            knee: lo,
            ankle: hand,
            toe: None,
            src_hip: xu.a,
            src_knee: xl.a,
            src_ankle: xh.a,
            src_toe: None,
        });
    }
    Ok(Plan { rig, x, hips_t, hips_s, yaw, yaw_deg, legs, chains: infos, unmapped, src_rest_rot, twist, arms })
}

impl Plan {
    pub fn frames(&self, motion: &Motion) -> Vec<SrcFrame> {
        (0..motion.frames)
            .map(|f| {
                let w = motion.world(Some(f));
                let d = w.rot.iter().zip(&self.src_rest_rot).map(|(wr, r0)| (self.yaw * *wr * r0.inverse()).normalize()).collect();
                let pos = w.mat.iter().map(|m| self.yaw * m.w_axis.truncate()).collect();
                SrcFrame { d, pos }
            })
            .collect()
    }

    pub fn desired(&self, frame: &SrcFrame) -> Vec<Option<Quat>> {
        self.x
            .iter()
            .map(|xf| {
                xf.map(|xf| {
                    let d = match xf.b {
                        None => frame.d[xf.a],
                        Some((b, t)) => frame.d[xf.a].slerp(frame.d[b], t),
                    };
                    (d * xf.c).normalize()
                })
            })
            .collect()
    }
}
