use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use frg_core::{Document, Track};
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde_json::{json, Value};

const MAX_FRAMES: usize = 300_000;
const SCALE_TOLERANCE: f32 = 1e-3;

fn euler(order: &str) -> Option<EulerRot> {
    Some(match order {
        "XYZ" => EulerRot::XYZ,
        "XZY" => EulerRot::XZY,
        "YXZ" => EulerRot::YXZ,
        "YZX" => EulerRot::YZX,
        "ZXY" => EulerRot::ZXY,
        "ZYX" => EulerRot::ZYX,
        _ => return None,
    })
}

fn clean(name: &str, index: usize, taken: &mut HashSet<String>) -> String {
    let mut base: String = name.chars().map(|c| if c.is_whitespace() || c == '{' || c == '}' { '_' } else { c }).collect();
    if base.is_empty() {
        base = format!("joint{index}");
    }
    let mut out = base.clone();
    let mut n = 1;
    while !taken.insert(out.clone()) {
        n += 1;
        out = format!("{base}_{n}");
    }
    out
}

fn num(v: f32) -> String {
    let s = format!("{v:.6}");
    if s == "-0.000000" {
        "0.000000".into()
    } else {
        s
    }
}

struct Plan {
    sequence: Vec<usize>,
    rest_local: Vec<Vec3>,
    rest_q: Vec<Quat>,
    offset: Vec<Vec3>,
    wrot: Vec<Quat>,
    wpar: Vec<Quat>,
    scale: Vec<f32>,
    base: Vec<Mat4>,
    root: Vec<bool>,
    position: Vec<bool>,
    names: Vec<String>,
    children: Vec<Vec<usize>>,
}

fn emit(out: &mut String, plan: &Plan, j: usize, depth: usize, unit: f32, axes: &[char; 3]) {
    let pad = "\t".repeat(depth);
    let kind = if plan.root[j] { "ROOT" } else { "JOINT" };
    let offset = if plan.root[j] { Vec3::ZERO } else { plan.offset[j] * unit };
    let _ = writeln!(out, "{pad}{kind} {}", plan.names[j]);
    let _ = writeln!(out, "{pad}{{");
    let _ = writeln!(out, "{pad}\tOFFSET {} {} {}", num(offset.x), num(offset.y), num(offset.z));
    let rot = format!("{}rotation {}rotation {}rotation", axes[0], axes[1], axes[2]);
    if plan.position[j] {
        let _ = writeln!(out, "{pad}\tCHANNELS 6 Xposition Yposition Zposition {rot}");
    } else {
        let _ = writeln!(out, "{pad}\tCHANNELS 3 {rot}");
    }
    if plan.children[j].is_empty() {
        let own = plan.offset[j] * unit;
        let tail = if own.length() > 1e-9 { own * 0.5 } else { Vec3::new(0.0, 0.05 * unit, 0.0) };
        let _ = writeln!(out, "{pad}\tEnd Site");
        let _ = writeln!(out, "{pad}\t{{");
        let _ = writeln!(out, "{pad}\t\tOFFSET {} {} {}", num(tail.x), num(tail.y), num(tail.z));
        let _ = writeln!(out, "{pad}\t}}");
    }
    for c in &plan.children[j] {
        emit(out, plan, *c, depth + 1, unit, axes);
    }
    let _ = writeln!(out, "{pad}}}");
}

fn walk(plan: &mut Plan, j: usize) {
    plan.sequence.push(j);
    let kids = plan.children[j].clone();
    for c in kids {
        walk(plan, c);
    }
}

pub fn to_bvh(doc: &Document, clip: Option<usize>, unit: &str, order: &str, fps: Option<f32>) -> Result<(String, Value), String> {
    let Some(sk) = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()) else { return Err("the document has no skeleton to write as BVH".into()) };
    let rot_order = euler(order).ok_or_else(|| format!("order must be one of XYZ, XZY, YXZ, YZX, ZXY, ZYX, not {order}"))?;
    let unit_scale = match unit {
        "m" => 1.0f32,
        "cm" => 100.0,
        other => return Err(format!("unit must be m or cm, not {other}")),
    };
    let chosen = match clip {
        Some(i) => Some(doc.clips.get(i).ok_or_else(|| format!("there is no clip {i}, the document has {}", doc.clips.len()))?),
        None => doc.clips.first(),
    };
    let rate = fps.or(chosen.map(|c| c.fps)).filter(|f| f.is_finite() && *f > 0.0).unwrap_or(30.0);
    let n = sk.joints.len();
    let world = doc.world_matrices();
    let mut warnings: Vec<String> = Vec::new();
    let mut taken = HashSet::new();
    let mut plan = Plan {
        sequence: Vec::new(),
        rest_local: vec![Vec3::ZERO; n],
        rest_q: vec![Quat::IDENTITY; n],
        offset: vec![Vec3::ZERO; n],
        wrot: vec![Quat::IDENTITY; n],
        wpar: vec![Quat::IDENTITY; n],
        scale: vec![1.0; n],
        base: vec![Mat4::IDENTITY; n],
        root: vec![false; n],
        position: vec![false; n],
        names: Vec::with_capacity(n),
        children: vec![Vec::new(); n],
    };
    for (i, j) in sk.joints.iter().enumerate() {
        plan.names.push(clean(&j.name, i, &mut taken));
        let parent = j.parent.filter(|p| *p < n && *p != i);
        match parent {
            Some(p) => plan.children[p].push(i),
            None => plan.root[i] = true,
        }
    }
    let by_name: HashMap<&str, &Track> = chosen.map(|c| c.tracks.iter().map(|t| (t.joint.as_str(), t)).collect()).unwrap_or_default();
    let mut bent = 0usize;
    let mut scaled = 0usize;
    let roots: Vec<usize> = (0..n).filter(|i| plan.root[*i]).collect();
    for r in &roots {
        let node = &doc.nodes[sk.joints[*r].node];
        let base = node.parent.and_then(|p| world.get(p).copied()).unwrap_or(Mat4::IDENTITY);
        let (s, _, _) = base.to_scale_rotation_translation();
        let mean = (s.x + s.y + s.z) / 3.0;
        if (s.x - s.y).abs() > SCALE_TOLERANCE * mean.abs().max(1e-6) || (s.y - s.z).abs() > SCALE_TOLERANCE * mean.abs().max(1e-6) {
            warnings.push(format!("the nodes above {} have a non uniform scale; the average was used", sk.joints[*r].name));
        }
        let mut stack = vec![(*r, mean)];
        while let Some((j, scale)) = stack.pop() {
            plan.scale[j] = scale;
            plan.base[j] = base;
            for c in &plan.children[j] {
                stack.push((*c, scale));
            }
        }
    }
    for (i, j) in sk.joints.iter().enumerate() {
        let node = &doc.nodes[j.node];
        let q = Quat::from_array(node.rotation);
        plan.rest_q[i] = if q.length_squared() > 0.0 { q.normalize() } else { Quat::IDENTITY };
        plan.rest_local[i] = Vec3::from(node.translation);
        if let Some(p) = j.parent.filter(|p| *p < n && *p != i) {
            if node.parent != Some(sk.joints[p].node) {
                let rel = world[sk.joints[p].node].inverse() * world[j.node];
                plan.rest_local[i] = rel.w_axis.truncate();
                bent += 1;
            }
        }
        plan.wrot[i] = world[j.node].to_scale_rotation_translation().1.normalize();
        if let Some(p) = j.parent.filter(|p| *p < n && *p != i) {
            plan.wpar[i] = world[sk.joints[p].node].to_scale_rotation_translation().1.normalize();
            plan.offset[i] = world[j.node].w_axis.truncate() - world[sk.joints[p].node].w_axis.truncate();
        }
        let s = Vec3::from(node.scale);
        if (s - Vec3::ONE).abs().max_element() > SCALE_TOLERANCE {
            scaled += 1;
        }
        plan.position[i] = plan.root[i] || by_name.get(j.name.as_str()).is_some_and(|t| !t.translations.is_empty());
    }
    if bent > 0 {
        warnings.push(format!("{bent} joint(s) sit under a node that is not a joint; their offsets were taken from the world pose"));
    }
    if scaled > 0 {
        warnings.push(format!("{scaled} joint node(s) carry a scale, which BVH cannot hold; it was ignored"));
    }
    for r in &roots {
        walk(&mut plan, *r);
    }
    if plan.sequence.len() != n {
        return Err("the skeleton hierarchy has a cycle".into());
    }

    let duration = chosen.map_or(0.0, |c| {
        let from_tracks = c.tracks.iter().filter_map(|t| t.times.last().copied()).fold(0.0f32, f32::max);
        if c.duration > 0.0 {
            c.duration
        } else {
            from_tracks
        }
    });
    let frames = ((duration * rate).round() as usize + 1).clamp(1, MAX_FRAMES);
    let axes: [char; 3] = {
        let o: Vec<char> = order.chars().collect();
        [o[0], o[1], o[2]]
    };

    let mut text = String::from("HIERARCHY\n");
    for r in &roots {
        emit(&mut text, &plan, *r, 0, unit_scale, &axes);
    }
    let _ = writeln!(text, "MOTION\nFrames: {frames}\nFrame Time: {:.8}", 1.0 / rate);

    let mut previous: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    for k in 0..frames {
        let t = k as f32 / rate;
        let mut row: Vec<String> = Vec::with_capacity(n * 6);
        for j in &plan.sequence {
            let joint = &sk.joints[*j];
            let sampled = by_name.get(joint.name.as_str()).and_then(|track| frg_anim::sample(track, t));
            let mut q = sampled.map_or(plan.rest_q[*j], |s| s.0);
            let tr = sampled.and_then(|s| s.1);
            if plan.root[*j] {
                let (_, brot, _) = plan.base[*j].to_scale_rotation_translation();
                q = (brot * q * plan.rest_q[*j].inverse() * brot.inverse()).normalize();
                let at = plan.base[*j].transform_point3(tr.unwrap_or(plan.rest_local[*j])) * unit_scale;
                row.extend([num(at.x), num(at.y), num(at.z)]);
            } else {
                q = (plan.wpar[*j] * q * plan.wrot[*j].inverse()).normalize();
                if plan.position[*j] {
                    let d = plan.wpar[*j] * ((tr.unwrap_or(plan.rest_local[*j]) - plan.rest_local[*j]) * plan.scale[*j] * unit_scale);
                    row.extend([num(d.x), num(d.y), num(d.z)]);
                }
            }
            let (a, b, c) = q.to_euler(rot_order);
            let mut angles = [a.to_degrees(), b.to_degrees(), c.to_degrees()];
            if k > 0 {
                for (x, before) in angles.iter_mut().zip(previous[*j]) {
                    while *x - before > 180.0 {
                        *x -= 360.0;
                    }
                    while *x - before < -180.0 {
                        *x += 360.0;
                    }
                }
            }
            previous[*j] = angles;
            row.extend(angles.map(num));
        }
        text.push_str(&row.join(" "));
        text.push('\n');
    }
    let report = json!({
        "joints": n,
        "roots": roots.len(),
        "frames": frames,
        "fps": rate,
        "duration": (frames - 1) as f32 / rate,
        "order": order,
        "unit": unit,
        "clip": chosen.map(|c| c.name.clone()),
        "warnings": warnings,
    });
    Ok((text, report))
}
