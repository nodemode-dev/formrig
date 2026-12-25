use std::collections::HashMap;

use frg_core::{Document, Mesh, Skeleton};
use frg_drive::dqmask;
use glam::{Mat3, Quat, Vec3};
use serde_json::{json, Value};

pub(crate) const LAYERS: &str = "paint_layers";
const STILL: f32 = 1e-5;

type Row = Vec<(u16, f32)>;

struct Shift {
    left: Quat,
    right: Quat,
    linear: Mat3,
    from: Vec3,
    to: Vec3,
    scale_from: Vec3,
    scale_to: Vec3,
}

fn turn_of(doc: &Document, node: usize) -> Quat {
    let q = Quat::from_array(doc.nodes[node].rotation);
    if q.length_squared() > 0.0 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

fn world_turn(doc: &Document, node: Option<usize>) -> Quat {
    let mut out = Quat::IDENTITY;
    let mut at = node;
    let mut left = doc.nodes.len();
    while let Some(n) = at.filter(|_| left > 0) {
        out = turn_of(doc, n) * out;
        at = doc.nodes[n].parent;
        left -= 1;
    }
    out.normalize()
}

fn shift(before: &Document, after: &Document, old: usize, new: usize, linear: Mat3) -> Option<Shift> {
    let (was, now) = (&before.nodes[old], &after.nodes[new]);
    let left = (world_turn(after, now.parent).inverse() * world_turn(before, was.parent)).normalize();
    let right = (world_turn(before, Some(old)).inverse() * world_turn(after, Some(new))).normalize();
    let out = Shift { left, right, linear, from: Vec3::from(was.translation), to: Vec3::from(now.translation), scale_from: Vec3::from(was.scale), scale_to: Vec3::from(now.scale) };
    let still = |q: &Quat| Vec3::new(q.x, q.y, q.z).length() < STILL;
    let same = still(&out.left) && still(&out.right) && out.from.abs_diff_eq(out.to, STILL * out.from.length().max(1e-3)) && out.scale_from.abs_diff_eq(out.scale_to, STILL) && out.linear.abs_diff_eq(Mat3::IDENTITY, STILL);
    (!same).then_some(out)
}

pub(crate) fn clips(before: &Document, doc: &mut Document) {
    if doc.clips.iter().all(|c| c.tracks.is_empty() && c.scales.is_empty()) {
        return;
    }
    let (Some(old), Some(new)) = (before.skeleton.as_ref(), doc.skeleton.as_ref()) else { return };
    let (old_world, new_world) = (before.world_matrices(), doc.world_matrices());
    let mut shifts: HashMap<String, Shift> = HashMap::new();
    for (i, joint) in old.joints.iter().enumerate() {
        if old.joints[..i].iter().any(|j| j.name == joint.name) {
            continue;
        }
        let Some(now) = new.joints.iter().find(|j| j.name == joint.name) else { continue };
        let basis = |world: &[glam::Mat4], parent: Option<usize>| parent.map_or(Mat3::IDENTITY, |p| Mat3::from_mat4(world[p]));
        let up = basis(&new_world, doc.nodes[now.node].parent);
        let linear = if up.determinant().abs() > 1e-18 { up.inverse() * basis(&old_world, before.nodes[joint.node].parent) } else { Mat3::IDENTITY };
        if let Some(s) = shift(before, doc, joint.node, now.node, linear) {
            shifts.insert(joint.name.clone(), s);
        }
    }
    for clip in doc.clips.iter_mut() {
        for track in clip.tracks.iter_mut() {
            let Some(s) = shifts.get(&track.joint) else { continue };
            for r in track.rotations.iter_mut() {
                *r = (s.left * Quat::from_array(*r) * s.right).normalize().to_array();
            }
            for t in track.translations.iter_mut() {
                *t = (s.to + s.linear * (Vec3::from(*t) - s.from)).to_array();
            }
        }
        for track in clip.scales.iter_mut() {
            let Some(s) = shifts.get(&track.joint) else { continue };
            let axes = Mat3::from_quat(s.right);
            for v in track.scales.iter_mut() {
                let ratio = Vec3::from_array(std::array::from_fn(|k| if s.scale_from[k].abs() > 1e-9 { v[k] / s.scale_from[k] } else { 1.0 }));
                *v = std::array::from_fn(|k| s.scale_to[k] * (axes.col(k) * axes.col(k)).dot(ratio));
            }
        }
    }
}

fn unpack(text: &str) -> Option<Vec<Row>> {
    let bytes = dqmask::decode(text)?;
    let word = |at: usize| bytes.get(at..at + 4).map(|b| [b[0], b[1], b[2], b[3]]);
    let count = u32::from_le_bytes(word(0)?) as usize;
    let ends: Vec<usize> = (0..=count).map(|i| word(4 + 4 * i).map(|b| u32::from_le_bytes(b) as usize)).collect::<Option<_>>()?;
    let joints = 4 * (count + 2);
    let weights = joints + (2 * ends.last()?).next_multiple_of(4);
    ends.windows(2).map(|w| (w[0]..w[1]).map(|k| Some((u16::from_le_bytes([*bytes.get(joints + 2 * k)?, *bytes.get(joints + 2 * k + 1)?]), f32::from_le_bytes(word(weights + 4 * k)?)))).collect()).collect()
}

fn pack(rows: &[Row]) -> String {
    let mut bytes = (rows.len() as u32).to_le_bytes().to_vec();
    let mut end = 0u32;
    bytes.extend(end.to_le_bytes());
    for row in rows {
        end += row.len() as u32;
        bytes.extend(end.to_le_bytes());
    }
    bytes.extend(rows.iter().flatten().flat_map(|e| e.0.to_le_bytes()));
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend(rows.iter().flatten().flat_map(|e| e.1.to_le_bytes()));
    dqmask::encode(&bytes)
}

fn renumber(row: Row, to: &[u16]) -> Row {
    let count = row.len();
    let mut out: Row = Vec::with_capacity(count);
    for (joint, w) in row {
        let joint = to.get(joint as usize).copied().unwrap_or(joint);
        match out.iter_mut().find(|e| e.0 == joint) {
            Some(e) => e.1 += w,
            None => out.push((joint, w)),
        }
    }
    if out.len() < count {
        out.retain(|e| e.1 != 0.0);
        out.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
    }
    out
}

fn row_of(mesh: &Mesh, v: usize) -> Row {
    mesh.skin.iter().filter_map(|s| Some(s.joints.get(v)?.iter().copied().zip(s.weights.get(v)?.iter().copied()))).flatten().filter(|e| e.1 > 0.0).collect()
}

fn only_renumbered(was: &Mesh, now: &Mesh, to: &[u16]) -> bool {
    let none: Vec<u16> = Vec::new();
    was.positions.len() == now.positions.len()
        && (0..was.positions.len()).all(|v| {
            let (a, b) = (renumber(row_of(was, v), to), renumber(row_of(now, v), &none));
            let of = |row: &Row, joint: u16| row.iter().find(|e| e.0 == joint).map_or(0.0, |e| e.1);
            a.iter().chain(&b).all(|e| (of(&a, e.0) - of(&b, e.0)).abs() < STILL)
        })
}

fn skin_hash(mesh: &Mesh) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |x: u32| {
        for b in x.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    eat(mesh.skin.len() as u32);
    for set in &mesh.skin {
        for (joints, weights) in set.joints.iter().zip(&set.weights) {
            for (j, w) in joints.iter().zip(weights) {
                eat(u32::from(*j));
                eat(w.to_bits());
            }
        }
    }
    format!("{h:x}")
}

fn stand_in(skeleton: &Skeleton, moved: &[Option<u16>], joint: usize) -> u16 {
    let mut at = skeleton.joints[joint].parent;
    let mut left = moved.len();
    while let Some(p) = at.filter(|_| left > 0) {
        if let Some(j) = moved[p] {
            return j;
        }
        at = skeleton.joints[p].parent;
        left -= 1;
    }
    let child = skeleton.joints.iter().enumerate().filter(|(_, j)| j.parent == Some(joint)).find_map(|(i, _)| moved[i]);
    child.or_else(|| moved.iter().flatten().next().copied()).unwrap_or(0)
}

fn move_layers(before: &Document, doc: &mut Document, moved: &[Option<u16>]) {
    let Some(skeleton) = before.skeleton.as_ref() else { return };
    if moved.iter().enumerate().all(|(i, j)| *j == Some(i as u16)) {
        return;
    }
    let to: Vec<u16> = moved.iter().enumerate().map(|(i, j)| j.unwrap_or_else(|| stand_in(skeleton, moved, i))).collect();
    let recode = |v: &mut Value| {
        if let Some(rows) = v.as_str().and_then(unpack) {
            *v = Value::String(pack(&rows.into_iter().map(|r| renumber(r, &to)).collect::<Vec<Row>>()));
        }
    };
    let numbers = |v: &Value| -> Vec<usize> { v.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|j| j as usize).filter(|j| *j < to.len()).collect() };
    let Some(mut root) = doc.ext.remove(LAYERS) else { return };
    for (key, stack) in root.get_mut("meshes").and_then(Value::as_object_mut).into_iter().flatten() {
        if let Some(base) = stack.get_mut("base") {
            recode(base);
        }
        for layer in stack.get_mut("layers").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(rows) = layer.get_mut("rows") {
                recode(rows);
            }
            if let Some(locked) = layer.get_mut("locked") {
                *locked = json!(numbers(locked).into_iter().filter_map(|j| moved[j]).collect::<Vec<u16>>());
            }
            if let Some(set) = layer.get_mut("replace_set") {
                let mut next: Vec<u16> = numbers(set).into_iter().map(|j| to[j]).collect();
                next.sort_unstable();
                next.dedup();
                *set = json!(next);
            }
        }
        let mesh = key.parse::<usize>().ok();
        if let (Some(was), Some(now)) = (mesh.and_then(|m| before.meshes.get(m)), mesh.and_then(|m| doc.meshes.get(m))) {
            if stack.get("hash").and_then(Value::as_str) == Some(skin_hash(was).as_str()) && only_renumbered(was, now, &to) {
                stack["hash"] = json!(skin_hash(now));
            }
        }
    }
    doc.ext.insert(LAYERS.into(), root);
}

pub(crate) fn layers_without(before: &Document, doc: &mut Document, index: usize) {
    let count = before.skeleton.as_ref().map_or(0, |s| s.joints.len());
    let moved: Vec<Option<u16>> = (0..count).map(|j| (j != index).then_some(if j > index { j - 1 } else { j } as u16)).collect();
    move_layers(before, doc, &moved);
}

pub(crate) fn layers(before: &Document, doc: &mut Document) {
    if !doc.ext.contains_key(LAYERS) {
        return;
    }
    let names = |d: &Document| -> Vec<String> { d.skeleton.iter().flat_map(|s| s.joints.iter().map(|j| j.name.clone())).collect() };
    let mut free: Vec<Option<String>> = names(doc).into_iter().map(Some).collect();
    let moved: Vec<Option<u16>> = names(before)
        .iter()
        .map(|name| {
            let at = free.iter().position(|n| n.as_ref() == Some(name))?;
            free[at] = None;
            Some(at as u16)
        })
        .collect();
    move_layers(before, doc, &moved);
}
