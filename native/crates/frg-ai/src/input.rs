use std::collections::{HashMap, HashSet};

use serde_json::Value;

pub const MAX_JOINTS: usize = 512;
pub const MAX_ROWS: usize = 4_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct JointIn {
    pub name: String,
    pub parent: Option<String>,
    pub position: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeightsIn {
    pub mesh: usize,
    pub rows: Vec<(u32, String, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub joints: Vec<JointIn>,
    pub weights: Option<WeightsIn>,
    pub extra: Vec<WeightsIn>,
    pub source: String,
    pub max_influences: usize,
}

fn triple(v: &Value) -> Option<[f32; 3]> {
    let list = v.as_array()?;
    if list.len() != 3 {
        return None;
    }
    let mut out = [0.0f32; 3];
    for (slot, x) in out.iter_mut().zip(list) {
        let x = x.as_f64()?;
        if !x.is_finite() {
            return None;
        }
        *slot = x as f32;
    }
    Some(out)
}

pub fn parse_joints(value: &Value) -> Result<Vec<JointIn>, String> {
    let list = value.as_array().ok_or("joints must be a list")?;
    if list.is_empty() {
        return Err("joints is empty".into());
    }
    if list.len() > MAX_JOINTS {
        return Err(format!("too many joints: {}, the limit is {MAX_JOINTS}", list.len()));
    }
    let mut out = Vec::with_capacity(list.len());
    for (i, j) in list.iter().enumerate() {
        let name = j.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).ok_or_else(|| format!("joint {i} needs a name"))?;
        let parent = match j.get("parent") {
            None | Some(Value::Null) => None,
            Some(Value::String(p)) => Some(p.clone()),
            Some(_) => return Err(format!("joint {name} has a parent that is not a name")),
        };
        let position = j.get("position").and_then(triple).ok_or_else(|| format!("joint {name} needs a position of three finite numbers"))?;
        out.push(JointIn { name: name.to_string(), parent, position });
    }
    Ok(out)
}

pub fn parse_weights(value: &Value) -> Result<Option<WeightsIn>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let mesh = match value.get("mesh") {
        None | Some(Value::Null) => 0,
        Some(m) => m.as_u64().ok_or("weights.mesh must be a mesh index")? as usize,
    };
    let list = value.get("rows").and_then(Value::as_array).ok_or("weights.rows must be a list of [vertex, joint, weight]")?;
    if list.len() > MAX_ROWS {
        return Err(format!("too many weight rows: {}", list.len()));
    }
    let mut rows = Vec::with_capacity(list.len());
    for (i, r) in list.iter().enumerate() {
        let row = r.as_array().filter(|r| r.len() == 3);
        let parsed = row.and_then(|r| Some((u32::try_from(r[0].as_u64()?).ok()?, r[1].as_str()?.to_string(), r[2].as_f64()?)));
        let Some((v, name, w)) = parsed else { return Err(format!("weight row {i} is not [vertex, joint name, weight]")) };
        if w.is_finite() && w > 0.0 {
            rows.push((v, name, w as f32));
        }
    }
    Ok(Some(WeightsIn { mesh, rows }))
}

pub fn parse_weight_sets(value: &Value) -> Result<(Option<WeightsIn>, Vec<WeightsIn>), String> {
    let Some(list) = value.as_array() else { return Ok((parse_weights(value)?, Vec::new())) };
    let mut sets = Vec::new();
    for item in list {
        if let Some(w) = parse_weights(item)? {
            if sets.iter().any(|s: &WeightsIn| s.mesh == w.mesh) {
                return Err(format!("two weight sets name mesh {}", w.mesh));
            }
            sets.push(w);
        }
    }
    let mut rest = sets.into_iter();
    let first = rest.next();
    Ok((first, rest.collect()))
}

pub fn parse(args: &Value) -> Result<Input, String> {
    let joints = parse_joints(args.get("joints").ok_or("joints is required")?)?;
    let (weights, extra) = match args.get("weights") {
        None => (None, Vec::new()),
        Some(w) => parse_weight_sets(w)?,
    };
    let source = args.get("source").and_then(Value::as_str).unwrap_or("external").chars().take(64).collect();
    let max_influences = match args.get("max_influences").and_then(Value::as_u64) {
        None => 4,
        Some(4) => 4,
        Some(8) => 8,
        Some(_) => return Err("max_influences must be 4 or 8".into()),
    };
    Ok(Input { joints, weights, extra, source, max_influences })
}

pub fn parents_first(joints: &[JointIn]) -> Result<Vec<usize>, String> {
    let index: HashMap<&str, usize> = joints.iter().enumerate().map(|(i, j)| (j.name.as_str(), i)).collect();
    if index.len() != joints.len() {
        let mut seen = HashSet::new();
        let twice = joints.iter().find(|j| !seen.insert(j.name.as_str())).map_or("", |j| j.name.as_str());
        return Err(format!("joint names must be unique, {twice} appears twice"));
    }
    let mut up: Vec<Option<usize>> = Vec::with_capacity(joints.len());
    for j in joints {
        up.push(match &j.parent {
            None => None,
            Some(p) => Some(*index.get(p.as_str()).ok_or_else(|| format!("joint {} names an unknown parent {p}", j.name))?),
        });
    }
    let mut placed = vec![false; joints.len()];
    let mut order = Vec::with_capacity(joints.len());
    while order.len() < joints.len() {
        let before = order.len();
        for i in 0..joints.len() {
            if !placed[i] && up[i].is_none_or(|p| placed[p]) {
                placed[i] = true;
                order.push(i);
            }
        }
        if order.len() == before {
            return Err("the joint parents form a loop".into());
        }
    }
    Ok(order)
}
