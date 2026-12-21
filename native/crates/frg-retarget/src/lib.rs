mod chains;
mod contact;
mod hands;
mod plant;
mod quad;
mod rigfk;
mod root;
mod transfer;
pub mod twist;

use frg_anim::{sample, world_at, Motion, SrcJoint};
use frg_core::{Clip, Document, Track};
use glam::{Quat, Vec3};
use serde_json::{json, Value};

pub use chains::{chain_names, set_enabled, set_override};
pub use root::{apply as apply_root_motion, store as store_root_motion, RootCurve, RootMode};
pub use transfer::PoseMode;

use plant::{Phase, Run};
use rigfk::Rig;
use transfer::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    Basic,
    Hysteresis,
    Animal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    Off,
    Auto,
    Fixed(f32),
}

#[derive(Debug, Clone, Copy)]
pub struct Warp {
    pub yaw_deg: f32,
    pub alpha: f32,
    pub spine: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct PelvisLimit {
    pub vertical: f32,
    pub speed: f32,
    pub stretch_max: f32,
    pub release_frames: usize,
}

impl Default for PelvisLimit {
    fn default() -> Self {
        PelvisLimit { vertical: 0.11, speed: 0.17, stretch_max: 0.03, release_frames: 6 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Stride {
    pub forwards: f32,
    pub splay: f32,
    pub sideways: f32,
    pub alpha: f32,
    pub travel: bool,
}

impl Default for Stride {
    fn default() -> Self {
        Stride { forwards: 1.0, splay: 1.0, sideways: 0.0, alpha: 1.0, travel: true }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub feet: bool,
    pub root: RootMode,
    pub scale: Option<f32>,
    pub pose: PoseMode,
    pub fps: Option<f32>,
    pub contact: Contact,
    pub twist: bool,
    pub quadruped: bool,
    pub stride: Option<Stride>,
    pub ground_speed: Option<f32>,
    pub ground_auto: Option<bool>,
    pub hands: bool,
    pub hands_alpha: f32,
    pub warp: Option<Warp>,
    pub pelvis: Option<PelvisLimit>,
}

impl Default for Options {
    fn default() -> Self {
        Options { feet: true, root: RootMode::Keep, scale: None, pose: PoseMode::Auto, fps: None, contact: Contact::Basic, twist: true, quadruped: true, stride: None, ground_speed: None, ground_auto: None, hands: false, hands_alpha: 1.0, warp: None, pelvis: None }
    }
}

#[derive(Debug, Clone)]
pub struct Stance {
    pub leg: String,
    pub point: &'static str,
    pub start: usize,
    pub end: usize,
    pub source_mm: f32,
    pub before_mm: f32,
    pub after_mm: f32,
}

pub type ChainRow = (String, Vec<String>, Vec<String>, usize, bool);

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub mapped: usize,
    pub unmapped: Vec<String>,
    pub scale: f32,
    pub scale_source: String,
    pub yaw_deg: f32,
    pub frames: usize,
    pub fps: f32,
    pub chains: Vec<ChainRow>,
    pub stances: Vec<Stance>,
    pub pelvis_drop_mm: f32,
    pub planted: bool,
    pub legs: Vec<String>,
    pub extra: Value,
}

pub struct Retargeted {
    pub clip: Clip,
    pub report: Report,
    pub root: Option<RootCurve>,
}

fn mean(v: &[f32]) -> f32 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

fn max(v: &[f32]) -> f32 {
    v.iter().copied().fold(0.0, f32::max)
}

impl Report {
    pub fn to_json(&self) -> Value {
        let src: Vec<f32> = self.stances.iter().map(|s| s.source_mm).collect();
        let before: Vec<f32> = self.stances.iter().map(|s| s.before_mm).collect();
        let after: Vec<f32> = self.stances.iter().map(|s| s.after_mm).collect();
        let r1 = |v: f32| (v * 10.0).round() / 10.0;
        let foot = |side: &str| {
            let of = |f: fn(&Stance) -> f32| max(&self.stances.iter().filter(|s| s.leg == side).map(f).collect::<Vec<_>>());
            json!({"source_mm": r1(of(|s| s.source_mm)), "before_mm": r1(of(|s| s.before_mm)), "after_mm": r1(of(|s| s.after_mm))})
        };
        let mut slide = serde_json::Map::new();
        let mut labels: Vec<&str> = if self.legs.is_empty() {
            if self.stances.iter().all(|s| s.leg == "left" || s.leg == "right") { vec!["left", "right"] } else { Vec::new() }
        } else {
            self.legs.iter().map(String::as_str).collect()
        };
        for s in &self.stances {
            if !labels.contains(&s.leg.as_str()) {
                labels.push(&s.leg);
            }
        }
        for l in labels {
            slide.insert(l.to_string(), foot(l));
        }
        let mut out = json!({
            "stats": {"foot_slide": slide},
            "mapped": self.mapped,
            "unmapped": self.unmapped,
            "scale": self.scale,
            "scale_source": self.scale_source,
            "yaw_degrees": self.yaw_deg,
            "frames": self.frames,
            "fps": self.fps,
            "planted": self.planted,
            "pelvis_drop_mm": r1(self.pelvis_drop_mm),
            "chains": self.chains.iter().map(|c| json!({"name": c.0, "target": c.1, "source": c.2, "anchors": c.3, "edited": c.4})).collect::<Vec<_>>(),
            "slide_mm": {
                "stances": self.stances.len(),
                "source": {"mean": r1(mean(&src)), "max": r1(max(&src))},
                "before": {"mean": r1(mean(&before)), "max": r1(max(&before))},
                "after": {"mean": r1(mean(&after)), "max": r1(max(&after))},
            },
            "stances": self.stances.iter().map(|s| json!({"leg": s.leg, "point": s.point, "start": s.start, "end": s.end, "source_mm": r1(s.source_mm), "before_mm": r1(s.before_mm), "after_mm": r1(s.after_mm)})).collect::<Vec<_>>(),
        });
        if let (Some(base), Some(extra)) = (out.as_object_mut(), self.extra.as_object()) {
            for (k, v) in extra {
                base.insert(k.clone(), v.clone());
            }
        }
        out
    }
}

pub fn resample(m: &Motion, fps: f32) -> Motion {
    if fps <= 0.0 || m.fps <= 0.0 || (fps - m.fps).abs() < 1e-3 || m.frames < 2 {
        return m.clone();
    }
    let frames = (((m.frames - 1) as f32 / m.fps) * fps + 1e-3).floor() as usize + 1;
    let mut out = Motion::new(&m.name, &m.source, fps, m.joints.clone(), frames);
    let pick = |i: usize| {
        let x = (i as f32 / fps * m.fps).min((m.frames - 1) as f32);
        let lo = x.floor() as usize;
        (lo, (lo + 1).min(m.frames - 1), x - lo as f32)
    };
    for j in 0..m.joints.len() {
        if !m.rotations[j].is_empty() {
            out.rotations[j] = (0..frames)
                .map(|i| {
                    let (a, b, s) = pick(i);
                    Quat::from_array(m.rotations[j][a]).slerp(Quat::from_array(m.rotations[j][b]), s).normalize().to_array()
                })
                .collect();
        }
        if !m.translations[j].is_empty() {
            out.translations[j] = (0..frames)
                .map(|i| {
                    let (a, b, s) = pick(i);
                    Vec3::from(m.translations[j][a]).lerp(Vec3::from(m.translations[j][b]), s).to_array()
                })
                .collect();
        }
        if !m.scales[j].is_empty() {
            out.scales[j] = (0..frames)
                .map(|i| {
                    let (a, b, s) = pick(i);
                    Vec3::from(m.scales[j][a]).lerp(Vec3::from(m.scales[j][b]), s).to_array()
                })
                .collect();
        }
    }
    out
}

pub fn motion_from_clip(doc: &Document, clip: &Clip) -> Result<Motion, String> {
    let rig = Rig::new(doc)?;
    let skeleton = doc.skeleton.as_ref().ok_or("the document has no skeleton")?;
    let mut index = vec![usize::MAX; doc.nodes.len()];
    for (k, &node) in rig.order.iter().enumerate() {
        index[node] = k;
    }
    let fps = if clip.fps > 0.0 { clip.fps } else { 30.0 };
    let frames = (clip.duration * fps).round() as usize + 1;
    let joints: Vec<SrcJoint> = rig
        .order
        .iter()
        .map(|&node| {
            let name = rig.joint_of[node].map_or_else(|| doc.nodes[node].name.clone(), |j| skeleton.joints[j].name.clone());
            SrcJoint { name, parent: doc.nodes[node].parent.map(|p| index[p]), rest_t: rig.rest_t[node].to_array(), rest_q: rig.rest_q[node].to_array(), rest_s: rig.rest_s[node].to_array() }
        })
        .collect();
    let mut motion = Motion::new(&clip.name, &clip.source, fps, joints, frames);
    for track in &clip.tracks {
        let Some(j) = rig.names.iter().position(|n| *n == track.joint) else { continue };
        let k = index[rig.node_of[j]];
        let samples: Vec<_> = (0..frames).map(|f| sample(track, f as f32 / fps)).collect();
        if samples.iter().any(Option::is_none) {
            continue;
        }
        motion.rotations[k] = samples.iter().map(|s| s.map(|x| x.0.to_array()).unwrap_or([0.0, 0.0, 0.0, 1.0])).collect();
        if !track.translations.is_empty() {
            motion.translations[k] = samples.iter().map(|s| s.and_then(|x| x.1).map(|v| v.to_array()).unwrap_or(rig.rest_t[rig.node_of[j]].to_array())).collect();
        }
    }
    Ok(motion)
}

struct Pass {
    rot: Vec<Quat>,
    hips: Option<Vec3>,
    stretch: Vec<(usize, f32)>,
}

fn clip_from(plan: &Plan, passes: &[Pass], name: &str, source: &str, fps: f32, extra: &[usize]) -> Clip {
    let rig = &plan.rig;
    let mapped: Vec<usize> = (0..rig.len()).filter(|j| plan.x[*j].is_some() || extra.contains(j)).collect();
    let mut tracks: Vec<Track> = mapped
        .iter()
        .map(|&j| Track { joint: rig.names[j].clone(), times: Vec::with_capacity(passes.len()), rotations: Vec::with_capacity(passes.len()), translations: Vec::new() })
        .collect();
    let stretched: Vec<usize> = passes.iter().flat_map(|p| p.stretch.iter().map(|s| s.0)).collect();
    for (f, pass) in passes.iter().enumerate() {
        for (k, &j) in mapped.iter().enumerate() {
            let mut q = pass.rot[j];
            if let Some(prev) = tracks[k].rotations.last() {
                if Quat::from_array(*prev).dot(q) < 0.0 {
                    q = -q;
                }
            }
            tracks[k].times.push(f as f32 / fps);
            tracks[k].rotations.push(q.to_array());
            if j == plan.hips_t {
                tracks[k].translations.push(pass.hips.unwrap_or(rig.rest_t[rig.node_of[j]]).to_array());
            } else if stretched.contains(&j) {
                let scale = pass.stretch.iter().find(|s| s.0 == j).map_or(1.0, |s| s.1);
                tracks[k].translations.push((rig.rest_t[rig.node_of[j]] * scale).to_array());
            }
        }
    }
    let duration = passes.len().saturating_sub(1) as f32 / fps;
    Clip { name: name.to_string(), source: source.to_string(), fps, duration, tracks, ..Clip::default() }
}

fn extent(points: &[Vec3], unit: f32) -> f32 {
    let mut best = 0.0f32;
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            let d = Vec3::new(points[i].x - points[j].x, 0.0, points[i].z - points[j].z).length();
            best = best.max(d);
        }
    }
    best * unit * 1000.0
}

fn world_points(doc: &Document, clip: &Clip, nodes: &[usize], frames: usize, fps: f32) -> Result<Vec<Vec<Vec3>>, String> {
    let mut out = vec![Vec::with_capacity(frames); nodes.len()];
    for f in 0..frames {
        let wm = world_at(doc, Some(clip), f as f32 / fps)?;
        for (k, n) in nodes.iter().enumerate() {
            out[k].push(wm[*n].w_axis.truncate());
        }
    }
    Ok(out)
}

pub fn retarget(doc: &Document, source: &Motion, opts: &Options) -> Result<Retargeted, String> {
    retarget_with(doc, source, opts, None)
}

pub fn retarget_with(doc: &Document, source: &Motion, opts: &Options, target_canon: Option<Vec<Option<String>>>) -> Result<Retargeted, String> {
    if source.frames == 0 || source.joints.is_empty() {
        return Err("the motion has no frames".into());
    }
    let motion = match opts.fps {
        Some(f) => resample(source, f),
        None => source.clone(),
    };
    let target_canon = target_canon.or_else(|| {
        let names: Vec<String> = doc.skeleton.iter().flat_map(|s| s.joints.iter().map(|j| j.name.clone())).collect();
        Some(chains::target_canon(doc, &names))
    });
    let plan = transfer::build(doc, &motion, opts.pose, target_canon, opts.quadruped)?;
    let rig = &plan.rig;
    let twist_on = opts.twist && plan.twist.iter().any(|s| !s.joints.is_empty());
    let twist_joints = if twist_on { twist::joints_of(&plan.twist) } else { Vec::new() };
    let mut tstats = twist::Stats::default();
    let mut tw_fk = twist::states(&plan.twist);
    let mut tw_pl = twist::states(&plan.twist);
    let hyst = opts.contact == Contact::Hysteresis;
    let mut src = plan.frames(&motion);
    let fwd = {
        let hip_of = |pre: &str| -> Option<Vec3> {
            let v: Vec<Vec3> = plan.legs.iter().filter(|l| l.side.contains(pre)).map(|l| rig.rest_pos(l.hip)).collect();
            (!v.is_empty()).then(|| v.iter().sum::<Vec3>() / v.len() as f32)
        };
        let biped = plan.legs.iter().all(|l| l.side == "left" || l.side == "right");
        let dir = if biped {
            hip_of("left").zip(hip_of("right")).and_then(|(l, r)| transfer::forward(l, r))
        } else {
            hip_of("ront").zip(hip_of("ind")).and_then(|(f, h)| Vec3::new(f.x - h.x, 0.0, f.z - h.z).try_normalize())
        };
        dir.unwrap_or(Vec3::Z)
    };
    let nf = src.len();
    let fps = if motion.fps > 0.0 { motion.fps } else { 30.0 };

    let (mut l_t, mut l_s) = (0.0f32, 0.0f32);
    for leg in &plan.legs {
        l_t += (rig.rest_pos(leg.knee) - rig.rest_pos(leg.hip)).length() + (rig.rest_pos(leg.ankle) - rig.rest_pos(leg.knee)).length();
        l_s += (src[0].pos[leg.src_knee] - src[0].pos[leg.src_hip]).length() + (src[0].pos[leg.src_ankle] - src[0].pos[leg.src_knee]).length();
    }
    let legs_n = plan.legs.len().max(1) as f32;
    let (l_t, l_s) = (l_t / legs_n, l_s / legs_n);
    let tunit = doc.units.metres_per_unit;
    let (ratio, scale_source) = match opts.scale {
        Some(v) if v > 0.0 => (v, "manual".to_string()),
        _ if !plan.legs.is_empty() && l_s > 1e-6 && l_t > 1e-6 => (l_t / l_s, "leg length".to_string()),
        _ => (1.0, "none".to_string()),
    };

    let biped = plan.legs.iter().all(|l| l.side == "left" || l.side == "right");
    let clip_floor_src = {
        let series: Vec<Vec<Vec3>> = plan.legs.iter().map(|l| src.iter().map(|s| s.pos[l.src_ankle]).collect()).collect();
        let refs: Vec<&[Vec3]> = series.iter().map(Vec::as_slice).collect();
        contact::clip_floor(&refs)
    };
    let leg_len_src = if plan.legs.is_empty() { l_s } else { (plan.legs.iter().map(|l| src[0].pos[l.src_hip].y - clip_floor_src).sum::<f32>() / legs_n).max(l_s * 0.5) };
    let auto_ground = match (opts.ground_speed, opts.ground_auto) {
        (Some(_), _) => false,
        (None, Some(a)) => a,
        (None, None) => !biped && !plan.legs.is_empty(),
    };
    let mut ground_note = Value::Null;
    let travel_src = if let Some(v) = opts.ground_speed.filter(|v| *v != 0.0 && ratio > 1e-9) {
        ground_note = json!({"mode": "fixed", "mps": v});
        Some(v / (ratio * tunit))
    } else if auto_ground && !plan.legs.is_empty() && ratio > 1e-9 {
        let series: Vec<Vec<Vec3>> = plan.legs.iter().map(|l| src.iter().map(|s| s.pos[l.src_ankle]).collect()).collect();
        let guess = contact::ground_speed(&series, fwd, clip_floor_src, leg_len_src, fps);
        let paws: Vec<Vec<Vec3>> = plan
            .legs
            .iter()
            .map(|l| {
                if let Some(t) = l.src_toe {
                    return src.iter().map(|s| s.pos[t]).collect();
                }
                let local = src[0].d[l.src_ankle].inverse() * ((src[0].pos[l.src_ankle] - src[0].pos[l.src_knee]) * 0.45);
                src.iter().map(|s| s.pos[l.src_ankle] + s.d[l.src_ankle] * local).collect()
            })
            .collect();
        let v = contact::best_speed(&paws, fwd, clip_floor_src, leg_len_src, fps, guess);
        ground_note = json!({"mode": "auto", "mps": (v * ratio * tunit * 1000.0).round() / 1000.0});
        (v != 0.0).then_some(v)
    } else {
        None
    };
    if let Some(v) = travel_src {
        for (f, frame) in src.iter_mut().enumerate() {
            let shift = fwd * (v * f as f32 / fps);
            for p in frame.pos.iter_mut() {
                *p += shift;
            }
        }
    }
    let ankle_ys: Vec<f32> = plan.legs.iter().flat_map(|l| src.iter().map(move |s| s.pos[l.src_ankle].y)).collect();
    let ank_floor = plant::percentile(&ankle_ys, 0.02);
    let hips_rest = rig.rest_pos(plan.hips_t);
    let y_ank_t = if plan.legs.is_empty() { 0.0 } else { plan.legs.iter().map(|l| rig.rest_pos(l.ankle).y).sum::<f32>() / legs_n };
    let p0 = src[0].pos[plan.hips_s];
    let hips_pos: Vec<Vec3> = src
        .iter()
        .map(|s| {
            let p = s.pos[plan.hips_s];
            let y = if plan.legs.is_empty() { hips_rest.y + ratio * (p.y - p0.y) } else { y_ank_t + ratio * (p.y - ank_floor) };
            Vec3::new(hips_rest.x + ratio * (p.x - p0.x), y, hips_rest.z + ratio * (p.z - p0.z))
        })
        .collect();
    let desired: Vec<Vec<Option<Quat>>> = src.iter().map(|s| plan.desired(s)).collect();

    let stride = opts.stride.filter(|s| opts.feet && !plan.legs.is_empty() && s.alpha > 0.0 && ((s.forwards - 1.0).abs() > 1e-6 || (s.splay - 1.0).abs() > 1e-6 || s.sideways.abs() > 1e-6));
    let lat = Vec3::Y.cross(fwd);
    let (wf, ws, sd) = stride.map_or((1.0, 1.0, 0.0), |s| (1.0 + s.alpha * (s.forwards - 1.0), 1.0 + s.alpha * (s.splay - 1.0), s.alpha * s.sideways));
    let travel = stride.is_some_and(|s| s.travel);
    let hips_w: Vec<Vec3> = hips_pos
        .iter()
        .map(|h| if travel { *h + fwd * ((*h - hips_pos[0]).dot(fwd) * (wf - 1.0)) } else { *h })
        .collect();
    let wp = |f: usize, p: Vec3| -> Vec3 {
        if stride.is_none() {
            return p;
        }
        let d = p - hips_pos[f];
        hips_w[f] + fwd * (wf * d.dot(fwd)) + lat * (ws * d.dot(lat) + sd * d.dot(lat).signum()) + Vec3::Y * d.y
    };

    let mut fk: Vec<(rigfk::Pose, Pass)> = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut d0 = desired[f].clone();
        if twist_on {
            twist::apply(&plan.twist, &mut tw_fk, rig, &mut d0, &mut tstats);
        }
        let pose = rig.pose(&d0, Some((plan.hips_t, hips_pos[f])));
        let pass = Pass { rot: pose.rot.clone(), hips: pose.hips, stretch: Vec::new() };
        fk.push((pose, pass));
    }
    let before_passes: Vec<Pass> = fk.iter().map(|(_, p)| Pass { rot: p.rot.clone(), hips: p.hips, stretch: Vec::new() }).collect();
    let name = motion.name.clone();
    let before_clip = clip_from(&plan, &before_passes, &name, &motion.source, fps, &twist_joints);

    let unit = if l_s > 1e-6 && l_t > 1e-6 && (l_t / l_s - 1.0).abs() < 1e-3 {
        tunit
    } else if l_s > 500.0 {
        0.001
    } else if l_s > 5.0 {
        0.01
    } else {
        1.0
    };
    let th = plant::thresholds(l_s);
    let toe_ys: Vec<f32> = plan.legs.iter().filter_map(|l| l.src_toe.map(|t| (l, t))).flat_map(|(_, t)| src.iter().map(move |s| s.pos[t].y)).collect();
    let toe_floor = plant::percentile(&toe_ys, 0.02);
    let ramp = ((0.1 * fps).round() as usize).max(2);
    let animal = !biped || opts.contact == Contact::Animal;
    let mut phases: Vec<Vec<Phase>> = Vec::new();
    let mut runs: Vec<Vec<Run>> = Vec::new();
    let mut wts: Vec<Vec<Option<(usize, f32)>>> = Vec::new();
    let mut locks: Vec<Vec<Vec3>> = Vec::new();
    let mut leg_contact: Vec<contact::LegContact> = Vec::new();
    for leg in &plan.legs {
        let ankle: Vec<Vec3> = src.iter().map(|s| s.pos[leg.src_ankle]).collect();
        let toe: Option<Vec<Vec3>> = leg.src_toe.map(|t| src.iter().map(|s| s.pos[t]).collect());
        let own = |v: &[Vec3]| plant::percentile(&v.iter().map(|p| p.y).collect::<Vec<_>>(), 0.02);
        let (af, tf) = if biped { (ank_floor, toe_floor) } else { (own(&ankle), toe.as_deref().map_or(toe_floor, own)) };
        let ph = if animal {
            let paw: Vec<Vec3> = match (leg.src_toe, toe.as_ref()) {
                (Some(_), Some(t)) => t.clone(),
                _ => {
                    let reach = src[0].pos[leg.src_ankle] - src[0].pos[leg.src_knee];
                    let local = src[0].d[leg.src_ankle].inverse() * (reach * 0.45);
                    src.iter().map(|s| s.pos[leg.src_ankle] + s.d[leg.src_ankle] * local).collect()
                }
            };
            let paw_floor = contact::clip_floor(&[&paw]);
            let (m, info) = contact::detect(&paw, paw_floor, leg_len_src, fps, fwd, travel_src.unwrap_or(0.0));
            leg_contact.push(info);
            m.iter().map(|c| if *c { Phase::Ankle } else { Phase::Free }).collect()
        } else {
            plant::detect_phases(&ankle, toe.as_deref(), af, tf, &th, fps, hyst)
        };
        let rs = plant::runs_of(&ph);
        let lk: Vec<Vec3> = rs
            .iter()
            .map(|r| {
                let joint = match (r.phase, leg.toe) {
                    (Phase::Toe, Some(t)) => t,
                    _ => leg.ankle,
                };
                let sum: Vec3 = (r.start..=r.end).map(|k| wp(k, fk[k].0.pos(rig, joint))).sum();
                let m = sum / (r.end - r.start + 1) as f32;
                Vec3::new(m.x, rig.rest_pos(joint).y, m.z)
            })
            .collect();
        wts.push(plant::weights(&rs, nf, ramp));
        phases.push(ph);
        runs.push(rs);
        locks.push(lk);
    }

    let goal_with = |wts: &Vec<Vec<Option<(usize, f32)>>>, pose: &rigfk::Pose, li: usize, f: usize, used: Vec3, off: Vec3| -> Option<Vec3> {
        let leg = &plan.legs[li];
        let rel = hips_pos[f] - used;
        let at = |j: usize| -> Vec3 {
            let p = pose.pos(rig, j);
            if stride.is_some() {
                wp(f, p + rel) + off
            } else {
                p
            }
        };
        let a = at(leg.ankle);
        let Some((rid, w)) = wts[li][f] else { return stride.filter(|_| (a - pose.pos(rig, leg.ankle)).length() > 1e-5).map(|_| a) };
        let run = &runs[li][rid];
        match (run.phase, leg.toe) {
            (Phase::Toe, Some(t)) => {
                let tp = at(t);
                let goal = tp + (locks[li][rid] - tp) * w;
                Some(goal - (pose.pos(rig, t) - pose.pos(rig, leg.ankle)))
            }
            _ => Some(a + (locks[li][rid] - a) * w),
        }
    };

    let mut pelvis_max = 0.0f32;
    let plant_on = opts.feet && !plan.legs.is_empty();
    let hands_on = opts.hands && biped && !plan.arms.is_empty();
    let warp = opts.warp.filter(|w| plant_on && w.alpha > 0.0 && w.yaw_deg.abs() > 1e-6);
    let lim = opts.pelvis.filter(|_| plant_on);
    let arm_ratio: Vec<f32> = plan.arms.iter().map(|a| hands::arm_length(rig, a) / hands::source_length(&src[0].pos, a).max(1e-6)).collect();
    let leg_total: Vec<f32> = plan
        .legs
        .iter()
        .map(|l| {
            let (a, b) = plant::reach_of(rig, l);
            a + b
        })
        .collect();
    let height_t = (hips_rest.y - y_ank_t).max(1e-3);
    let mut warp_report = Value::Null;
    let mut pelvis_report = Value::Null;
    let mut hands_stats: Vec<hands::Stat> = plan.arms.iter().map(|_| hands::Stat::new()).collect();
    let mut released_report: Vec<usize> = vec![0; plan.legs.len()];
    let planted_passes: Option<Vec<Pass>> = if plant_on || hands_on {
        let mut raw = vec![Vec3::ZERO; nf];
        if plant_on {
            for f in 0..nf {
                let mut best = Vec3::ZERO;
                for (li, leg) in plan.legs.iter().enumerate() {
                    if let Some(goal) = goal_with(&wts, &fk[f].0, li, f, hips_pos[f], Vec3::ZERO) {
                        let (l1, l2) = plant::reach_of(rig, leg);
                        let need = plant::need_offset(fk[f].0.pos(rig, leg.hip) + (hips_w[f] - hips_pos[f]), goal, l1 + l2);
                        if need.length_squared() > best.length_squared() {
                            best = need;
                        }
                    }
                }
                raw[f] = best;
            }
        }
        let off = match lim {
            Some(p) => plant::limit_offsets(&raw, ramp, p.vertical * height_t, p.speed * height_t / fps),
            None if plant_on => plant::smooth_offsets(&raw, ramp),
            None => raw.clone(),
        };
        pelvis_max = off.iter().map(|o| o.length()).fold(0.0, f32::max);
        let smax = lim.map_or(0.03, |p| p.stretch_max);
        let leg_sub: Vec<bool> = (0..rig.len())
            .map(|j| {
                let mut up = Some(j);
                while let Some(u) = up {
                    if u == plan.hips_t || plan.legs.iter().any(|l| l.hip == u) {
                        return true;
                    }
                    up = rig.joint_ancestor(u);
                }
                false
            })
            .collect();
        let turn = |d: &mut Vec<Option<Quat>>, a: f32, spine: f32| {
            if a == 0.0 {
                return;
            }
            let full = Quat::from_axis_angle(Vec3::Y, a);
            let part = Quat::from_axis_angle(Vec3::Y, a * (1.0 - spine));
            for (j, slot) in d.iter_mut().enumerate() {
                if let Some(q) = slot {
                    let t = if j == plan.hips_t || leg_sub[j] { full } else { part };
                    *q = (t * *q).normalize();
                }
            }
        };
        let mut warp_a = vec![0.0f32; nf];
        let mut kfac: Vec<Vec<f32>> = vec![vec![1.0; nf]; plan.legs.len()];
        let mut rel: Vec<Vec<bool>> = vec![vec![false; nf]; plan.legs.len()];
        if warp.is_some() || lim.is_some() {
            let want = warp.map_or(0.0, |w| (w.yaw_deg * w.alpha).to_radians());
            for f in 0..nf {
                let hp = hips_w[f] + off[f];
                let try_a = |a: f32| -> (rigfk::Pose, Vec<Option<Quat>>) {
                    let mut d = desired[f].clone();
                    turn(&mut d, a, warp.map_or(0.0, |w| w.spine));
                    (rig.pose(&d, Some((plan.hips_t, hp))), d)
                };
                let reach_ok = |pose: &rigfk::Pose| -> bool {
                    plan.legs.iter().enumerate().all(|(li, leg)| match (wts[li][f], goal_with(&wts, pose, li, f, hp, off[f])) {
                        (Some((_, w)), Some(goal)) if w >= 0.999 => (goal - pose.pos(rig, leg.hip)).length() <= (1.0 + smax) * leg_total[li],
                        _ => true,
                    })
                };
                let mut a = want;
                if want != 0.0 && !reach_ok(&try_a(want).0) {
                    let (mut lo, mut hi) = (0.0f32, want);
                    for _ in 0..8 {
                        let mid = 0.5 * (lo + hi);
                        if reach_ok(&try_a(mid).0) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    a = lo;
                }
                warp_a[f] = a;
                if lim.is_some() {
                    let (pose0, _) = try_a(a);
                    for (li, leg) in plan.legs.iter().enumerate() {
                        if let Some(goal) = goal_with(&wts, &pose0, li, f, hp, off[f]) {
                            let r = (goal - pose0.pos(rig, leg.hip)).length() / leg_total[li].max(1e-6);
                            if r > 1.0 + 1e-4 {
                                if r - 1.0 <= smax {
                                    kfac[li][f] = (r * 1.0005).min(1.0 + smax);
                                } else {
                                    kfac[li][f] = 1.0 + smax;
                                    rel[li][f] = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut wts_eff = wts.clone();
        if let Some(p) = lim {
            let r = p.release_frames.max(1);
            for li in 0..plan.legs.len() {
                for (f, on) in rel[li].iter().enumerate() {
                    if !on {
                        continue;
                    }
                    released_report[li] += 1;
                    for dd in 0..=r {
                        let k = dd as f32 / r as f32;
                        for g in [f.checked_sub(dd), (f + dd < nf).then_some(f + dd)].into_iter().flatten() {
                            if let Some((id, w)) = wts_eff[li][g] {
                                wts_eff[li][g] = Some((id, w.min(k)));
                            }
                        }
                    }
                }
            }
        }
        let mut poles: Vec<Option<Vec3>> = vec![None; plan.legs.len()];
        let mut arm_poles: Vec<Option<Vec3>> = vec![None; plan.arms.len()];
        let mut ctl = plant::control_pose(rig, doc);
        let mut out = Vec::with_capacity(nf);
        let mut stretch_frames = 0usize;
        let mut stretch_top = 0.0f32;
        for f in 0..nf {
            let hp = hips_w[f] + off[f];
            let mut d = desired[f].clone();
            turn(&mut d, warp_a[f], warp.map_or(0.0, |w| w.spine));
            let mut stretch: Vec<(usize, f32)> = Vec::new();
            for (li, l) in plan.legs.iter().enumerate() {
                let k = kfac[li][f];
                if k > 1.0 {
                    stretch.extend(l.chain.iter().take(l.ankle_at + 1).skip(1).map(|j| (*j, k)));
                }
            }
            if !stretch.is_empty() {
                stretch_frames += 1;
                stretch_top = stretch_top.max(stretch.iter().map(|s| s.1 - 1.0).fold(0.0, f32::max));
            }
            let pose_a = rig.pose_stretched(&d, Some((plan.hips_t, hp)), &stretch);
            if plant_on {
                for (li, leg) in plan.legs.iter().enumerate() {
                    if let Some(goal) = goal_with(&wts_eff, &pose_a, li, f, hp, off[f]) {
                        if leg.hock_at.is_some() {
                            plant::solve_leg3(rig, &mut ctl, &pose_a, leg, goal, &mut poles[li], &mut d);
                        } else {
                            plant::solve_leg(rig, &pose_a, leg, goal, &mut poles[li], &mut d, kfac[li][f]);
                        }
                    }
                }
            }
            let mut goals: Vec<Vec3> = Vec::new();
            if hands_on {
                for (ai, arm) in plan.arms.iter().enumerate() {
                    let aim = Quat::from_axis_angle(Vec3::Y, warp_a[f] * (1.0 - warp.map_or(0.0, |w| w.spine)));
                    let goal = pose_a.pos(rig, arm.hip) + aim * ((src[f].pos[arm.src_ankle] - src[f].pos[arm.src_hip]) * arm_ratio[ai]);
                    goals.push(goal);
                    hands_stats[ai].fk.push((pose_a.pos(rig, arm.ankle) - goal).length());
                    let mut solved = d.clone();
                    plant::solve_leg(rig, &pose_a, arm, goal, &mut arm_poles[ai], &mut solved, 1.0);
                    for &j in arm.chain.iter().take(2) {
                        if let (Some(a), Some(b)) = (d[j], solved[j]) {
                            d[j] = Some(a.slerp(b, opts.hands_alpha.clamp(0.0, 1.0)).normalize());
                        }
                    }
                }
            }
            if twist_on {
                twist::apply(&plan.twist, &mut tw_pl, rig, &mut d, &mut tstats);
            }
            let pose_b = rig.pose_stretched(&d, Some((plan.hips_t, hp)), &stretch);
            for (ai, arm) in plan.arms.iter().enumerate().take(goals.len()) {
                hands_stats[ai].ik.push((pose_b.pos(rig, arm.ankle) - goals[ai]).length());
            }
            out.push(Pass { rot: pose_b.rot, hips: pose_b.hips, stretch });
        }
        if let Some(w) = warp {
            let want = (w.yaw_deg * w.alpha).to_radians();
            warp_report = json!({"yaw_degrees": w.yaw_deg, "alpha": w.alpha, "spine": w.spine, "applied_max_degrees": (warp_a.iter().map(|a| a.abs()).fold(0.0, f32::max).to_degrees() * 100.0).round() / 100.0, "clamped_frames": warp_a.iter().filter(|a| (a.abs() - want.abs()).abs() > 1e-4).count()});
        }
        if let Some(p) = lim {
            pelvis_report = json!({
                "limit": true,
                "vertical": p.vertical,
                "speed": p.speed,
                "stretch_max": p.stretch_max,
                "release_frames": p.release_frames,
                "max_offset_mm": (pelvis_max * tunit * 10000.0).round() / 10.0,
                "max_offset_leg_lengths": (pelvis_max / height_t * 1000.0).round() / 1000.0,
                "max_speed_leg_lengths_per_s": (off.windows(2).map(|w| (w[1] - w[0]).length()).fold(0.0, f32::max) * fps / height_t * 1000.0).round() / 1000.0,
                "stretch_frames": stretch_frames,
                "stretch_max_applied": (stretch_top * 10000.0).round() / 10000.0,
                "released": plan.legs.iter().zip(&released_report).filter(|(_, n)| **n > 0).map(|(l, n)| json!({"leg": l.side, "frames": n})).collect::<Vec<_>>(),
            });
        }
        Some(out)
    } else {
        None
    };
    let mut clip = match &planted_passes {
        Some(p) => clip_from(&plan, p, &name, &motion.source, fps, &twist_joints),
        None => before_clip.clone(),
    };
    for (j, x) in plan.x.iter().enumerate() {
        let Some(series) = x.as_ref().and_then(|x| motion.scales.get(x.a)).filter(|v| !v.is_empty()) else { continue };
        let (src_rest, own) = (motion.joints[plan.x[j].as_ref().map_or(0, |x| x.a)].rest_s, rig.rest_s[rig.node_of[j]]);
        let ratio = |k: usize, v: f32| if src_rest[k].abs() > 1e-9 { own[k] * v / src_rest[k] } else { own[k] };
        clip.scales.push(frg_core::ScaleTrack {
            joint: rig.names[j].clone(),
            times: (0..series.len()).map(|f| f as f32 / fps).collect(),
            scales: series.iter().map(|v| [ratio(0, v[0]), ratio(1, v[1]), ratio(2, v[2])]).collect(),
        });
    }

    let mut stances = Vec::new();
    if !plan.legs.is_empty() {
        let mut nodes: Vec<usize> = Vec::new();
        for leg in &plan.legs {
            nodes.push(rig.node_of[leg.ankle]);
            nodes.push(leg.toe.map_or(rig.node_of[leg.ankle], |t| rig.node_of[t]));
        }
        let before_pts = world_points(doc, &before_clip, &nodes, nf, fps)?;
        let after_pts = if planted_passes.is_some() { world_points(doc, &clip, &nodes, nf, fps)? } else { before_pts.clone() };
        for (li, leg) in plan.legs.iter().enumerate() {
            for r in &runs[li] {
                let toe_phase = r.phase == Phase::Toe && leg.toe.is_some();
                let (sj, slot) = if toe_phase { (leg.src_toe.unwrap_or(leg.src_ankle), li * 2 + 1) } else { (leg.src_ankle, li * 2) };
                let range = r.start..=r.end;
                let src_pts: Vec<Vec3> = range.clone().map(|f| src[f].pos[sj]).collect();
                let b: Vec<Vec3> = range.clone().map(|f| before_pts[slot][f]).collect();
                let a: Vec<Vec3> = range.map(|f| after_pts[slot][f]).collect();
                stances.push(Stance {
                    leg: leg.side.to_string(),
                    point: if toe_phase { "toe" } else { "ankle" },
                    start: r.start,
                    end: r.end,
                    source_mm: extent(&src_pts, unit),
                    before_mm: extent(&b, tunit),
                    after_mm: extent(&a, tunit),
                });
            }
        }
    }

    let mut curve = None;
    if opts.root != RootMode::Keep {
        curve = apply_root_motion(doc, &mut clip, opts.root).ok().flatten();
    }
    let win = ((0.3 * fps).round() as usize).max(1);
    let (mut max_tog, mut min_plant, mut plants) = (0usize, f32::INFINITY, 0usize);
    for (ph, rs) in phases.iter().zip(&runs) {
        let st: Vec<bool> = ph.iter().map(|p| *p != Phase::Free).collect();
        let edges: Vec<usize> = (1..st.len()).filter(|i| st[*i] != st[*i - 1]).collect();
        for (k, &e) in edges.iter().enumerate() {
            max_tog = max_tog.max(edges[k..].iter().take_while(|x| **x < e + win).count());
        }
        plants += rs.len();
        for r in rs {
            min_plant = min_plant.min((r.end - r.start + 1) as f32 / fps);
        }
    }
    let sections: Vec<Value> = plan
        .twist
        .iter()
        .map(|s| {
            json!({
                "limb": s.limb,
                "segment": if s.upper { "upper" } else { "lower" },
                "from": rig.names[s.a],
                "to": rig.names[s.b],
                "joints": s.joints.iter().map(|j| rig.names[j.joint].clone()).collect::<Vec<_>>(),
                "weights": s.joints.iter().map(|j| (j.w * 1000.0).round() / 1000.0).collect::<Vec<_>>(),
                "rest_length_audit_mm": (s.audit_mm * 1000.0).round() / 1000.0,
            })
        })
        .collect();
    let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
    let animal_legs: Vec<Value> = leg_contact
        .iter()
        .zip(&plan.legs)
        .map(|(c, l)| {
            json!({"leg": l.side, "stances": c.stances, "duty": r3(c.duty), "min_stance_s": r3(c.min_stance_s), "median_stance_s": r3(c.median_stance_s), "flagged_short": c.flagged_short, "floor_offset_m": r3(c.floor_offset * ratio * tunit), "speed_threshold_mps": r3(c.speed_threshold * ratio * tunit), "height_threshold_m": r3(c.height_threshold * ratio * tunit)})
        })
        .collect();
    let hands_report = if hands_on {
        json!({"mode": "ik", "alpha": opts.hands_alpha, "arms": plan.arms.iter().zip(&hands_stats).map(|(a, s)| s.json(a.side, tunit)).collect::<Vec<_>>()})
    } else if opts.hands && !biped {
        json!({"mode": "ignored", "reason": "hand goals are for biped arms; the front legs of a quadruped are planted like the other legs"})
    } else {
        Value::Null
    };
    let extra = json!({
        "contact": {"mode": if hyst { "hysteresis" } else { "basic" }, "detector": if animal { "animal" } else if hyst { "biped_hysteresis" } else { "biped_basic" }, "plants": plants, "min_plant_s": if min_plant.is_finite() { json!((min_plant * 1000.0).round() / 1000.0) } else { Value::Null }, "max_toggles_300ms": max_tog, "legs": animal_legs, "ground_speed": ground_note},
        "hands": hands_report,
        "orient_warp": warp_report,
        "pelvis": pelvis_report,
        "twist": {"mode": if opts.twist { "auto" } else { "off" }, "applied": twist_on, "sections": sections, "max_error_deg": tstats.max_error_deg, "max_turns": tstats.turns},
        "legs": plan.legs.iter().map(|l| json!({"leg": l.side, "solver": if l.hock_at.is_some() { "leg3" } else { "two_bone" }})).collect::<Vec<_>>(),
        "stride": stride.map(|s| json!({"forwards": s.forwards, "splay": s.splay, "sideways": s.sideways, "alpha": s.alpha, "travel": s.travel, "direction": [fwd.x, fwd.y, fwd.z]})),
    });
    let report = Report {
        extra,
        mapped: plan.x.iter().flatten().count(),
        unmapped: plan.unmapped.clone(),
        scale: ratio,
        scale_source,
        yaw_deg: plan.yaw_deg,
        frames: nf,
        fps,
        chains: plan.chains.iter().map(|c| (c.name.clone(), c.target.clone(), c.source.clone(), c.anchors, c.edited)).collect(),
        stances,
        pelvis_drop_mm: pelvis_max * tunit * 1000.0,
        planted: planted_passes.is_some(),
        legs: if biped { Vec::new() } else { plan.legs.iter().map(|l| l.side.to_string()).collect() },
    };
    Ok(Retargeted { clip, report, root: curve })
}

pub struct ChainView {
    pub name: String,
    pub kind: String,
    pub source: Vec<String>,
    pub target: Vec<String>,
    pub enabled: bool,
    pub edited: bool,
}

pub fn chain_views(doc: &Document) -> Result<Vec<ChainView>, String> {
    let rig = Rig::new(doc)?;
    let canon = chains::target_canon(doc, &rig.names);
    let off = chains::disabled(doc);
    let mut shown = doc.clone();
    if let Some(map) = shown.ext.get_mut(chains::EXT).and_then(Value::as_object_mut) {
        map.remove("disabled");
    }
    Ok(chains::target_chains(&shown, &rig.names, &canon)
        .into_iter()
        .map(|c| ChainView {
            enabled: !off.contains(&c.name),
            name: c.name,
            kind: c.kind.to_string(),
            source: c.slots,
            target: c.joints.iter().map(|j| rig.names[*j].clone()).collect(),
            edited: c.edited,
        })
        .collect())
}

pub fn canonical_joints(doc: &Document) -> Result<Vec<(String, String)>, String> {
    let rig = Rig::new(doc)?;
    let canon = chains::target_canon(doc, &rig.names);
    let at = |slot: &str| canon.iter().position(|c| c.as_deref() == Some(slot));
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(i) = at("hips") {
        out.push(("hips".to_string(), rig.names[i].clone()));
    }
    for chain in chains::target_chains(doc, &rig.names, &canon) {
        if chain.slots.is_empty() {
            continue;
        }
        let aligned = chain.joints.len() == chain.slots.len();
        for (k, &j) in chain.joints.iter().enumerate() {
            let slot = canon[j].as_ref().filter(|c| chain.slots.contains(c)).cloned().or_else(|| if chain.edited && aligned { chain.slots.get(k).cloned() } else { None });
            if let Some(slot) = slot {
                if !out.iter().any(|(s, _)| *s == slot) {
                    out.push((slot, rig.names[j].clone()));
                }
            }
        }
    }
    if !out.iter().any(|(s, _)| s == "hips") {
        let joint = |slot: &str| out.iter().find(|(s, _)| s == slot).and_then(|(_, n)| rig.names.iter().position(|x| x == n));
        if let (Some(l), Some(r)) = (joint("leftUpperLeg"), joint("rightUpperLeg")) {
            if let (Some(pl), Some(pr)) = (rig.parent[l], rig.parent[r]) {
                if pl == pr {
                    out.insert(0, ("hips".to_string(), rig.names[pl].clone()));
                }
            }
        }
    }
    Ok(out)
}

pub fn source_pose(motion: &Motion, time: f32) -> Vec<(String, Option<usize>, [f32; 3])> {
    let f = ((time * motion.fps).round().max(0.0) as usize).min(motion.frames.saturating_sub(1));
    let w = motion.world(if motion.frames == 0 { None } else { Some(f) });
    motion.joints.iter().enumerate().map(|(i, j)| (j.name.clone(), j.parent, w.mat[i].w_axis.truncate().to_array())).collect()
}
