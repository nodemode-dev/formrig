use frg_core::Document;
use glam::{Mat4, Quat, Vec3};
use serde_json::{json, Value};

use crate::chain::Overrides;
use crate::model::{self, Jiggle, JointDef, Spring, BUILD_KEY};
use crate::skelops;

pub const PRESETS: [&str; 4] = ["breast", "belly", "cheek", "custom"];

struct Preset {
    stiffness: f64,
    drag: f64,
    gravity: f64,
    stretch: f64,
    squish: f64,
    radius: f64,
    length: f32,
}

fn preset(name: &str) -> Option<Preset> {
    Some(match name {
        "breast" => Preset { stiffness: 1.2, drag: 0.55, gravity: 0.05, stretch: 0.15, squish: 0.10, radius: 0.04, length: 0.07 },
        "belly" => Preset { stiffness: 1.0, drag: 0.60, gravity: 0.08, stretch: 0.10, squish: 0.10, radius: 0.05, length: 0.08 },
        "cheek" => Preset { stiffness: 1.5, drag: 0.65, gravity: 0.02, stretch: 0.08, squish: 0.05, radius: 0.015, length: 0.03 },
        "custom" => Preset { stiffness: 1.0, drag: 0.5, gravity: 0.05, stretch: 0.1, squish: 0.1, radius: 0.03, length: 0.05 },
        _ => return None,
    })
}

pub struct JiggleOpts<'a> {
    pub joint: &'a str,
    pub preset: &'a str,
    pub name: Option<&'a str>,
    pub length: Option<f32>,
    pub direction: Option<[f32; 3]>,
    pub max_stretch: Option<f64>,
    pub max_squish: Option<f64>,
    pub tune: Overrides,
}

pub fn add(doc: &mut Document, o: &JiggleOpts) -> Result<Value, String> {
    let p = preset(o.preset).ok_or_else(|| format!("preset must be one of {}", PRESETS.join(", ")))?;
    let names = model::joint_names(doc);
    if names.is_empty() {
        return Err("the model has no skeleton".into());
    }
    let parent = model::parents(doc);
    let at = names.iter().position(|n| n == o.joint).ok_or_else(|| format!("joint {} is not in the skeleton", o.joint))?;
    let mut cfg = model::load(doc);
    let label = match o.name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => format!("{}_jiggle", o.joint),
    };
    if cfg.springs.iter().any(|s| s.name == label) {
        return Err(format!("a spring named {label} already exists"));
    }
    if cfg.springs.iter().any(|s| s.joints.iter().any(|j| j.joint == o.joint)) {
        return Err(format!("joint {} is already in a spring chain", o.joint));
    }
    let binds = skelops::binds(doc);
    let kids: Vec<usize> = (0..names.len()).filter(|k| parent[*k] == Some(at)).collect();
    let mut created: Vec<String> = Vec::new();
    let tail = match kids.first() {
        Some(k) => *k,
        None => {
            let dir = match o.direction {
                Some(d) => Vec3::from(d).normalize_or_zero(),
                None => {
                    let up = parent[at].map(|q| binds[at].w_axis.truncate() - binds[q].w_axis.truncate()).unwrap_or(Vec3::ZERO);
                    if up.length() > 1e-6 {
                        up.normalize()
                    } else {
                        -Vec3::Y
                    }
                }
            };
            let dir = if dir == Vec3::ZERO { -Vec3::Y } else { dir };
            let at_pos = binds[at].w_axis.truncate() + dir * o.length.unwrap_or(p.length);
            let tail_name = format!("{label}_tail");
            if names.contains(&tail_name) {
                return Err(format!("a joint named {tail_name} already exists"));
            }
            let frame = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, dir), at_pos);
            let made = skelops::insert_joint(doc, &tail_name, at, &frame, &binds[at])?;
            created.push(tail_name);
            made
        }
    };
    let names = model::joint_names(doc);
    let mut def: Vec<JointDef> = [at, tail].iter().map(|j| JointDef::new(&names[*j])).collect();
    for d in def.iter_mut() {
        d.stiffness = p.stiffness;
        d.drag_force = p.drag;
        d.gravity_power = p.gravity;
        d.hit_radius = p.radius;
        o.tune.apply(d);
    }
    let max_stretch = o.max_stretch.unwrap_or(p.stretch);
    let max_squish = o.max_squish.unwrap_or(p.squish);
    cfg.springs.push(Spring { name: label.clone(), center: None, collider_groups: cfg.collider_groups.iter().map(|g| g.name.clone()).collect(), joints: def });
    cfg.jiggle.push(Jiggle { name: label.clone(), preset: o.preset.to_string(), max_stretch, max_squish });
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    if !created.is_empty() {
        let mut record = doc.ext.get(BUILD_KEY).and_then(|v| v.as_object().cloned()).unwrap_or_default();
        record.insert(label.clone(), json!({"mesh": Value::Null, "attach": o.joint, "created": created, "jiggle": true}));
        doc.ext.insert(BUILD_KEY.into(), Value::Object(record));
    }
    Ok(json!({"jiggle": label, "preset": o.preset, "joint": o.joint, "tail": names[tail], "tail_created": !created.is_empty(), "maxStretch": max_stretch, "maxSquish": max_squish, "stiffness": p.stiffness, "dragForce": p.drag, "gravityPower": p.gravity}))
}

pub fn remove(doc: &mut Document, name: &str) -> Result<Value, String> {
    let cfg = model::load(doc);
    if !cfg.jiggle.iter().any(|j| j.name == name) {
        return Err(format!("there is no jiggle chain named {name}"));
    }
    crate::chain::remove_chain(doc, name, false)
}
