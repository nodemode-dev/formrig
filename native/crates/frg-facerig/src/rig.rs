use std::collections::{BTreeMap, BTreeSet};

use frg_core::Document;
use serde_json::{json, Value};

const OPPOSED: [(&str, &str); 12] = [
    ("jaw_shift_left", "jaw_shift_right"),
    ("mouth_shift_left", "mouth_shift_right"),
    ("eye_left_l", "eye_right_l"),
    ("eye_left_r", "eye_right_r"),
    ("eye_up_l", "eye_down_l"),
    ("eye_up_r", "eye_down_r"),
    ("mouth_corner_up_l", "mouth_corner_down_l"),
    ("mouth_corner_up_r", "mouth_corner_down_r"),
    ("nostril_flare_l", "nostril_narrow_l"),
    ("nostril_flare_r", "nostril_narrow_r"),
    ("cheek_puff_l", "cheek_hollow_l"),
    ("cheek_puff_r", "cheek_hollow_r"),
];

pub struct Found {
    pub mesh: usize,
    pub index: BTreeMap<String, usize>,
}

pub enum Source {
    Pose(String),
    Values(BTreeMap<String, f32>),
    Capture { scheme: String, values: BTreeMap<String, f32> },
    Reset,
}

pub struct Spec {
    pub source: Source,
    pub mirror: bool,
    pub amount: f32,
    pub replace: bool,
}

pub struct Applied {
    pub meshes: Vec<usize>,
    pub set: usize,
    pub unmapped: Vec<String>,
    pub absent: Vec<String>,
    pub values: BTreeMap<String, f32>,
}

pub fn control_ids() -> BTreeSet<&'static str> {
    frg_facesolve::controls().iter().map(|c| c.id.as_str()).collect()
}

pub fn found(doc: &Document) -> Vec<Found> {
    let ids = control_ids();
    doc.meshes
        .iter()
        .enumerate()
        .filter_map(|(mesh, m)| {
            let index: BTreeMap<String, usize> = m.morphs.iter().enumerate().filter(|(_, x)| ids.contains(x.name.as_str())).map(|(i, x)| (x.name.clone(), i)).collect();
            (!index.is_empty()).then_some(Found { mesh, index })
        })
        .collect()
}

pub fn net(values: &mut BTreeMap<String, f32>) {
    for (a, b) in OPPOSED {
        let (va, vb) = (values.get(a).copied().unwrap_or(0.0), values.get(b).copied().unwrap_or(0.0));
        if va == 0.0 && vb == 0.0 {
            continue;
        }
        let d = va - vb;
        values.insert(a.to_string(), d.max(0.0));
        values.insert(b.to_string(), (-d).max(0.0));
    }
    for v in values.values_mut() {
        *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    }
}

pub fn current(doc: &Document) -> BTreeMap<String, f32> {
    let mut out = BTreeMap::new();
    if let Some(f) = found(doc).first() {
        let mesh = &doc.meshes[f.mesh];
        for (id, i) in &f.index {
            out.insert(id.clone(), mesh.morph_weights.get(*i).copied().unwrap_or(0.0));
        }
    }
    out
}

pub fn resolve(spec: &Spec) -> Result<(BTreeMap<String, f32>, Vec<String>), String> {
    let ids = control_ids();
    let flip = |id: &str| if spec.mirror { frg_facesolve::mirror_control(id) } else { id.to_string() };
    match &spec.source {
        Source::Reset => Ok((BTreeMap::new(), Vec::new())),
        Source::Pose(name) => {
            let pose = frg_facesolve::pose(name).ok_or_else(|| format!("no face pose {name} (known: {})", frg_facesolve::pose_names().join(", ")))?;
            Ok((pose.into_iter().map(|(k, v)| (flip(&k), v)).collect(), Vec::new()))
        }
        Source::Values(values) => {
            let mut out = BTreeMap::new();
            for (id, v) in values {
                if !ids.contains(id.as_str()) {
                    return Err(format!("no face control {id}; face.rig.state lists the controls"));
                }
                if !v.is_finite() {
                    return Err(format!("the value of {id} is not a number"));
                }
                out.insert(flip(id), v.clamp(0.0, 1.0));
            }
            Ok((out, Vec::new()))
        }
        Source::Capture { scheme, values } => frg_facesolve::from_capture(scheme, values, spec.mirror),
    }
}

pub fn apply(doc: &mut Document, spec: &Spec) -> Result<Applied, String> {
    let targets = found(doc);
    if targets.is_empty() {
        return Err("this character has none of the face rig's morph targets (brow_down_l, lid_close_l, jaw_open and the rest); characters made in FormFabric or FormCharacter carry them".into());
    }
    let (mut wanted, unmapped) = resolve(spec)?;
    let amount = if spec.amount.is_finite() { spec.amount.clamp(0.0, 4.0) } else { 1.0 };
    for v in wanted.values_mut() {
        *v *= amount;
    }
    let mut values: BTreeMap<String, f32> = if spec.replace || matches!(spec.source, Source::Reset) { BTreeMap::new() } else { current(doc) };
    for (id, v) in &wanted {
        *values.entry(id.clone()).or_default() += *v;
    }
    net(&mut values);
    let present: BTreeSet<&String> = targets.iter().flat_map(|t| t.index.keys()).collect();
    let absent: Vec<String> = wanted.keys().filter(|id| !present.contains(id)).cloned().collect();
    let mut meshes = Vec::new();
    for t in &targets {
        let mesh = &mut doc.meshes[t.mesh];
        mesh.morph_weights.resize(mesh.morphs.len(), 0.0);
        for (id, i) in &t.index {
            mesh.morph_weights[*i] = values.get(id).copied().unwrap_or(0.0);
        }
        meshes.push(t.mesh);
    }
    let set = values.values().filter(|v| **v > 0.0).count();
    Ok(Applied { meshes, set, unmapped, absent, values })
}

pub fn describe(doc: &Document) -> Value {
    let targets = found(doc);
    let now = current(doc);
    let present: BTreeSet<&String> = targets.iter().flat_map(|t| t.index.keys()).collect();
    let mut groups: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for c in frg_facesolve::controls() {
        groups.entry(c.group.as_str()).or_default().push(json!({
            "id": c.id,
            "side": c.side,
            "present": present.contains(&c.id),
            "value": now.get(&c.id).copied().unwrap_or(0.0),
        }));
    }
    let total = frg_facesolve::controls().len();
    let meshes: Vec<Value> = targets.iter().map(|t| json!({"mesh": t.mesh, "name": doc.meshes[t.mesh].name, "controls": t.index.len()})).collect();
    let missing: Vec<&str> = if present.is_empty() { Vec::new() } else { frg_facesolve::controls().iter().filter(|c| !present.contains(&c.id)).map(|c| c.id.as_str()).collect() };
    json!({
        "ready": !present.is_empty(),
        "present": present.len(),
        "total": total,
        "meshes": meshes,
        "missing": missing,
        "groups": groups.into_iter().map(|(g, list)| json!({"group": g, "controls": list})).collect::<Vec<_>>(),
        "poses": frg_facesolve::pose_names(),
        "capture_schemes": frg_facesolve::capture_schemes(),
        "message": if present.is_empty() { "this character has none of the face rig's morph targets; characters made in FormFabric or FormCharacter carry them" } else { "ready" },
    })
}
