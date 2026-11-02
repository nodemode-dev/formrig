use frg_core::Document;
use serde_json::{json, Value};

use crate::cand;
use crate::infl::{self, Infl};
use crate::{fail, Fail};

pub type Weights = Vec<Option<Vec<Option<Infl>>>>;

pub struct Resolved {
    pub label: String,
    pub weights: Weights,
    pub scoring: Option<Document>,
    pub info: Value,
}

pub fn live(doc: &Document) -> Weights {
    doc.meshes.iter().map(|m| if m.skinned() { Some((0..m.positions.len()).map(|v| Some(infl::read(m, v))).collect()) } else { None }).collect()
}

pub fn ready(doc: &Document) -> Result<(), Fail> {
    if doc.skeleton.as_ref().is_none_or(|s| s.joints.is_empty()) || !doc.meshes.iter().any(|m| m.skinned()) {
        return Err(fail("no_skin", "build a skeleton with skin weights first"));
    }
    Ok(())
}

pub fn apply(doc: &mut Document, w: &Weights) {
    for (mi, slot) in w.iter().enumerate() {
        let Some(rows) = slot else { continue };
        let Some(mesh) = doc.meshes.get_mut(mi) else { continue };
        if rows.len() != mesh.positions.len() {
            continue;
        }
        for (v, row) in rows.iter().enumerate() {
            if let Some(list) = row {
                let old = infl::read(mesh, v);
                let next = infl::settle(&old, list.clone(), &[], 8);
                infl::write(mesh, v, &next);
            }
        }
        infl::trim(mesh);
    }
}

fn geometric(doc: &Document) -> Result<Resolved, Fail> {
    let mut clone = doc.clone();
    let cap = doc.meshes.iter().filter(|m| m.skinned()).map(infl::cap_of).max().unwrap_or(4);
    let opt = frg_skin::Options { max_influences: cap, ..frg_skin::Options::default() };
    let report = frg_skin::bind(&mut clone, &opt).map_err(|e| fail("bind_failed", e))?;
    let weights = live(&clone);
    Ok(Resolved { label: "geometric".into(), weights, info: json!({"method": report.method.as_str(), "seconds": (report.seconds * 1000.0).round() / 1000.0}), scoring: Some(clone) })
}

fn candidate(doc: &Document, index: usize) -> Result<Resolved, Fail> {
    let c = cand::get(doc, index)?;
    let map = cand::map_joints(doc, &c);
    let rows = cand::weights_of(doc, &c, &map)?;
    let mut weights: Weights = vec![None; doc.meshes.len()];
    weights[c.mesh] = Some(rows);
    let mut scoring = doc.clone();
    apply(&mut scoring, &weights);
    let info = json!({
        "source": c.source,
        "mesh": c.mesh,
        "joints": c.names.len(),
        "mapped_exact": map.exact,
        "mapped_canonical": map.canonical,
        "mapped_normalised": map.normalised,
        "folded_to_ancestor": map.folded,
        "dropped": map.dropped,
    });
    Ok(Resolved { label: format!("candidate {index}"), weights, scoring: Some(scoring), info })
}

pub fn resolve(doc: &Document, spec: &Value) -> Result<Resolved, Fail> {
    ready(doc)?;
    let text = spec.as_str().map(str::to_ascii_lowercase);
    match (spec.as_u64(), text.as_deref()) {
        (Some(i), _) => candidate(doc, i as usize),
        (None, Some("live")) => Ok(Resolved { label: "live".into(), weights: live(doc), scoring: None, info: json!({}) }),
        (None, Some("geometric")) => geometric(doc),
        (None, Some(t)) => match t.parse::<usize>() {
            Ok(i) => candidate(doc, i),
            Err(_) => Err(fail("bad_args", "a source is live, geometric or a candidate index")),
        },
        _ => Err(fail("bad_args", "a source is live, geometric or a candidate index")),
    }
}
