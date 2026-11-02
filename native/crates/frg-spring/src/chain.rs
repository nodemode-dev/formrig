use frg_core::Document;
use serde_json::{json, Value};

use crate::model::{self, Collider, Config, Group, JointDef, Shape, Spring, BUILD_KEY};
use crate::{part, skelops};

#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub stiffness: Option<f64>,
    pub drag_force: Option<f64>,
    pub gravity_power: Option<f64>,
    pub gravity_dir: Option<[f64; 3]>,
    pub hit_radius: Option<f64>,
}

impl Overrides {
    pub fn apply(&self, j: &mut JointDef) {
        if let Some(x) = self.stiffness {
            j.stiffness = x;
        }
        if let Some(x) = self.drag_force {
            j.drag_force = x;
        }
        if let Some(x) = self.gravity_power {
            j.gravity_power = x;
        }
        if let Some(x) = self.gravity_dir {
            j.gravity_dir = x;
        }
        if let Some(x) = self.hit_radius {
            j.hit_radius = x;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.stiffness.is_none() && self.drag_force.is_none() && self.gravity_power.is_none() && self.gravity_dir.is_none() && self.hit_radius.is_none()
    }
}

fn height(j: usize, kids: &[Vec<usize>], memo: &mut [usize]) -> usize {
    if memo[j] > 0 {
        return memo[j];
    }
    let h = 1 + kids[j].iter().map(|k| height(*k, kids, memo)).max().unwrap_or(0);
    memo[j] = h;
    h
}

fn unique_name(taken: impl Fn(&str) -> bool, base: &str) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base}_{k}")).find(|n| !taken(n)).unwrap_or_else(|| base.to_string())
}

pub fn add_chain(doc: &mut Document, root: &str, tip: Option<&str>, name: Option<&str>, tune: &Overrides) -> Result<Value, String> {
    let names = model::joint_names(doc);
    if names.is_empty() {
        return Err("the model has no skeleton".into());
    }
    let parent = model::parents(doc);
    let find = |n: &str| names.iter().position(|x| x == n).ok_or_else(|| format!("joint {n} is not in the skeleton"));
    let r = find(root)?;
    let path: Vec<usize> = match tip {
        Some(t) => {
            let ti = find(t)?;
            if !model::is_ancestor(&parent, r, ti) {
                return Err(format!("{root} is not an ancestor of {t}"));
            }
            let mut up = vec![ti];
            let mut at = parent[ti];
            while let Some(p) = at {
                up.push(p);
                if p == r {
                    break;
                }
                at = parent[p];
            }
            up.reverse();
            up
        }
        None => {
            let mut kids: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
            for (j, p) in parent.iter().enumerate() {
                if let Some(p) = p {
                    kids[*p].push(j);
                }
            }
            let mut memo = vec![0usize; names.len()];
            let mut path = vec![r];
            let mut at = r;
            while let Some(next) = kids[at].iter().copied().max_by(|a, b| height(*a, &kids, &mut memo).cmp(&height(*b, &kids, &mut memo)).then(b.cmp(a))) {
                path.push(next);
                at = next;
            }
            path
        }
    };
    if path.len() < 2 {
        return Err(format!("{root} has no child to follow, give a tip or pick a joint with children"));
    }
    let mut cfg = model::load(doc);
    let chain_name = match name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => unique_name(|n| cfg.springs.iter().any(|s| s.name == n), &format!("{root}_chain")),
    };
    let joints: Vec<JointDef> = path
        .iter()
        .map(|j| {
            let mut d = JointDef::new(&names[*j]);
            tune.apply(&mut d);
            d
        })
        .collect();
    cfg.springs.push(Spring { name: chain_name.clone(), center: None, collider_groups: cfg.collider_groups.iter().map(|g| g.name.clone()).collect(), joints });
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"chain": chain_name, "joints": path.iter().map(|j| names[*j].clone()).collect::<Vec<_>>()}))
}

pub struct SetChain<'a> {
    pub name: &'a str,
    pub new_name: Option<&'a str>,
    pub joint: Option<&'a str>,
    pub tune: Overrides,
    pub center: Option<Option<&'a str>>,
    pub groups: Option<Vec<String>>,
}

pub fn set_chain(doc: &mut Document, a: &SetChain) -> Result<Value, String> {
    let mut cfg = model::load(doc);
    let at = cfg.springs.iter().position(|s| s.name == a.name).ok_or_else(|| format!("there is no spring named {}", a.name))?;
    let spring = &mut cfg.springs[at];
    match a.joint {
        Some(j) => {
            let d = spring.joints.iter_mut().find(|d| d.joint == j).ok_or_else(|| format!("{j} is not a joint of {}", a.name))?;
            a.tune.apply(d);
        }
        None => spring.joints.iter_mut().for_each(|d| a.tune.apply(d)),
    }
    if let Some(c) = a.center {
        spring.center = c.map(str::to_string);
    }
    if let Some(g) = &a.groups {
        spring.collider_groups = g.clone();
    }
    if let Some(n) = a.new_name.filter(|n| *n != a.name) {
        spring.name = n.to_string();
        for j in cfg.jiggle.iter_mut().filter(|j| j.name == a.name) {
            j.name = n.to_string();
        }
        for g in cfg.grids.iter_mut() {
            for c in g.chains.iter_mut().filter(|c| *c == a.name) {
                *c = n.to_string();
            }
        }
        if let Some(rec) = doc.ext.get_mut(BUILD_KEY).and_then(Value::as_object_mut) {
            if let Some(v) = rec.remove(a.name) {
                rec.insert(n.to_string(), v);
            }
        }
    }
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"chain": cfg.springs[at].name}))
}

pub fn remove_chain(doc: &mut Document, name: &str, keep_joints: bool) -> Result<Value, String> {
    let mut cfg = model::load(doc);
    let at = cfg.springs.iter().position(|s| s.name == name).ok_or_else(|| format!("there is no spring named {name}"))?;
    cfg.springs.remove(at);
    cfg.jiggle.retain(|j| j.name != name);
    for g in cfg.grids.iter_mut() {
        g.chains.retain(|c| c != name);
    }
    cfg.grids.retain(|g| g.chains.len() >= 2);
    let mut record = doc.ext.get(BUILD_KEY).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let built = record.remove(name);
    let mut dropped = 0usize;
    if let (Some(b), false) = (built, keep_joints) {
        let names = model::joint_names(doc);
        let parent = model::parents(doc);
        let mut gone = vec![false; names.len()];
        for n in b.get("created").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if let Some(i) = names.iter().position(|x| x == n) {
                gone[i] = true;
            }
        }
        dropped = gone.iter().filter(|g| **g).count();
        if dropped > 0 {
            let target: Vec<u16> = (0..names.len())
                .map(|j| {
                    let mut at = j;
                    while gone[at] {
                        match parent[at] {
                            Some(p) => at = p,
                            None => break,
                        }
                    }
                    at as u16
                })
                .collect();
            for mesh in doc.meshes.iter_mut().filter(|m| m.skinned()) {
                for v in 0..mesh.positions.len() {
                    let before = part::read(mesh, v);
                    if before.iter().any(|e| gone.get(e.0 as usize).copied().unwrap_or(false)) {
                        let moved: Vec<(u16, f32)> = before.into_iter().map(|(j, w)| (target.get(j as usize).copied().unwrap_or(j), w)).collect();
                        let mut merged: Vec<(u16, f32)> = Vec::new();
                        for (j, w) in moved {
                            match merged.iter_mut().find(|e| e.0 == j) {
                                Some(e) => e.1 += w,
                                None => merged.push((j, w)),
                            }
                        }
                        part::write(mesh, v, merged, 0);
                    }
                }
            }
            cfg.colliders.retain(|c| names.iter().position(|x| *x == c.joint).is_none_or(|i| !gone[i]));
            let kept: Vec<String> = cfg.colliders.iter().map(|c| c.name.clone()).collect();
            for g in cfg.collider_groups.iter_mut() {
                g.colliders.retain(|c| kept.contains(c));
            }
            skelops::drop_joints(doc, &gone);
        }
    }
    if record.is_empty() {
        doc.ext.remove(BUILD_KEY);
    } else {
        doc.ext.insert(BUILD_KEY.into(), Value::Object(record));
    }
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"removed": name, "joints_dropped": dropped}))
}

fn attach_group(cfg: &mut Config, group: &str) {
    if !cfg.collider_groups.iter().any(|g| g.name == group) {
        cfg.collider_groups.push(Group { name: group.to_string(), colliders: Vec::new() });
        for s in cfg.springs.iter_mut() {
            s.collider_groups.push(group.to_string());
        }
    }
}

pub fn add_collider(doc: &mut Document, joint: &str, shape: Shape, name: Option<&str>, group: Option<&str>) -> Result<Value, String> {
    let mut cfg = model::load(doc);
    let label = match name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => unique_name(|n| cfg.colliders.iter().any(|c| c.name == n), &format!("collider_{}", joint.rsplit(':').next().unwrap_or(joint))),
    };
    cfg.colliders.push(Collider { name: label.clone(), joint: joint.to_string(), shape });
    let group = group.filter(|g| !g.is_empty()).unwrap_or("manual");
    attach_group(&mut cfg, group);
    if let Some(g) = cfg.collider_groups.iter_mut().find(|g| g.name == group) {
        g.colliders.push(label.clone());
    }
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"collider": label, "group": group}))
}

pub fn remove_collider(doc: &mut Document, name: &str) -> Result<Value, String> {
    let mut cfg = model::load(doc);
    let before = cfg.colliders.len();
    cfg.colliders.retain(|c| c.name != name);
    if cfg.colliders.len() == before {
        return Err(format!("there is no collider named {name}"));
    }
    for g in cfg.collider_groups.iter_mut() {
        g.colliders.retain(|c| c != name);
    }
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"removed": name}))
}

pub fn replace_auto(cfg: &mut Config, colliders: Vec<Collider>, groups: Vec<(String, Vec<String>)>, attach: bool) {
    cfg.colliders.retain(|c| !c.name.starts_with("auto_"));
    cfg.collider_groups.retain(|g| !g.name.starts_with("auto_"));
    for s in cfg.springs.iter_mut() {
        s.collider_groups.retain(|g| !g.starts_with("auto_"));
    }
    cfg.colliders.extend(colliders);
    for (name, members) in groups {
        if members.is_empty() {
            continue;
        }
        cfg.collider_groups.push(Group { name: name.clone(), colliders: members });
        if attach {
            for s in cfg.springs.iter_mut() {
                s.collider_groups.push(name.clone());
            }
        }
    }
}
