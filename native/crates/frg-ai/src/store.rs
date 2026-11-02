use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use frg_core::Document;
use serde_json::{json, Map, Value};

use crate::build::{canonical_of, sparse_rows};
use crate::input::{parents_first, parse_joints, parse_weight_sets, parse_weights, Input, JointIn, WeightsIn};

pub const KEY: &str = "ai";
pub const MAX_CANDIDATES: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: u64,
    pub source: String,
    pub created: u64,
    pub joints: Vec<JointIn>,
    pub weights: Option<WeightsIn>,
    pub extra: Vec<WeightsIn>,
    pub vertices: Option<usize>,
}

impl Candidate {
    pub fn per_vertex(&self, count: usize) -> Vec<Vec<(usize, f32)>> {
        let index: HashMap<&str, usize> = self.joints.iter().enumerate().map(|(i, j)| (j.name.as_str(), i)).collect();
        let mut out = vec![Vec::new(); count];
        if let Some(w) = &self.weights {
            for (v, name, x) in &w.rows {
                if let (Some(slot), Some(j)) = (out.get_mut(*v as usize), index.get(name.as_str())) {
                    slot.push((*j, *x));
                }
            }
        }
        out
    }

    pub fn canonical(&self) -> BTreeMap<String, String> {
        canonical_of(&self.joints).unwrap_or_default()
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn object(doc: &Document) -> Map<String, Value> {
    doc.ext.get(KEY).and_then(Value::as_object).cloned().unwrap_or_default()
}

fn list(obj: &Map<String, Value>) -> Vec<Value> {
    obj.get("candidates").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn read(v: &Value, fallback_id: u64) -> Option<Candidate> {
    let joints = parse_joints(v.get("joints")?).ok()?;
    let weights = match v.get("weights") {
        None => None,
        Some(w) => parse_weights(w).ok()?,
    };
    let extra = match v.get("more_weights") {
        None => Vec::new(),
        Some(w) => {
            let (first, rest) = parse_weight_sets(w).ok()?;
            first.into_iter().chain(rest).collect()
        }
    };
    Some(Candidate {
        id: v.get("id").and_then(Value::as_u64).unwrap_or(fallback_id),
        source: v.get("source").and_then(Value::as_str).unwrap_or("external").to_string(),
        created: v.get("created").and_then(Value::as_u64).unwrap_or(0),
        joints,
        weights,
        extra,
        vertices: v.get("vertices").and_then(Value::as_u64).map(|n| n as usize),
    })
}

pub fn candidates(doc: &Document) -> Vec<Candidate> {
    list(&object(doc)).iter().enumerate().filter_map(|(i, v)| read(v, i as u64 + 1)).collect()
}

pub fn note_applied(doc: &mut Document, source: &str, joints: usize, bound: &str) {
    let mut obj = object(doc);
    obj.insert("applied".into(), json!({"source": source, "joints": joints, "bound": bound, "at": now()}));
    doc.ext.insert(KEY.into(), Value::Object(obj));
}

pub fn add_candidate(doc: &mut Document, input: &Input) -> Result<usize, String> {
    parents_first(&input.joints)?;
    let mut obj = object(doc);
    let mut items = list(&obj);
    if items.len() >= MAX_CANDIDATES {
        return Err(format!("there are already {MAX_CANDIDATES} candidates; remove one first"));
    }
    let mut vertices = None;
    let mut weights = Value::Null;
    let mut more: Vec<Value> = Vec::new();
    let names: HashMap<&str, u16> = input.joints.iter().enumerate().map(|(i, j)| (j.name.as_str(), i as u16)).collect();
    for (k, w) in input.weights.iter().chain(input.extra.iter()).enumerate() {
        let count = doc.meshes.get(w.mesh).ok_or_else(|| format!("weights name mesh {} but the document has {}", w.mesh, doc.meshes.len()))?.vertex_count();
        let (per, _, _) = sparse_rows(w, &names, count, input.max_influences)?;
        let rows: Vec<Value> = per.iter().enumerate().flat_map(|(v, s)| s.iter().map(move |(j, x)| (v, *j, *x))).map(|(v, j, x)| json!([v, input.joints[j as usize].name, x])).collect();
        if k == 0 {
            weights = json!({"mesh": w.mesh, "rows": rows});
            vertices = Some(count);
        } else {
            more.push(json!({"mesh": w.mesh, "rows": rows}));
        }
    }
    let id = obj.get("next_id").and_then(Value::as_u64).unwrap_or(items.len() as u64 + 1).max(items.iter().filter_map(|c| c.get("id").and_then(Value::as_u64)).max().unwrap_or(0) + 1);
    let joints: Vec<Value> = input.joints.iter().map(|j| json!({"name": j.name, "parent": j.parent, "position": j.position})).collect();
    let mut entry = json!({"id": id, "source": input.source, "created": now(), "joints": joints, "weights": weights, "canonical": canonical_of(&input.joints)?});
    if let Some(n) = vertices {
        entry["vertices"] = json!(n);
    }
    if !more.is_empty() {
        entry["more_weights"] = Value::Array(more);
    }
    items.push(entry);
    obj.insert("next_id".into(), json!(id + 1));
    obj.insert("version".into(), json!(1));
    obj.insert("candidates".into(), Value::Array(items));
    doc.ext.insert(KEY.into(), Value::Object(obj));
    Ok(candidates(doc).len() - 1)
}

pub fn remove_candidate(doc: &mut Document, index: usize) -> Result<u64, String> {
    let mut obj = object(doc);
    let mut items = list(&obj);
    if index >= items.len() {
        return Err(format!("there is no candidate {index}; there are {}", items.len()));
    }
    let gone = items.remove(index);
    obj.insert("candidates".into(), Value::Array(items));
    doc.ext.insert(KEY.into(), Value::Object(obj));
    Ok(gone.get("id").and_then(Value::as_u64).unwrap_or(0))
}

pub fn candidate_input(doc: &Document, index: usize, max_influences: usize) -> Result<Input, String> {
    let c = candidates(doc).into_iter().nth(index).ok_or_else(|| format!("there is no candidate {index}"))?;
    Ok(Input { joints: c.joints, weights: c.weights, extra: c.extra, source: c.source, max_influences })
}

pub fn summary(doc: &Document, detail: Option<usize>) -> Value {
    let live: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    let live_canon: std::collections::HashSet<String> = frg_convert::canonical_map(doc).into_values().collect();
    let rows: Vec<Value> = candidates(doc)
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let canon = c.canonical();
            let shared = canon.values().filter(|v| live_canon.contains(*v)).count();
            let same = !live.is_empty() && live.len() == c.joints.len() && c.joints.iter().all(|j| live.contains(&j.name));
            let mut row = json!({
                "index": i,
                "id": c.id,
                "source": c.source,
                "created": c.created,
                "joints": c.joints.len(),
                "roots": c.joints.iter().filter(|j| j.parent.is_none()).count(),
                "weights": c.weights.as_ref().map(|w| json!({"mesh": w.mesh, "rows": w.rows.len(), "vertices": c.vertices})),
                "more_weights": c.extra.iter().map(|w| json!({"mesh": w.mesh, "rows": w.rows.len()})).collect::<Vec<_>>(),
                "mapped": canon.len(),
                "shared_canonical": shared,
                "same_joint_names": same,
            });
            if detail == Some(i) {
                row["joint_list"] = json!(c.joints.iter().map(|j| json!({"name": j.name, "parent": j.parent, "position": j.position})).collect::<Vec<_>>());
                row["canonical"] = json!(canon);
            }
            row
        })
        .collect();
    json!({"candidates": rows, "limit": MAX_CANDIDATES, "applied": object(doc).get("applied")})
}
