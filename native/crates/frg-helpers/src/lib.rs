mod build;
mod names;
mod split;

use frg_core::Document;
use glam::Vec3;
use serde_json::{json, Value};

use split::{Crotch, Twist, Volume};

pub const KEY: &str = "helpers";
const TWIST_PREFIX: &str = "helper.twist.";
const VOL_PREFIX: &str = "helper.vol.";

#[derive(Debug, Clone, Copy)]
pub struct Tune {
    pub share: f32,
    pub radius: f32,
    pub gamma: f32,
    pub fraction: f32,
    pub bias: f32,
    pub pure: f32,
    pub pure_p: f32,
    pub crotch: f32,
    pub reach: f32,
    pub pure_hip: f32,
    pub pure_hip_p: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Tune { share: 0.5, radius: 0.8, gamma: 1.0, fraction: 0.5, bias: 0.0, pure: 0.0, pure_p: 0.0, crotch: 0.0, reach: 0.6, pure_hip: 0.5, pure_hip_p: 0.5 }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub twist: [usize; 4],
    pub volume: [bool; 5],
    pub tune: Tune,
}

impl Default for Options {
    fn default() -> Self {
        Options { twist: [2, 2, 2, 1], volume: [true, true, false, false, false], tune: Tune::default() }
    }
}

const TWIST_NAMES: [&str; 4] = ["upper_arm", "forearm", "thigh", "shin"];
const VOLUME_NAMES: [&str; 5] = ["hips", "knees", "elbows", "shoulders", "wrists"];

fn side_name(side: i8) -> &'static str {
    if side > 0 {
        "left"
    } else {
        "right"
    }
}

struct SegPlan {
    which: usize,
    side: i8,
    a: usize,
    b: usize,
    count: usize,
}

struct VolPlan {
    which: usize,
    side: i8,
    joint: usize,
    parent: usize,
    next: usize,
}

pub fn add(doc: &mut Document, opts: &Options) -> Result<Value, String> {
    if doc.skeleton.as_ref().is_none_or(|k| k.joints.is_empty()) {
        return Err("build or import a skeleton first".into());
    }
    if !doc.meshes.iter().any(|m| m.skinned()) {
        return Err("bind the skin first, helpers split existing weights".into());
    }
    if doc.ext.contains_key(KEY) {
        remove(doc, None)?;
    }
    let found = names::find(doc);
    let binds = build::binds(doc);
    let parents: Vec<Option<usize>> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.parent).collect()).unwrap_or_default();
    let mut skipped: Vec<String> = Vec::new();
    let mut segs: Vec<SegPlan> = Vec::new();
    let mut vols: Vec<VolPlan> = Vec::new();
    for (limbs, base) in [(&found.arms, 0usize), (&found.legs, 2usize)] {
        for ch in limbs {
            for (k, (a, b)) in [(ch.upper, ch.lower), (ch.lower, ch.end)].into_iter().enumerate() {
                let which = base + k;
                let count = opts.twist[which];
                if count == 0 {
                    continue;
                }
                match (a, b) {
                    (Some(a), Some(b)) if parents[b] == Some(a) => segs.push(SegPlan { which, side: ch.side, a, b, count }),
                    (Some(_), Some(_)) => skipped.push(format!("{} {}: other joints already sit between the two ends", side_name(ch.side), TWIST_NAMES[which])),
                    _ => skipped.push(format!("{} {}: joints not found by name", side_name(ch.side), TWIST_NAMES[which])),
                }
            }
        }
    }
    let wanted = |i: usize| opts.volume[i];
    for ch in &found.legs {
        if wanted(0) {
            match (ch.upper, ch.lower) {
                (Some(j), Some(n)) => match parents[j] {
                    Some(p) => vols.push(VolPlan { which: 0, side: ch.side, joint: j, parent: p, next: n }),
                    None => skipped.push(format!("{} hips: the thigh has no parent", side_name(ch.side))),
                },
                _ => skipped.push(format!("{} hips: leg joints not found by name", side_name(ch.side))),
            }
        }
        if wanted(1) {
            match (ch.lower, ch.end) {
                (Some(j), Some(n)) => match parents[j] {
                    Some(p) => vols.push(VolPlan { which: 1, side: ch.side, joint: j, parent: p, next: n }),
                    None => skipped.push(format!("{} knees: the shin has no parent", side_name(ch.side))),
                },
                _ => skipped.push(format!("{} knees: leg joints not found by name", side_name(ch.side))),
            }
        }
    }
    for ch in &found.arms {
        if wanted(2) {
            match (ch.lower, ch.end) {
                (Some(j), Some(n)) => match parents[j] {
                    Some(p) => vols.push(VolPlan { which: 2, side: ch.side, joint: j, parent: p, next: n }),
                    None => skipped.push(format!("{} elbows: the forearm has no parent", side_name(ch.side))),
                },
                _ => skipped.push(format!("{} elbows: arm joints not found by name", side_name(ch.side))),
            }
        }
        if wanted(3) {
            match (ch.upper, ch.lower) {
                (Some(j), Some(n)) => match parents[j] {
                    Some(p) => vols.push(VolPlan { which: 3, side: ch.side, joint: j, parent: p, next: n }),
                    None => skipped.push(format!("{} shoulders: the upper arm has no parent", side_name(ch.side))),
                },
                _ => skipped.push(format!("{} shoulders: arm joints not found by name", side_name(ch.side))),
            }
        }
        if wanted(4) {
            match (ch.end, ch.lower) {
                (Some(j), Some(n)) => match parents[j] {
                    Some(p) => vols.push(VolPlan { which: 4, side: ch.side, joint: j, parent: p, next: n }),
                    None => skipped.push(format!("{} wrists: the hand has no parent", side_name(ch.side))),
                },
                _ => skipped.push(format!("{} wrists: arm joints not found by name", side_name(ch.side))),
            }
        }
    }
    let names_now: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    let tune = opts.tune;
    let mut vol_ops: Vec<Volume> = Vec::new();
    let mut twist_ops: Vec<Twist> = Vec::new();
    let mut drivers: Vec<Value> = Vec::new();
    let mut vol_state: Vec<Value> = Vec::new();
    let mut twist_state: Vec<Value> = Vec::new();
    let mut crotch: Option<Crotch> = None;
    if opts.volume[0] && tune.crotch > 0.0 {
        if let (Some(l), Some(r)) = (found.legs[0].upper, found.legs[1].upper) {
            if parents[l].is_some() && parents[l] == parents[r] {
                let (pl, pr) = (binds[l].w_axis.truncate(), binds[r].w_axis.truncate());
                let across = Vec3::new(pl.x - pr.x, 0.0, pl.z - pr.z);
                if let Some(normal) = across.try_normalize() {
                    let hips = parents[l].unwrap_or(0);
                    crotch = Some(Crotch { legs: [l as u16, r as u16], hips: hips as u16, mid: (pl + pr) * 0.5, normal, half: across.length() * 0.5, amount: tune.crotch, reach: tune.reach });
                }
            }
        }
    }
    for p in &vols {
        let name = format!("{}_vol", names_now[p.joint]);
        let pj = binds[p.joint].w_axis.truncate();
        let len = if p.which == 4 { 0.45 * (binds[p.next].w_axis.truncate() - pj).length() } else { (binds[p.next].w_axis.truncate() - pj).length() };
        let frame = binds[p.joint];
        let index = build::insert_joint(doc, &name, p.parent, &frame, &binds[p.parent], pj)?;
        vol_ops.push(Volume { parent: p.parent as u16, joint: p.joint as u16, helper: index as u16, at: pj, radius: tune.radius * len, share: tune.share, gamma: tune.gamma, pure: if p.which == 0 { tune.pure_hip } else { tune.pure }, pure_p: if p.which == 0 { tune.pure_hip_p } else { tune.pure_p } });
        drivers.push(json!({
            "id": format!("{VOL_PREFIX}{name}"),
            "group": "helper",
            "kind": "copy_rotation",
            "source": {"joint": names_now[p.joint], "channel": "all", "frame": "parent"},
            "target": {"joint": name, "channel": "rotation"},
            "map": {"type": "linear", "in": [0.0, 1.0], "out": [0.0, 1.0], "clamp": false},
            "fraction": tune.fraction,
            "combine": "add"
        }));
        vol_state.push(json!({"kind": VOLUME_NAMES[p.which], "side": side_name(p.side), "joint": names_now[p.joint], "parent": names_now[p.parent], "helper": name, "fraction": tune.fraction}));
    }
    for p in &segs {
        let (pa, pb) = (binds[p.a].w_axis.truncate(), binds[p.b].w_axis.truncate());
        let frame = binds[p.a];
        let mut chain: Vec<(u16, f32)> = Vec::new();
        let mut helper_names: Vec<String> = Vec::new();
        let mut fractions: Vec<f32> = Vec::new();
        for k in 1..=p.count {
            let f = k as f32 / (p.count + 1) as f32;
            let name = format!("{}_twist_{:02}", names_now[p.a], k);
            let at: Vec3 = pa + (pb - pa) * f;
            let index = build::insert_joint(doc, &name, p.a, &frame, &binds[p.a], at)?;
            chain.push((index as u16, f));
            drivers.push(json!({
                "id": format!("{TWIST_PREFIX}{name}"),
                "group": "helper",
                "kind": "copy_rotation",
                "source": {"joint": names_now[p.b], "channel": "twist", "frame": "parent"},
                "target": {"joint": name, "channel": "rotation"},
                "map": {"type": "linear", "in": [0.0, 1.0], "out": [0.0, 1.0], "clamp": false},
                "fraction": f,
                "combine": "add"
            }));
            helper_names.push(name);
            fractions.push(f);
        }
        twist_ops.push(Twist { a: p.a as u16, from: pa, to: pb, chain, bias: tune.bias });
        twist_state.push(json!({"segment": TWIST_NAMES[p.which], "side": side_name(p.side), "joint": names_now[p.a], "next": names_now[p.b], "helpers": helper_names, "fractions": fractions}));
    }
    let mut changed = 0usize;
    let mut rec: Vec<Vec<Vec<(u32, f32)>>> = vec![vec![Vec::new(); doc.meshes.len()]; vol_ops.len()];
    for (mi, mesh) in doc.meshes.iter_mut().enumerate() {
        if !mesh.skinned() {
            continue;
        }
        let cap = split::cap_of(mesh);
        for v in 0..mesh.positions.len() {
            let pos = Vec3::from(mesh.positions[v]);
            let before = split::read(mesh, v);
            let mut list = before.clone();
            if let Some(op) = &crotch {
                split::crotch_apply(&mut list, pos, op);
            }
            for (oi, op) in vol_ops.iter().enumerate() {
                if let Some(fp) = split::volume_apply(&mut list, pos, op) {
                    rec[oi][mi].push((v as u32, (fp * 1000.0).round() / 1000.0));
                }
            }
            for op in &twist_ops {
                split::twist_apply(&mut list, pos, op, cap);
            }
            if list != before {
                split::write(mesh, v, list, cap);
                changed += 1;
            }
        }
    }
    for (oi, per_mesh) in rec.iter().enumerate() {
        let rows: Vec<Value> = per_mesh
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_empty())
            .map(|(mi, r)| json!({"mesh": mi, "v": r.iter().map(|e| e.0).collect::<Vec<u32>>(), "p": r.iter().map(|e| e.1).collect::<Vec<f32>>()}))
            .collect();
        vol_state[oi]["restore"] = Value::Array(rows);
    }
    let count_twist: usize = twist_ops.iter().map(|t| t.chain.len()).sum();
    let count_vol = vol_ops.len();
    frg_drive::add_drivers(doc, drivers)?;
    doc.ext.insert(
        KEY.into(),
        json!({
            "version": 1,
            "twist": twist_state,
            "volume": vol_state,
            "tune": {"share": tune.share, "radius": tune.radius, "gamma": tune.gamma, "fraction": tune.fraction, "bias": tune.bias, "pure": tune.pure, "pure_p": tune.pure_p, "crotch": tune.crotch, "reach": tune.reach, "pure_hip": tune.pure_hip, "pure_hip_p": tune.pure_hip_p}
        }),
    );
    doc.dirty = true;
    Ok(json!({"twist_joints": count_twist, "volume_joints": count_vol, "vertices_changed": changed, "skipped": skipped}))
}

pub fn remove(doc: &mut Document, kind: Option<&str>) -> Result<Value, String> {
    let Some(state) = doc.ext.get(KEY).cloned() else {
        return Ok(json!({"removed": 0}));
    };
    let do_twist = kind.is_none_or(|k| k == "twist");
    let do_vol = kind.is_none_or(|k| k == "volume");
    let names: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    let index = |n: &str| names.iter().position(|x| x == n);
    let mut gone = vec![false; names.len()];
    let mut folds: Vec<(usize, usize, Option<usize>, usize)> = Vec::new();
    let mut maps: Vec<std::collections::HashMap<(usize, u32), f32>> = Vec::new();
    if do_twist {
        for t in state.get("twist").and_then(Value::as_array).into_iter().flatten() {
            let a = t.get("joint").and_then(Value::as_str).and_then(index);
            for h in t.get("helpers").and_then(Value::as_array).into_iter().flatten() {
                if let (Some(a), Some(h)) = (a, h.as_str().and_then(index)) {
                    folds.push((h, a, None, 0));
                    gone[h] = true;
                }
            }
        }
    }
    if do_vol {
        for t in state.get("volume").and_then(Value::as_array).into_iter().flatten() {
            let p = t.get("parent").and_then(Value::as_str).and_then(index);
            let j = t.get("joint").and_then(Value::as_str).and_then(index);
            let h = t.get("helper").and_then(Value::as_str).and_then(index);
            if let (Some(p), Some(j), Some(h)) = (p, j, h) {
                let mut map = std::collections::HashMap::new();
                for row in t.get("restore").and_then(Value::as_array).into_iter().flatten() {
                    let mi = row.get("mesh").and_then(Value::as_u64).unwrap_or(0) as usize;
                    let vs = row.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
                    let ps = row.get("p").and_then(Value::as_array).cloned().unwrap_or_default();
                    for (v, q) in vs.iter().zip(ps.iter()) {
                        if let (Some(v), Some(q)) = (v.as_u64(), q.as_f64()) {
                            map.insert((mi, v as u32), q as f32);
                        }
                    }
                }
                maps.push(map);
                folds.push((h, p, Some(j), maps.len() - 1));
                gone[h] = true;
            }
        }
    }
    let removed = gone.iter().filter(|g| **g).count();
    for (mi, mesh) in doc.meshes.iter_mut().enumerate() {
        if !mesh.skinned() {
            continue;
        }
        let cap = split::cap_of(mesh);
        for v in 0..mesh.positions.len() {
            let before = split::read(mesh, v);
            if !before.iter().any(|e| gone.get(e.0 as usize).copied().unwrap_or(false)) {
                continue;
            }
            let mut list = before;
            for &(h, a, b, m) in &folds {
                match b {
                    Some(j) => {
                        let fp = maps[m].get(&(mi, v as u32)).copied().unwrap_or(0.5);
                        split::fold_back(&mut list, h as u16, a as u16, j as u16, fp)
                    }
                    None => split::fold_into(&mut list, h as u16, a as u16),
                }
            }
            split::write(mesh, v, list, cap);
        }
    }
    if do_twist {
        frg_drive::remove_group(doc, "helper", TWIST_PREFIX);
    }
    if do_vol {
        frg_drive::remove_group(doc, "helper", VOL_PREFIX);
    }
    build::drop_joints(doc, &gone);
    let mut next = state.clone();
    if do_twist {
        next["twist"] = json!([]);
    }
    if do_vol {
        next["volume"] = json!([]);
    }
    let empty = next.get("twist").and_then(Value::as_array).is_none_or(Vec::is_empty) && next.get("volume").and_then(Value::as_array).is_none_or(Vec::is_empty);
    if empty {
        doc.ext.remove(KEY);
    } else {
        doc.ext.insert(KEY.into(), next);
    }
    doc.dirty = true;
    Ok(json!({"removed": removed}))
}

pub fn state(doc: &Document) -> Value {
    let found = names::find(doc);
    let describe = |c: &names::Chain, names: &[String]| {
        let n = |o: Option<usize>| o.and_then(|i| names.get(i).cloned());
        json!({"side": side_name(c.side), "upper": n(c.upper), "lower": n(c.lower), "end": n(c.end)})
    };
    let joint_names: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    let added = doc.ext.get(KEY).cloned();
    let empty = json!({"twist": [], "volume": []});
    let st = added.clone().unwrap_or(empty);
    let count = |k: &str| st.get(k).and_then(Value::as_array).map_or(0, Vec::len);
    let twist_joints: usize = st.get("twist").and_then(Value::as_array).map_or(0, |a| a.iter().map(|t| t.get("helpers").and_then(Value::as_array).map_or(0, Vec::len)).sum());
    json!({
        "present": added.is_some(),
        "twist": st.get("twist").cloned().unwrap_or(json!([])),
        "volume": st.get("volume").cloned().unwrap_or(json!([])),
        "tune": st.get("tune").cloned().unwrap_or(Value::Null),
        "counts": {"twist_joints": twist_joints, "volume_joints": count("volume"), "twist_segments": count("twist")},
        "detected": {
            "arms": found.arms.iter().map(|c| describe(c, &joint_names)).collect::<Vec<Value>>(),
            "legs": found.legs.iter().map(|c| describe(c, &joint_names)).collect::<Vec<Value>>(),
        },
        "defaults": {"twist": {"upper_arm": 2, "forearm": 2, "thigh": 2, "shin": 1}, "volume": {"hips": true, "knees": true, "elbows": true, "shoulders": false, "wrists": false}},
        "skinned": doc.meshes.iter().any(|m| m.skinned()),
        "has_skeleton": doc.skeleton.as_ref().is_some_and(|k| !k.joints.is_empty()),
    })
}
