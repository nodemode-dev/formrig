use std::collections::{BTreeMap, HashMap};

use frg_core::{Clip as CoreClip, Document, Track as CoreTrack};
use frg_motion::{Clip, ClipPose, NameMap, RootMotion};
use frg_pose::{Bone, Skeleton};
use glam::{Mat3, Mat4, Quat, Vec3};
use serde_json::{json, Value};

const REQUIRED: [&str; 7] = ["pelvis", "thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r"];
const SNAP_DEGREES: f32 = 4.0;
const SOLE_SAMPLES: usize = 96;
const SOLE_BAND: f32 = 0.025;

fn slot_table() -> Vec<(String, Vec<String>)> {
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out: Vec<(String, Vec<String>)> = vec![
        ("pelvis".into(), list(&["hips"])),
        ("spine".into(), list(&["spine", "chest", "upperChest"])),
        ("neck".into(), list(&["neck"])),
        ("head".into(), list(&["head"])),
        ("jaw".into(), list(&["jaw"])),
    ];
    for (tag, side) in [("l", "left"), ("r", "right")] {
        let sided = |parts: &[&str]| parts.iter().map(|p| format!("{side}{p}")).collect::<Vec<_>>();
        out.push((format!("eye_{tag}"), sided(&["Eye"])));
        out.push((format!("clavicle_{tag}"), sided(&["Shoulder"])));
        out.push((format!("upperarm_{tag}"), sided(&["UpperArm"])));
        out.push((format!("lowerarm_{tag}"), sided(&["LowerArm"])));
        out.push((format!("hand_{tag}"), sided(&["Hand"])));
        out.push((format!("thumb_{tag}"), sided(&["ThumbMetacarpal", "ThumbProximal", "ThumbDistal"])));
        out.push((format!("index_{tag}"), sided(&["IndexProximal", "IndexIntermediate", "IndexDistal"])));
        out.push((format!("middle_{tag}"), sided(&["MiddleProximal", "MiddleIntermediate", "MiddleDistal"])));
        out.push((format!("ring_{tag}"), sided(&["RingProximal", "RingIntermediate", "RingDistal"])));
        out.push((format!("pinky_{tag}"), sided(&["LittleProximal", "LittleIntermediate", "LittleDistal"])));
        out.push((format!("thigh_{tag}"), sided(&["UpperLeg"])));
        out.push((format!("shin_{tag}"), sided(&["LowerLeg"])));
        out.push((format!("foot_{tag}"), sided(&["Foot"])));
        out.push((format!("toe_{tag}"), sided(&["Toes"])));
    }
    out
}

fn slots_of(by_slot: &HashMap<&str, &str>) -> Vec<(String, Vec<String>)> {
    let mut slots: Vec<(String, Vec<String>)> = Vec::new();
    for (slot, canonical) in slot_table() {
        let joints: Vec<String> = canonical.iter().filter_map(|c| by_slot.get(c.as_str()).map(|n| n.to_string())).collect();
        if !joints.is_empty() {
            slots.push((slot, joints));
        }
    }
    slots
}

/// The character's frg-motion name map alone, for callers that need the slots without a pose skeleton (the game
/// export); the same slots `Target::from_document` builds.
pub fn name_map(doc: &Document) -> Result<NameMap, String> {
    let canon = frg_retarget::canonical_joints(doc)?;
    let by_slot: HashMap<&str, &str> = canon.iter().map(|(s, j)| (s.as_str(), j.as_str())).collect();
    Ok(NameMap { skeleton: "formrig".into(), slots: slots_of(&by_slot) })
}

fn snap(v: Vec3) -> Vec3 {
    let axes = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
    let best = axes.iter().copied().max_by(|a, b| v.dot(*a).total_cmp(&v.dot(*b))).unwrap_or(Vec3::Y);
    if v.dot(best) >= SNAP_DEGREES.to_radians().cos() {
        best
    } else {
        v
    }
}

fn order_of(parents: &[Option<usize>]) -> Result<Vec<usize>, String> {
    let n = parents.len();
    let mut placed = vec![false; n];
    let mut order = Vec::with_capacity(n);
    while order.len() < n {
        let before = order.len();
        for j in 0..n {
            if !placed[j] && parents[j].is_none_or(|p| placed[p]) {
                placed[j] = true;
                order.push(j);
            }
        }
        if order.len() == before {
            return Err("the skeleton's joints form a loop".into());
        }
    }
    Ok(order)
}

fn rotation_of(m: &Mat4) -> Quat {
    let (_, r, _) = m.to_scale_rotation_translation();
    r.normalize()
}

fn uniform_scale(m: &Mat4) -> f32 {
    let s = (m.x_axis.truncate().length() + m.y_axis.truncate().length() + m.z_axis.truncate().length()) / 3.0;
    if s > 1e-9 {
        s
    } else {
        1.0
    }
}

#[derive(Debug, Clone)]
pub struct Target {
    pub skeleton: Skeleton,
    pub map: NameMap,
    pub joints: Vec<usize>,
    pub unit: f32,
    pub frame: Quat,
    pub floor: f32,
    pub sole_source: &'static str,
    pub warnings: Vec<String>,
    pub missing: Vec<String>,
    pre: Vec<Quat>,
    mid: Vec<Mat4>,
    mid_inv: Vec<Mat4>,
    pscale: Vec<f32>,
    root: Vec<bool>,
    node_q: Vec<Quat>,
}

impl Target {
    pub fn from_document(doc: &Document) -> Result<Target, String> {
        let sk = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()).ok_or("the document has no skeleton; import a rigged character or build a skeleton first")?;
        let unit = if doc.units.metres_per_unit > 0.0 { doc.units.metres_per_unit } else { 1.0 };
        let canon = frg_retarget::canonical_joints(doc)?;
        let by_slot: HashMap<&str, &str> = canon.iter().map(|(s, j)| (s.as_str(), j.as_str())).collect();
        let world = doc.world_matrices();
        let nj = sk.joints.len();
        let mut joint_of_node: HashMap<usize, usize> = HashMap::new();
        for (j, joint) in sk.joints.iter().enumerate() {
            joint_of_node.entry(joint.node).or_insert(j);
        }
        let mut parent: Vec<Option<usize>> = vec![None; nj];
        let mut mid: Vec<Mat4> = vec![Mat4::IDENTITY; nj];
        for (j, joint) in sk.joints.iter().enumerate() {
            let mut stack: Vec<usize> = Vec::new();
            let mut up = doc.nodes.get(joint.node).and_then(|n| n.parent);
            let mut guard = 0;
            while let Some(u) = up {
                guard += 1;
                if guard > doc.nodes.len() {
                    return Err("the node tree has a loop".into());
                }
                if let Some(&pj) = joint_of_node.get(&u) {
                    if pj != j {
                        parent[j] = Some(pj);
                        break;
                    }
                }
                stack.push(u);
                up = doc.nodes[u].parent;
            }
            let mut m = Mat4::IDENTITY;
            for &u in stack.iter().rev() {
                m *= doc.nodes[u].local_matrix();
            }
            mid[j] = m;
        }
        let order = order_of(&parent)?;
        let mut at = vec![usize::MAX; nj];
        for (k, &j) in order.iter().enumerate() {
            at[j] = k;
        }

        let pos_doc: Vec<Vec3> = (0..nj).map(|j| world[sk.joints[j].node].w_axis.truncate() * unit).collect();
        let rot_doc: Vec<Quat> = (0..nj).map(|j| rotation_of(&world[sk.joints[j].node])).collect();
        let named: HashMap<&str, usize> = sk.joints.iter().enumerate().map(|(j, x)| (x.name.as_str(), j)).collect();
        let joint_for = |slot: &str| by_slot.get(slot).and_then(|n| named.get(n).copied());
        let need = |slot: &str| joint_for(slot).ok_or_else(|| format!("the skeleton needs a joint for {slot}; check the chain map in Retarget"));
        let hips = need("hips")?;
        let head = joint_for("head").or_else(|| joint_for("neck")).ok_or("the skeleton needs a head or neck joint")?;
        let (left_leg, right_leg) = (need("leftUpperLeg")?, need("rightUpperLeg")?);
        let up_raw = (pos_doc[head] - pos_doc[hips]).try_normalize().ok_or("the head sits on the hips")?;
        let across = pos_doc[left_leg] - pos_doc[right_leg];
        let left_raw = (across - up_raw * across.dot(up_raw)).try_normalize().ok_or("the legs sit one above the other")?;
        let up = snap(up_raw);
        let left_snapped = snap(left_raw);
        let left = (left_snapped - up * left_snapped.dot(up)).try_normalize().unwrap_or(left_raw);
        let forward = left.cross(up);
        let frame = Quat::from_mat3(&Mat3::from_cols(left, up, forward)).inverse().normalize();

        let mut warnings: Vec<String> = Vec::new();
        for (side, tag) in [("left", "l"), ("right", "r")] {
            if let (Some(foot), Some(toe)) = (joint_for(&format!("{side}Foot")), joint_for(&format!("{side}Toes"))) {
                if (pos_doc[toe] - pos_doc[foot]).dot(forward) < 0.0 {
                    warnings.push(format!("the {tag} foot points backwards in the character's frame; check that the left and right chains are not swapped"));
                }
            }
        }

        let foot_slots = [("leftFoot", "leftToes"), ("rightFoot", "rightToes")];
        let foot_joint: [Option<usize>; 2] = [joint_for(foot_slots[0].0), joint_for(foot_slots[1].0)];
        let group_of = |j: usize| -> Option<usize> {
            let mut at = Some(j);
            let mut guard = 0;
            while let Some(x) = at {
                if let Some(side) = foot_joint.iter().position(|f| *f == Some(x)) {
                    return Some(side);
                }
                guard += 1;
                if guard > nj {
                    return None;
                }
                at = parent[x];
            }
            None
        };
        let mut feet: [Vec<(usize, Vec3)>; 2] = [Vec::new(), Vec::new()];
        for mesh in &doc.meshes {
            let Some(set) = mesh.skin.first() else { continue };
            for (v, pos) in mesh.positions.iter().enumerate() {
                let (Some(js), Some(ws)) = (set.joints.get(v), set.weights.get(v)) else { continue };
                let strongest = (0..4).max_by(|a, b| ws[*a].total_cmp(&ws[*b])).unwrap_or(0);
                if ws[strongest] <= 0.0 {
                    continue;
                }
                let dominant = js[strongest] as usize;
                if dominant >= nj {
                    continue;
                }
                if let Some(side) = group_of(dominant) {
                    feet[side].push((dominant, frame * (Vec3::from(*pos) * unit)));
                }
            }
        }
        let lowest = feet.iter().flatten().map(|(_, p)| p.y).fold(f32::INFINITY, f32::min);
        let (floor, sole_source) = if lowest.is_finite() {
            (lowest, "mesh")
        } else {
            let guess = [("leftToes", "leftFoot"), ("rightToes", "rightFoot")]
                .iter()
                .filter_map(|(toe, foot)| joint_for(toe).map(|t| (frame * pos_doc[t]).y - 0.025).or_else(|| joint_for(foot).map(|f| (frame * pos_doc[f]).y - 0.08)))
                .fold(f32::INFINITY, f32::min);
            warnings.push("no skinned mesh is bound to the feet, so the floor is estimated from the foot joints".into());
            (if guess.is_finite() { guess } else { 0.0 }, "joints")
        };

        let shift = Vec3::new(0.0, floor, 0.0);
        let world_r: Vec<Quat> = (0..nj).map(|j| (frame * rot_doc[j]).normalize()).collect();
        let world_p: Vec<Vec3> = (0..nj).map(|j| frame * pos_doc[j] - shift).collect();
        let mut names = Vec::with_capacity(nj);
        let mut parents: Vec<Option<usize>> = Vec::with_capacity(nj);
        let mut rest: Vec<Bone> = Vec::with_capacity(nj);
        let mut pre = Vec::with_capacity(nj);
        let mut mids = Vec::with_capacity(nj);
        let mut mid_inv = Vec::with_capacity(nj);
        let mut pscale = Vec::with_capacity(nj);
        let mut root = Vec::with_capacity(nj);
        let mut node_q = Vec::with_capacity(nj);
        for &j in &order {
            let node = &doc.nodes[sk.joints[j].node];
            let q = Quat::from_array(node.rotation);
            let q = if q.length_squared() > 0.0 { q.normalize() } else { Quat::IDENTITY };
            let bone = match parent[j] {
                Some(p) => {
                    let inv = world_r[p].inverse();
                    Bone { t: inv * (world_p[j] - world_p[p]), r: (inv * world_r[j]).normalize(), s: 1.0 }
                }
                None => Bone { t: world_p[j], r: world_r[j], s: 1.0 },
            };
            names.push(sk.joints[j].name.clone());
            parents.push(parent[j].map(|p| at[p]));
            pre.push((bone.r * q.inverse()).normalize());
            rest.push(bone);
            mids.push(mid[j]);
            mid_inv.push(mid[j].inverse());
            pscale.push(parent[j].map_or(1.0, |p| uniform_scale(&world[sk.joints[p].node])));
            root.push(parent[j].is_none());
            node_q.push(q);
        }

        let pose_of = |slot: &str| joint_for(slot).map(|j| at[j]);
        let mut roles: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut put = |role: &str, slots: &[&str]| {
            let ids: Vec<usize> = slots.iter().filter_map(|s| pose_of(s)).collect();
            if !ids.is_empty() {
                roles.insert(role.to_string(), ids);
            }
        };
        put("pelvis", &["hips"]);
        put("spine", &["spine", "chest", "upperChest"]);
        put("neck", &["neck"]);
        put("head", &["head"]);
        for (tag, side) in [("l", "left"), ("r", "right")] {
            for (role, part) in [("clavicle", "Shoulder"), ("upperarm", "UpperArm"), ("lowerarm", "LowerArm"), ("hand", "Hand"), ("thigh", "UpperLeg"), ("shin", "LowerLeg"), ("foot", "Foot"), ("toe", "Toes")] {
                put(&format!("{role}_{tag}"), &[&format!("{side}{part}")]);
            }
        }

        let mut skeleton = Skeleton::new("formrig", names, parents, rest, roles)?;
        let w = skeleton.world(&skeleton.rest_rotations(), Vec3::ZERO);
        for (side, foot) in [("leftFoot", 0usize), ("rightFoot", 1usize)] {
            let Some(f) = pose_of(side) else { continue };
            let list = &feet[foot];
            let sole = list.iter().map(|(_, p)| p.y - floor).fold(f32::INFINITY, f32::min);
            if !sole.is_finite() {
                continue;
            }
            skeleton.clearance[foot] = (w[f].p.y - sole).max(0.0);
            let mut near: Vec<(usize, Vec3)> = list.iter().map(|(j, p)| (at[*j], *p - shift)).filter(|(_, p)| p.y < sole + SOLE_BAND).collect();
            near.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.0.cmp(&b.0)));
            let stride = near.len().div_ceil(SOLE_SAMPLES).max(1);
            let samples: Vec<(usize, Vec3)> = near.iter().step_by(stride).map(|(j, p)| (*j, w[*j].r.inverse() * (*p - w[*j].p))).collect();
            if !samples.is_empty() {
                skeleton.soles[foot] = samples;
            }
        }

        let slots = slots_of(&by_slot);
        let missing: Vec<String> = REQUIRED.iter().filter(|r| !slots.iter().any(|(s, _)| s == *r)).map(|r| r.to_string()).collect();
        Ok(Target {
            skeleton,
            map: NameMap { skeleton: "formrig".into(), slots },
            joints: order,
            unit,
            frame,
            floor,
            sole_source,
            warnings,
            missing,
            pre,
            mid: mids,
            mid_inv,
            pscale,
            root,
            node_q,
        })
    }

    pub fn goal(&self, point: Vec3) -> Vec3 {
        self.frame * (point * self.unit) - Vec3::new(0.0, self.floor, 0.0)
    }

    fn node_translation(&self, k: usize, t: Vec3) -> Vec3 {
        let local = if self.root[k] { (self.frame.inverse() * (t + Vec3::new(0.0, self.floor, 0.0))) / self.unit } else { t / (self.pscale[k] * self.unit) };
        self.mid_inv[k].transform_point3(local)
    }

    fn pose_translation(&self, k: usize, t: Vec3) -> Vec3 {
        let local = self.mid[k].transform_point3(t);
        if self.root[k] {
            self.frame * (local * self.unit) - Vec3::new(0.0, self.floor, 0.0)
        } else {
            local * self.pscale[k] * self.unit
        }
    }

    pub fn to_core(&self, clip: &Clip, name: &str, source: &str) -> CoreClip {
        let frames = clip.frames;
        let fps = clip.fps;
        let poses: Vec<ClipPose> = (0..frames).map(|i| clip.frame(i)).collect();
        let mut tracks: Vec<CoreTrack> = Vec::new();
        for k in 0..self.skeleton.len() {
            let turns = clip.rotations.iter().any(|(j, _)| *j == k);
            let moves = clip.translations.iter().any(|m| m.joint == k);
            if !turns && !moves {
                continue;
            }
            let mut track = CoreTrack { joint: self.skeleton.names[k].clone(), ..CoreTrack::default() };
            for (i, p) in poses.iter().enumerate() {
                let mut q = (self.pre[k].inverse() * p.rotations[k]).normalize();
                if let Some(prev) = track.rotations.last() {
                    if Quat::from_array(*prev).dot(q) < 0.0 {
                        q = -q;
                    }
                }
                track.times.push(i as f32 / fps);
                track.rotations.push(q.to_array());
                if moves {
                    track.translations.push(self.node_translation(k, p.translations[k]).to_array());
                }
            }
            tracks.push(track);
        }
        CoreClip { name: name.to_string(), source: source.to_string(), fps, duration: frames.saturating_sub(1) as f32 / fps, tracks, ..CoreClip::default() }
    }

    pub fn from_core(&self, clip: &CoreClip) -> Result<Clip, String> {
        let fps = if clip.fps > 0.0 { clip.fps } else { 30.0 };
        let frames = (clip.duration * fps).round().max(0.0) as usize + 1;
        let skeleton = frg_motion::clip_skeleton(&self.skeleton);
        let by_joint: Vec<Option<&CoreTrack>> = self.skeleton.names.iter().map(|n| clip.tracks.iter().find(|t| t.joint == *n)).collect();
        let mut poses: Vec<ClipPose> = Vec::with_capacity(frames);
        for i in 0..frames {
            let time = i as f32 / fps;
            let mut rotations = Vec::with_capacity(self.skeleton.len());
            let mut translations = Vec::with_capacity(self.skeleton.len());
            for (k, track) in by_joint.iter().enumerate() {
                let (q, t) = track.and_then(|tr| frg_anim::sample(tr, time)).unwrap_or((self.node_q[k], None));
                rotations.push((self.pre[k] * q.normalize()).normalize());
                translations.push(match t {
                    Some(v) => self.pose_translation(k, v),
                    None => skeleton.bind_t[k],
                });
            }
            poses.push(ClipPose { rotations, translations });
        }
        Clip::from_poses(&clip.name, fps, RootMotion::Ground, false, skeleton, &poses, 1e-4)
    }

    pub fn summary(&self) -> Value {
        let slots: Vec<Value> = self.map.slots.iter().map(|(s, j)| json!({"slot": s, "joints": j})).collect();
        json!({
            "joints": self.skeleton.len(),
            "slots": slots,
            "missing": self.missing,
            "ready": self.missing.is_empty(),
            "unit_metres": self.unit,
            "turned": self.frame.angle_between(Quat::IDENTITY) > 1e-3,
            "floor_m": self.floor,
            "soles": self.sole_source,
            "clearance_mm": [self.skeleton.clearance[0] * 1000.0, self.skeleton.clearance[1] * 1000.0],
            "warnings": self.warnings,
        })
    }
}
