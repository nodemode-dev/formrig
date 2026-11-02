use std::collections::BTreeMap;

use frg_core::Document;
use serde_json::Value;

pub type Weights = Vec<(String, f32)>;

#[derive(Debug, Clone, Default)]
pub struct Maps {
    pub rhubarb: BTreeMap<String, Weights>,
    pub visemes: BTreeMap<String, Weights>,
    pub aliases: BTreeMap<String, String>,
}

impl Maps {
    pub fn viseme_name<'a>(&'a self, name: &'a str) -> &'a str {
        self.aliases.get(name).map(String::as_str).unwrap_or(name)
    }
}

fn listed(table: &BTreeMap<String, frg_facefit::mappings::Weights>) -> BTreeMap<String, Weights> {
    table.iter().map(|(k, w)| (k.clone(), w.iter().map(|(n, x)| (n.clone(), *x)).collect())).collect()
}

pub fn default_maps() -> Maps {
    let m = frg_facefit::mappings::defaults();
    Maps { rhubarb: listed(&m.rhubarb), visemes: listed(&m.visemes), aliases: m.viseme_aliases.clone() }
}

fn weights_of(v: &Value) -> Option<Weights> {
    match v {
        Value::Object(m) => m.iter().map(|(k, w)| w.as_f64().map(|w| (k.clone(), w as f32))).collect(),
        Value::Array(a) => a
            .iter()
            .map(|p| {
                let p = p.as_array()?;
                Some((p.first()?.as_str()?.to_string(), p.get(1)?.as_f64()? as f32))
            })
            .collect(),
        _ => None,
    }
}

fn table(v: &Value) -> Option<BTreeMap<String, Weights>> {
    v.as_object()?.iter().map(|(k, w)| weights_of(w).map(|w| (k.clone(), w))).collect()
}

pub fn merge_json(maps: &mut Maps, v: &Value) -> Result<(), String> {
    if let Some(t) = v.get("rhubarb") {
        maps.rhubarb.extend(table(t).ok_or("mappings.rhubarb must map each shape to viseme weights")?);
    }
    if let Some(t) = v.get("visemes") {
        maps.visemes.extend(table(t).ok_or("mappings.visemes must map each viseme to ARKit weights")?);
    }
    Ok(())
}

pub fn resolve(doc: &Document) -> Result<Maps, String> {
    let mut maps = default_maps();
    if let Some(over) = doc.ext.get("face_mappings") {
        merge_json(&mut maps, over)?;
    }
    Ok(maps)
}
