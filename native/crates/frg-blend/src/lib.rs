mod blend;
mod cand;
mod compare;
mod graph;
mod infl;
mod region;
mod source;

use frg_core::Document;
use serde_json::Value;

#[derive(Debug)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

pub(crate) fn fail(code: &'static str, message: impl Into<String>) -> Fail {
    Fail { code, message: message.into() }
}

pub fn compare(doc: &Document, args: &Value) -> Result<Value, Fail> {
    compare::run(doc, args)
}

pub fn blend(doc: &mut Document, args: &Value) -> Result<(Value, bool), Fail> {
    blend::run(doc, args)
}

pub fn snapshot(doc: &mut Document, mesh: Option<usize>, source: &str) -> Result<Value, Fail> {
    let value = cand::snapshot(doc, mesh, source)?;
    let mesh_index = value["weights"]["mesh"].clone();
    let rows = value["weights"]["rows"].as_array().map_or(0, Vec::len);
    let index = cand::push(doc, value)?;
    Ok(serde_json::json!({"candidate": index, "mesh": mesh_index, "rows": rows, "count": cand::candidates(doc).len()}))
}
