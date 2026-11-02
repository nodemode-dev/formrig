use frg_core::Document;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KEY: &str = "spring";
pub const BUILD_KEY: &str = "spring_build";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    Sphere { offset: [f64; 3], radius: f64 },
    Capsule { offset: [f64; 3], tail: [f64; 3], radius: f64 },
}

impl Shape {
    pub fn radius(&self) -> f64 {
        match self {
            Shape::Sphere { radius, .. } | Shape::Capsule { radius, .. } => *radius,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collider {
    pub name: String,
    pub joint: String,
    pub shape: Shape,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    #[serde(default)]
    pub colliders: Vec<String>,
}

fn d_hit() -> f64 {
    0.02
}

fn d_stiffness() -> f64 {
    1.0
}

fn d_dir() -> [f64; 3] {
    [0.0, -1.0, 0.0]
}

fn d_drag() -> f64 {
    0.4
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JointDef {
    pub joint: String,
    #[serde(default = "d_hit")]
    pub hit_radius: f64,
    #[serde(default = "d_stiffness")]
    pub stiffness: f64,
    #[serde(default)]
    pub gravity_power: f64,
    #[serde(default = "d_dir")]
    pub gravity_dir: [f64; 3],
    #[serde(default = "d_drag")]
    pub drag_force: f64,
}

impl JointDef {
    pub fn new(joint: &str) -> JointDef {
        JointDef { joint: joint.to_string(), hit_radius: d_hit(), stiffness: d_stiffness(), gravity_power: 0.0, gravity_dir: d_dir(), drag_force: d_drag() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spring {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<String>,
    #[serde(default)]
    pub collider_groups: Vec<String>,
    pub joints: Vec<JointDef>,
}

fn d_grid_k() -> f64 {
    0.8
}

fn d_iterations() -> u32 {
    4
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub name: String,
    pub chains: Vec<String>,
    #[serde(default, rename = "loop")]
    pub closed: bool,
    #[serde(default = "d_grid_k")]
    pub stiffness: f64,
    #[serde(default = "d_iterations")]
    pub iterations: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Jiggle {
    pub name: String,
    pub preset: String,
    #[serde(default)]
    pub max_stretch: f64,
    #[serde(default)]
    pub max_squish: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default)]
    pub colliders: Vec<Collider>,
    #[serde(default)]
    pub collider_groups: Vec<Group>,
    #[serde(default)]
    pub springs: Vec<Spring>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grids: Vec<Grid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jiggle: Vec<Jiggle>,
}

impl Config {
    pub fn is_empty(&self) -> bool {
        self.colliders.is_empty() && self.collider_groups.is_empty() && self.springs.is_empty() && self.grids.is_empty() && self.jiggle.is_empty()
    }
}

pub fn load(doc: &Document) -> Config {
    doc.ext.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

pub fn store(doc: &mut Document, cfg: &Config) {
    if cfg.is_empty() {
        doc.ext.remove(KEY);
    } else {
        doc.ext.insert(KEY.into(), serde_json::to_value(cfg).unwrap_or(Value::Null));
    }
    doc.dirty = true;
}

pub fn joint_names(doc: &Document) -> Vec<String> {
    doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default()
}

pub fn parents(doc: &Document) -> Vec<Option<usize>> {
    doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.parent).collect()).unwrap_or_default()
}

pub fn is_ancestor(parent: &[Option<usize>], ancestor: usize, of: usize) -> bool {
    let mut at = parent.get(of).copied().flatten();
    let mut guard = 0;
    while let Some(p) = at {
        if p == ancestor {
            return true;
        }
        guard += 1;
        if guard > parent.len() {
            break;
        }
        at = parent.get(p).copied().flatten();
    }
    false
}

fn unique<'a>(names: impl Iterator<Item = &'a str>, what: &str) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for n in names {
        if n.is_empty() {
            return Err(format!("a {what} needs a name"));
        }
        if !seen.insert(n) {
            return Err(format!("two {what}s are named {n}"));
        }
    }
    Ok(())
}

pub fn validate(doc: &Document, cfg: &Config) -> Result<(), String> {
    if cfg.is_empty() {
        return Ok(());
    }
    let names = joint_names(doc);
    if names.is_empty() {
        return Err("the model has no skeleton".into());
    }
    let parent = parents(doc);
    let find = |n: &str| names.iter().position(|x| x == n);
    unique(cfg.colliders.iter().map(|c| c.name.as_str()), "collider")?;
    unique(cfg.collider_groups.iter().map(|c| c.name.as_str()), "collider group")?;
    unique(cfg.springs.iter().map(|c| c.name.as_str()), "spring")?;
    for c in &cfg.colliders {
        if find(&c.joint).is_none() {
            return Err(format!("collider {} sits on joint {}, which the skeleton does not have", c.name, c.joint));
        }
        let ok = match &c.shape {
            Shape::Sphere { offset, radius } => offset.iter().all(|x| x.is_finite()) && radius.is_finite() && *radius > 0.0,
            Shape::Capsule { offset, tail, radius } => offset.iter().chain(tail.iter()).all(|x| x.is_finite()) && radius.is_finite() && *radius > 0.0,
        };
        if !ok {
            return Err(format!("collider {} needs finite numbers and a radius above zero", c.name));
        }
    }
    for g in &cfg.collider_groups {
        if let Some(missing) = g.colliders.iter().find(|n| !cfg.colliders.iter().any(|c| &c.name == *n)) {
            return Err(format!("collider group {} lists {missing}, which does not exist", g.name));
        }
    }
    let mut used: Vec<Option<&str>> = vec![None; names.len()];
    for s in &cfg.springs {
        if s.joints.len() < 2 {
            return Err(format!("spring {} needs at least two joints", s.name));
        }
        if let Some(missing) = s.collider_groups.iter().find(|n| !cfg.collider_groups.iter().any(|g| &g.name == *n)) {
            return Err(format!("spring {} uses collider group {missing}, which does not exist", s.name));
        }
        let mut idx = Vec::with_capacity(s.joints.len());
        for j in &s.joints {
            let i = find(&j.joint).ok_or_else(|| format!("spring {} names joint {}, which the skeleton does not have", s.name, j.joint))?;
            if let Some(other) = used[i] {
                return Err(format!("joint {} is in springs {other} and {} at once", j.joint, s.name));
            }
            used[i] = Some(s.name.as_str());
            let sane = [j.hit_radius, j.stiffness, j.gravity_power, j.drag_force].iter().all(|x| x.is_finite()) && j.gravity_dir.iter().all(|x| x.is_finite());
            if !sane || j.hit_radius < 0.0 || j.stiffness < 0.0 || !(0.0..=1.0).contains(&j.drag_force) {
                return Err(format!("joint {} in spring {} needs hitRadius and stiffness of zero or more and dragForce between 0 and 1", j.joint, s.name));
            }
            idx.push(i);
        }
        for pair in idx.windows(2) {
            if !is_ancestor(&parent, pair[0], pair[1]) {
                return Err(format!("in spring {} joint {} is not an ancestor of {}", s.name, names[pair[0]], names[pair[1]]));
            }
        }
        if let Some(c) = &s.center {
            let ci = find(c).ok_or_else(|| format!("spring {} has center {c}, which the skeleton does not have", s.name))?;
            if ci != idx[0] && !is_ancestor(&parent, ci, idx[0]) {
                return Err(format!("the center {c} of spring {} must be its first joint or an ancestor of it", s.name));
            }
        }
    }
    unique(cfg.grids.iter().map(|g| g.name.as_str()), "grid")?;
    let mut in_grid: Vec<&str> = Vec::new();
    for g in &cfg.grids {
        if g.chains.len() < 2 {
            return Err(format!("grid {} needs at least two chains", g.name));
        }
        if !(0.0..=1.0).contains(&g.stiffness) || !g.stiffness.is_finite() || !(1..=16).contains(&g.iterations) {
            return Err(format!("grid {} needs a stiffness between 0 and 1 and 1 to 16 iterations", g.name));
        }
        for c in &g.chains {
            if !cfg.springs.iter().any(|s| &s.name == c) {
                return Err(format!("grid {} lists chain {c}, which does not exist", g.name));
            }
            if in_grid.contains(&c.as_str()) {
                return Err(format!("chain {c} is in two grids"));
            }
            in_grid.push(c.as_str());
        }
    }
    for j in &cfg.jiggle {
        if !cfg.springs.iter().any(|s| s.name == j.name) {
            return Err(format!("jiggle {} has no spring of that name", j.name));
        }
        if !(j.max_stretch.is_finite() && j.max_squish.is_finite()) || j.max_stretch < 0.0 || !(0.0..1.0).contains(&j.max_squish) {
            return Err(format!("jiggle {} needs maxStretch of zero or more and maxSquish from 0 up to 1", j.name));
        }
    }
    for s in &cfg.springs {
        let Some(c) = &s.center else { continue };
        let Some(ci) = find(c) else { continue };
        for other in cfg.springs.iter().filter(|o| o.name != s.name) {
            for j in &other.joints {
                if let Some(ji) = find(&j.joint) {
                    if ji == ci || is_ancestor(&parent, ji, ci) {
                        return Err(format!("the center {c} of spring {} is a joint of spring {} or below one", s.name, other.name));
                    }
                }
            }
        }
    }
    Ok(())
}
