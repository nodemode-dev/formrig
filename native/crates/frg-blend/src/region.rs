use frg_core::Document;
use serde_json::Value;

use crate::{fail, Fail};

pub enum Region {
    Joints { label: String, joints: Vec<usize> },
    Vertices { label: String, mesh: Option<usize>, list: Vec<u32> },
}

impl Region {
    pub fn label(&self) -> &str {
        match self {
            Region::Joints { label, .. } | Region::Vertices { label, .. } => label,
        }
    }
}

fn names_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        other => vec![other.clone()],
    }
}

fn joint_index(doc: &Document, v: &Value) -> Result<usize, Fail> {
    let sk = doc.skeleton.as_ref().ok_or_else(|| fail("no_skeleton", "build or import a skeleton first"))?;
    match v {
        Value::Number(n) => n.as_u64().map(|i| i as usize).filter(|i| *i < sk.joints.len()).ok_or_else(|| fail("bad_args", format!("joint {n} does not exist"))),
        Value::String(s) => sk.joints.iter().position(|j| &j.name == s).ok_or_else(|| fail("bad_args", format!("joint {s} does not exist"))),
        _ => Err(fail("bad_args", "a joint is an index or a name")),
    }
}

fn with_descendants(doc: &Document, joints: &mut Vec<usize>) {
    let Some(sk) = doc.skeleton.as_ref() else { return };
    let mut i = 0;
    while i < joints.len() {
        let at = joints[i];
        for (k, j) in sk.joints.iter().enumerate() {
            if j.parent == Some(at) && k != at && !joints.contains(&k) {
                joints.push(k);
            }
        }
        i += 1;
    }
}

pub fn parse(doc: &Document, list: &Value) -> Result<Vec<Region>, Fail> {
    let arr = list.as_array().filter(|a| !a.is_empty()).ok_or_else(|| fail("bad_args", "regions must be a non-empty list"))?;
    let limbs = frg_rig::limbs(doc);
    let mut out = Vec::new();
    for r in arr {
        let descend = r.get("descendants").and_then(Value::as_bool).unwrap_or(false);
        if let Some(l) = r.get("limb") {
            let mut joints: Vec<usize> = Vec::new();
            let mut label = Vec::new();
            for name in names_of(l) {
                let name = name.as_str().ok_or_else(|| fail("bad_args", "a limb is a name"))?;
                let found = limbs.iter().find(|x| x.name.eq_ignore_ascii_case(name)).ok_or_else(|| {
                    let have: Vec<&str> = limbs.iter().map(|x| x.name.as_str()).collect();
                    fail("bad_args", format!("no limb named {name}, the limbs are {}", have.join(", ")))
                })?;
                label.push(found.name.clone());
                for j in &found.joints {
                    if !joints.contains(j) {
                        joints.push(*j);
                    }
                }
            }
            if descend {
                with_descendants(doc, &mut joints);
            }
            out.push(Region::Joints { label: label.join("+"), joints });
        } else if let Some(j) = r.get("joints") {
            let mut joints = Vec::new();
            for x in names_of(j) {
                let i = joint_index(doc, &x)?;
                if !joints.contains(&i) {
                    joints.push(i);
                }
            }
            if descend {
                with_descendants(doc, &mut joints);
            }
            out.push(Region::Joints { label: format!("{} joints", joints.len()), joints });
        } else if let Some(v) = r.get("vertices") {
            let items = v.as_array().ok_or_else(|| fail("bad_args", "vertices must be a list of indices"))?;
            let mut list = Vec::with_capacity(items.len());
            for x in items {
                list.push(x.as_u64().ok_or_else(|| fail("bad_args", "a vertex is a non-negative integer"))? as u32);
            }
            let mesh = r.get("mesh").and_then(Value::as_u64).map(|m| m as usize);
            out.push(Region::Vertices { label: format!("{} vertices", list.len()), mesh, list });
        } else {
            return Err(fail("bad_args", "a region is {limb}, {joints} or {vertices}"));
        }
    }
    Ok(out)
}
