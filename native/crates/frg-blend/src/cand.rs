use std::collections::HashMap;

use frg_core::{Document, Joint, Node, Skeleton, IDENTITY};
use serde_json::{json, Value};

use crate::infl::{self, sort_desc, Infl};
use crate::{fail, Fail};

pub struct Candidate {
    pub source: String,
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub pos: Vec<[f32; 3]>,
    pub mesh: usize,
    pub rows: Vec<(usize, usize, f32)>,
}

pub struct Mapping {
    pub to: Vec<Option<u16>>,
    pub exact: usize,
    pub canonical: usize,
    pub normalised: usize,
    pub folded: usize,
    pub dropped: Vec<String>,
}

pub fn candidates(doc: &Document) -> Vec<Value> {
    doc.ext.get("ai").and_then(|v| v.get("candidates")).and_then(Value::as_array).cloned().unwrap_or_default()
}

pub fn push(doc: &mut Document, candidate: Value) -> Result<usize, Fail> {
    let ai = doc.ext.entry("ai".to_string()).or_insert_with(|| json!({}));
    let obj = ai.as_object_mut().ok_or_else(|| fail("bad_state", "the ai state of this document is not an object"))?;
    let list = obj.entry("candidates").or_insert_with(|| json!([]));
    let arr = list.as_array_mut().ok_or_else(|| fail("bad_state", "the candidate list of this document is not an array"))?;
    arr.push(candidate);
    Ok(arr.len() - 1)
}

fn joint_ref(v: &Value, names: &[String]) -> Option<usize> {
    match v {
        Value::String(s) => names.iter().position(|n| n == s),
        Value::Number(n) => n.as_u64().map(|i| i as usize).filter(|i| *i < names.len()),
        _ => None,
    }
}

pub fn parse(v: &Value) -> Result<Candidate, Fail> {
    let list = v.get("joints").and_then(Value::as_array).ok_or_else(|| fail("bad_candidate", "the candidate has no joints"))?;
    let names: Vec<String> = list.iter().map(|j| j.get("name").and_then(Value::as_str).or_else(|| j.as_str()).unwrap_or("").to_string()).collect();
    let parents: Vec<Option<usize>> = list.iter().map(|j| j.get("parent").and_then(|p| joint_ref(p, &names))).collect();
    let pos: Vec<[f32; 3]> = list
        .iter()
        .map(|j| {
            let p = j.get("position").and_then(Value::as_array);
            let at = |k: usize| p.and_then(|a| a.get(k)).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            [at(0), at(1), at(2)]
        })
        .collect();
    let w = v.get("weights").filter(|w| !w.is_null()).ok_or_else(|| fail("bad_candidate", "the candidate carries no weights"))?;
    let mesh = w.get("mesh").and_then(Value::as_u64).unwrap_or(0) as usize;
    let rows_in = w.get("rows").and_then(Value::as_array).ok_or_else(|| fail("bad_candidate", "the candidate weights have no rows"))?;
    let mut rows = Vec::with_capacity(rows_in.len());
    for r in rows_in {
        let a = r.as_array().filter(|a| a.len() >= 3).ok_or_else(|| fail("bad_candidate", "a weight row must be [vertex, joint, weight]"))?;
        let vertex = a[0].as_u64().ok_or_else(|| fail("bad_candidate", "a weight row needs a vertex index"))? as usize;
        let joint = joint_ref(&a[1], &names).ok_or_else(|| fail("bad_candidate", format!("a weight row names a joint the candidate does not have: {}", a[1])))?;
        let weight = a[2].as_f64().ok_or_else(|| fail("bad_candidate", "a weight row needs a number"))? as f32;
        rows.push((vertex, joint, weight));
    }
    Ok(Candidate { source: v.get("source").and_then(Value::as_str).unwrap_or("").to_string(), names, parents, pos, mesh, rows })
}

pub fn get(doc: &Document, index: usize) -> Result<Candidate, Fail> {
    let all = candidates(doc);
    let v = all.get(index).ok_or_else(|| fail("no_candidate", format!("candidate {index} does not exist, there are {}", all.len())))?;
    parse(v)
}

fn normal(name: &str) -> String {
    let tail = name.rsplit(':').next().unwrap_or(name);
    tail.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

fn synthetic(c: &Candidate) -> Document {
    let mut nodes = Vec::with_capacity(c.names.len());
    let mut joints = Vec::with_capacity(c.names.len());
    for (i, name) in c.names.iter().enumerate() {
        let parent = c.parents[i];
        let base = parent.map_or([0.0; 3], |p| c.pos[p]);
        let t = [c.pos[i][0] - base[0], c.pos[i][1] - base[1], c.pos[i][2] - base[2]];
        nodes.push(Node { name: name.clone(), parent, translation: t, ..Node::default() });
        joints.push(Joint { name: name.clone(), node: i, parent, inverse_bind: IDENTITY });
    }
    for i in 0..nodes.len() {
        if let Some(p) = nodes[i].parent {
            nodes[p].children.push(i);
        }
    }
    Document { nodes, skeleton: Some(Skeleton { joints }), ..Document::default() }
}

pub fn map_joints(doc: &Document, c: &Candidate) -> Mapping {
    let live: Vec<&str> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.as_str()).collect()).unwrap_or_default();
    let by_name: HashMap<&str, u16> = live.iter().enumerate().map(|(i, n)| (*n, i as u16)).collect();
    let n = c.names.len();
    let mut to: Vec<Option<u16>> = vec![None; n];
    let mut map = Mapping { to: Vec::new(), exact: 0, canonical: 0, normalised: 0, folded: 0, dropped: Vec::new() };
    for (slot, name) in to.iter_mut().zip(&c.names) {
        if let Some(j) = by_name.get(name.as_str()) {
            *slot = Some(*j);
            map.exact += 1;
        }
    }
    if to.iter().any(Option::is_none) {
        let theirs = frg_convert::canonical_map(&synthetic(c));
        let ours = frg_convert::canonical_map(doc);
        let by_canon: HashMap<&str, u16> = ours.iter().filter_map(|(joint, canon)| by_name.get(joint.as_str()).map(|j| (canon.as_str(), *j))).collect();
        for (slot, name) in to.iter_mut().zip(&c.names) {
            if slot.is_none() {
                if let Some(j) = theirs.get(name).and_then(|canon| by_canon.get(canon.as_str())) {
                    *slot = Some(*j);
                    map.canonical += 1;
                }
            }
        }
    }
    if to.iter().any(Option::is_none) {
        let by_norm: HashMap<String, u16> = live.iter().enumerate().map(|(i, n)| (normal(n), i as u16)).collect();
        for (slot, name) in to.iter_mut().zip(&c.names) {
            if slot.is_none() {
                if let Some(j) = by_norm.get(&normal(name)) {
                    *slot = Some(*j);
                    map.normalised += 1;
                }
            }
        }
    }
    let direct = to.clone();
    for (i, slot) in to.iter_mut().enumerate() {
        if slot.is_some() {
            continue;
        }
        let mut at = c.parents[i];
        let mut hops = 0;
        while let Some(p) = at {
            if let Some(j) = direct[p] {
                *slot = Some(j);
                map.folded += 1;
                break;
            }
            hops += 1;
            if hops > n {
                break;
            }
            at = c.parents[p];
        }
        if slot.is_none() {
            map.dropped.push(c.names[i].clone());
        }
    }
    map.to = to;
    map
}

pub fn weights_of(doc: &Document, c: &Candidate, map: &Mapping) -> Result<Vec<Option<Infl>>, Fail> {
    let mesh = doc.meshes.get(c.mesh).ok_or_else(|| fail("bad_candidate", format!("the candidate weights belong to mesh {} which this document does not have", c.mesh)))?;
    let n = mesh.positions.len();
    let mut out: Vec<Option<Infl>> = vec![None; n];
    for (v, j, w) in &c.rows {
        if *v >= n {
            return Err(fail("mismatch", format!("the candidate has a weight for vertex {v} but mesh {} has {n} vertices", c.mesh)));
        }
        let (Some(t), true) = (map.to[*j], w.is_finite() && *w > 0.0) else { continue };
        let list = out[*v].get_or_insert_with(Vec::new);
        match list.iter_mut().find(|e| e.0 == t) {
            Some(e) => e.1 += *w,
            None => list.push((t, *w)),
        }
    }
    for slot in out.iter_mut() {
        if let Some(list) = slot {
            let sum: f64 = list.iter().map(|e| e.1 as f64).sum();
            if sum <= 0.0 {
                *slot = None;
                continue;
            }
            list.iter_mut().for_each(|e| e.1 = (e.1 as f64 / sum) as f32);
            sort_desc(list);
        }
    }
    Ok(out)
}

pub fn snapshot(doc: &Document, mesh: Option<usize>, source: &str) -> Result<Value, Fail> {
    let sk = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()).ok_or_else(|| fail("no_skeleton", "build or import a skeleton first"))?;
    let mi = match mesh {
        Some(m) => m,
        None => doc.meshes.iter().enumerate().filter(|(_, m)| m.skinned()).max_by_key(|(_, m)| m.positions.len()).map(|(i, _)| i).ok_or_else(|| fail("no_skin", "there is no skin to keep"))?,
    };
    let m = doc.meshes.get(mi).filter(|m| m.skinned()).ok_or_else(|| fail("bad_args", format!("mesh {mi} has no skin weights")))?;
    let world = doc.world_matrices();
    let joints: Vec<Value> = sk
        .joints
        .iter()
        .map(|j| {
            let p = world.get(j.node).map_or([0.0; 3], |w| [w.w_axis.x, w.w_axis.y, w.w_axis.z]);
            json!({"name": j.name, "parent": j.parent.and_then(|p| sk.joints.get(p)).map(|p| p.name.clone()), "position": p})
        })
        .collect();
    let mut rows = Vec::new();
    for v in 0..m.positions.len() {
        for (j, w) in infl::read(m, v) {
            if let Some(joint) = sk.joints.get(j as usize) {
                rows.push(json!([v, joint.name, w]));
            }
        }
    }
    Ok(json!({"source": source, "joints": joints, "weights": {"mesh": mi, "rows": rows}}))
}
