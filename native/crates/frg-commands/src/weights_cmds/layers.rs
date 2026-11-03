use frg_core::Document;
use frg_weights::blend::{Dab, Op};
use frg_weights::stack::{Edit, MaskOp};
use frg_weights::Fail;
use serde_json::{json, Value};

use super::{bad, conv, flag, need_doc, num, point, uint, vertex_list};
use crate::doc_cmds::summary_of;
use crate::{args, Command, CommandError, Group, Session, READ, WRITE};

fn int(a: &Value, key: &str) -> Result<i64, CommandError> {
    a.get(key).and_then(Value::as_i64).ok_or_else(|| bad(format!("{key} must be an integer")))
}

fn opt_int(a: &Value, key: &str) -> Result<Option<i64>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => Ok(Some(int(a, key)?)),
    }
}

fn joint_array(a: &Value, key: &str) -> Result<Option<Vec<u16>>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let list = v.as_array().ok_or_else(|| bad(format!("{key} must be an array of joint indices")))?;
            list.iter().map(|x| x.as_u64().filter(|n| *n < 65535).map(|n| n as u16).ok_or_else(|| bad(format!("{key} must hold joint indices")))).collect::<Result<Vec<u16>, _>>().map(Some)
        }
    }
}

fn mode_arg(a: &Value) -> Result<Option<String>, CommandError> {
    match a.get("mode") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().map(|t| Some(t.to_string())).ok_or_else(|| bad("mode must be over, add or replace_influences")),
    }
}

fn skinned_mesh(s: &Session, a: &Value) -> Result<usize, CommandError> {
    need_doc(s)?;
    let mi = uint(a, "mesh")?;
    match s.doc.meshes.get(mi) {
        None => Err(CommandError::new("bad_index", format!("there is no mesh {mi}"))),
        Some(m) if !m.skinned() => Err(CommandError::new("not_skinned", format!("mesh {mi} carries no skin weights; bind first"))),
        Some(_) => Ok(mi),
    }
}

fn change(s: &mut Session, mi: usize, label: &str, f: impl FnOnce(&mut Document) -> Result<Value, Fail>) -> Result<Value, CommandError> {
    let mut doc = s.doc.clone();
    let detail = f(&mut doc).map_err(conv)?;
    doc.dirty = true;
    s.replace(label, doc);
    let mut out = summary_of(s);
    out["layers"] = frg_weights::stack::describe(&s.doc, mi);
    out["detail"] = detail;
    Ok(out)
}

fn mesh_schema(extra: Value, required: &[&str]) -> Value {
    let mut props = json!({"mesh": {"type": "integer", "description": "Engine mesh index of a skinned mesh."}});
    if let (Some(into), Some(from)) = (props.as_object_mut(), extra.as_object()) {
        from.iter().for_each(|(k, v)| {
            into.insert(k.clone(), v.clone());
        });
    }
    let mut req = vec!["mesh"];
    req.extend(required);
    json!({"type": "object", "properties": props, "required": req, "additionalProperties": false})
}

fn layer_prop() -> Value {
    json!({"layer": {"type": "integer", "description": "Layer index, 0 is the lowest layer above the base."}})
}

fn list_schema() -> Value {
    json!({"type": "object", "properties": {"mesh": {"type": "integer", "description": "One mesh; every skinned mesh when absent."}}, "required": [], "additionalProperties": false})
}

fn list(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    let wanted = super::mesh_opt(a, "mesh")?;
    let meshes: Vec<Value> = s.doc.meshes.iter().enumerate().filter(|(i, m)| m.skinned() && wanted.is_none_or(|w| w == *i)).map(|(i, _)| frg_weights::stack::describe(&s.doc, i)).collect();
    if let (Some(w), true) = (wanted, meshes.is_empty()) {
        return Err(CommandError::new("not_skinned", format!("mesh {w} carries no skin weights or does not exist")));
    }
    Ok(json!({"meshes": meshes}))
}

fn create_schema() -> Value {
    mesh_schema(
        json!({
            "name": {"type": "string"},
            "mode": {"type": "string", "enum": ["over", "add", "replace_influences"], "description": "over covers what is below it by its weights, mask and opacity (default). add shifts the row below by signed weights from -1 to 1. replace_influences pins the joints in influences to the layer weights and lets the others take the rest."},
            "influences": {"type": "array", "items": {"type": "integer"}, "description": "Joint indices the layer owns; only for replace_influences."},
            "opacity": {"type": "number", "description": "0 to 1, default 1."},
            "above": {"type": "integer", "description": "Put the new layer just above this layer (-1 for the base); on top when absent."},
            "select": {"type": "boolean", "description": "Make it the layer that weights commands edit, default true."}
        }),
        &[],
    )
}

fn create(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let name = a.get("name").and_then(Value::as_str).map(str::to_string);
    let mode = mode_arg(a)?.unwrap_or_else(|| "over".to_string());
    let opacity = num(a, "opacity", 0.0, 1.0, Some(1.0))?;
    let above = opt_int(a, "above")?;
    let select = flag(a, "select", true)?;
    let influences = joint_array(a, "influences")?.unwrap_or_default();
    change(s, mi, "Add Layer", |doc| {
        let made = frg_weights::stack::create(doc, mi, frg_weights::stack::New { name: name.as_deref(), mode: &mode, opacity, above, select, influences: &influences })?;
        Ok(json!({"index": made.index, "warnings": made.warnings}))
    })
}

fn set_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("name".into(), json!({"type": "string"}));
        m.insert("enabled".into(), json!({"type": "boolean"}));
        m.insert("opacity".into(), json!({"type": "number"}));
        m.insert("mode".into(), json!({"type": "string", "enum": ["over", "add", "replace_influences"]}));
        m.insert("influences".into(), json!({"type": "array", "items": {"type": "integer"}, "description": "Joint indices the layer owns (replaces the set); only for replace_influences. An empty array clears it."}));
        m.insert("locked_influences".into(), json!({"type": "array", "description": "Joint indices that weights commands leave alone while this layer is the one being edited."}));
    }
    mesh_schema(extra, &["layer"])
}

fn set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    let opacity = match a.get("opacity") {
        None | Some(Value::Null) => None,
        Some(_) => Some(num(a, "opacity", 0.0, 1.0, None)?),
    };
    let enabled = match a.get("enabled") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_bool().ok_or_else(|| bad("enabled must be a boolean"))?),
    };
    let locked = match a.get("locked_influences") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_array().ok_or_else(|| bad("locked_influences must be an array of joint indices"))?.iter().map(|x| x.as_u64().filter(|n| *n < 65535).map(|n| n as u16).ok_or_else(|| bad("locked_influences must hold joint indices"))).collect::<Result<Vec<u16>, _>>()?),
    };
    let name = a.get("name").and_then(Value::as_str).map(str::to_string);
    let mode = mode_arg(a)?;
    let influences = joint_array(a, "influences")?;
    change(s, mi, "Change Layer", |doc| {
        let warnings = frg_weights::stack::set(doc, mi, layer, Edit { name: name.as_deref(), enabled, opacity, mode: mode.as_deref(), locked, influences })?;
        Ok(json!({"warnings": warnings}))
    })
}

fn select_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("layer".into(), json!({"type": "integer", "description": "Layer index, or -1 for the base."}));
    }
    mesh_schema(extra, &["layer"])
}

fn select(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    change(s, mi, "Select Layer", |doc| frg_weights::stack::select(doc, mi, layer).map(|_| json!({})))
}

fn reorder_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("to".into(), json!({"type": "integer", "description": "New index of the layer."}));
    }
    mesh_schema(extra, &["layer", "to"])
}

fn reorder(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let (layer, to) = (int(a, "layer")?, int(a, "to")?);
    change(s, mi, "Reorder Layers", |doc| frg_weights::stack::reorder(doc, mi, layer, to).map(|_| json!({})))
}

fn layer_only_schema() -> Value {
    mesh_schema(layer_prop(), &["layer"])
}

fn duplicate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    change(s, mi, "Duplicate Layer", |doc| frg_weights::stack::duplicate(doc, mi, layer).map(|i| json!({"index": i})))
}

fn delete(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    change(s, mi, "Delete Layer", |doc| frg_weights::stack::delete(doc, mi, layer).map(|_| json!({})))
}

fn mask_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("op".into(), json!({"type": "string", "enum": ["paint", "flood", "invert", "clear", "from_selection"]}));
        m.insert("value".into(), json!({"type": "number", "description": "0 to 1, default 1."}));
        m.insert("indices".into(), json!({"type": "array", "description": "Vertex indices for paint and from_selection."}));
        m.insert("falloff".into(), json!({"type": "array", "description": "One 0..1 strength per index for paint."}));
    }
    mesh_schema(extra, &["layer", "op"])
}

fn falloff(a: &Value) -> Result<Vec<f32>, CommandError> {
    match a.get("falloff") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(v) => v.as_array().ok_or_else(|| bad("falloff must be an array"))?.iter().map(|x| x.as_f64().map(|f| f as f32).filter(|f| f.is_finite()).ok_or_else(|| bad("falloff must be numbers"))).collect(),
    }
}

fn mask(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    let value = num(a, "value", 0.0, 1.0, Some(1.0))?;
    let indices = vertex_list(a, "indices")?;
    let fall = falloff(a)?;
    if !fall.is_empty() && indices.as_ref().is_none_or(|i| i.len() != fall.len()) {
        return Err(bad("falloff must have one value per index"));
    }
    let op = match args::string(a, "op")? {
        "paint" => MaskOp::Paint { value, indices: indices.ok_or_else(|| bad("paint needs indices"))?, falloff: fall },
        "flood" => MaskOp::Flood(value),
        "invert" => MaskOp::Invert,
        "clear" => MaskOp::Clear,
        "from_selection" => MaskOp::FromSelection { value, indices: indices.ok_or_else(|| bad("from_selection needs indices"))? },
        _ => return Err(bad("op must be paint, flood, invert, clear or from_selection")),
    };
    change(s, mi, "Layer Mask", |doc| frg_weights::stack::mask(doc, mi, layer, op).map(|n| json!({"changed": n})))
}

fn convert_mask(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    change(s, mi, "Convert Layer Mask", |doc| frg_weights::stack::convert_mask(doc, mi, layer).map(|_| json!({})))
}

fn signed_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("indices".into(), json!({"type": "array", "items": {"type": "integer"}, "description": "Vertex indices the stroke touched."}));
        m.insert("joint".into(), json!({"type": "integer", "description": "Joint whose signed weight is written."}));
        m.insert("value".into(), json!({"type": "number", "description": "-1 to 1."}));
        m.insert("op".into(), json!({"type": "string", "enum": ["set", "add"], "description": "set moves the entry toward value, add adds value. Default set."}));
        m.insert("falloff".into(), json!({"type": "array", "description": "One 0..1 strength per index."}));
    }
    mesh_schema(extra, &["layer", "indices", "joint", "value"])
}

fn signed(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    let indices = vertex_list(a, "indices")?.ok_or_else(|| bad("indices must be an array of vertex indices"))?;
    let fall = falloff(a)?;
    if !fall.is_empty() && fall.len() != indices.len() {
        return Err(bad("falloff must have one value per index"));
    }
    let joint = u16::try_from(uint(a, "joint")?).map_err(|_| bad("joint must be a joint index"))?;
    let value = num(a, "value", -1.0, 1.0, None)?;
    let additive = match a.get("op") {
        None | Some(Value::Null) => false,
        Some(v) => match v.as_str() {
            Some("set") => false,
            Some("add") => true,
            _ => return Err(bad("op must be set or add")),
        },
    };
    change(s, mi, "Signed Layer Weights", |doc| frg_weights::stack::signed(doc, mi, frg_weights::stack::Signed { layer, indices: &indices, falloff: &fall, joint, value, additive }).map(|n| json!({"changed": n})))
}

fn merge_down(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    change(s, mi, "Merge Layer Down", |doc| frg_weights::stack::merge_down(doc, mi, layer).map(|_| json!({})))
}

fn flatten_schema() -> Value {
    mesh_schema(
        json!({
            "keep_layers": {"type": "boolean", "description": "Keep the layers switched off above the new base instead of deleting them. Default false."},
            "respect_locks": {"type": "boolean", "description": "Locked joints keep their base weights. Default false, so the result equals what the layers showed."}
        }),
        &[],
    )
}

fn flatten(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let keep = flag(a, "keep_layers", false)?;
    let locks = flag(a, "respect_locks", false)?;
    change(s, mi, "Flatten Layers", |doc| frg_weights::stack::flatten(doc, mi, keep, locks).map(|n| json!({"flattened": n})))
}

fn evaluate_schema() -> Value {
    mesh_schema(json!({}), &[])
}

fn evaluate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    frg_weights::stack::report(&s.doc, mi).map_err(conv)
}

fn get_schema() -> Value {
    let mut extra = layer_prop();
    if let Some(m) = extra.as_object_mut() {
        m.insert("vertices".into(), json!({"type": "array", "items": {"type": "integer"}, "description": "Only these vertices, in this order; every vertex when absent."}));
        m.insert("joint".into(), json!({"type": "integer", "description": "Also return the layer weight of this joint per vertex (signed for an add layer, 0 where the layer has none)."}));
    }
    mesh_schema(extra, &["layer"])
}

fn get(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let layer = int(a, "layer")?;
    let n = s.doc.meshes[mi].positions.len();
    let l = usize::try_from(layer).ok().and_then(|i| frg_weights::stack::layer_of(&s.doc, mi, i)).ok_or_else(|| CommandError::new("bad_index", format!("mesh {mi} has no layer {layer}")))?;
    let painted = l.mask.is_some();
    let full: Vec<f32> = match &l.mask {
        Some(m) => m.iter().map(|x| if x.is_finite() { *x } else { 1.0 }).collect(),
        None => vec![1.0; n],
    };
    let list = vertex_list(a, "vertices")?;
    let picked = match &list {
        None => full,
        Some(list) => list.iter().map(|v| full.get(*v as usize).copied().ok_or_else(|| bad(format!("vertex {v} is out of range")))).collect::<Result<Vec<f32>, _>>()?,
    };
    let text = frg_drive::dqmask::encode_f32(&picked);
    let mut out = json!({"mesh": mi, "layer": layer, "name": l.name, "enabled": l.enabled, "opacity": l.opacity, "mode": l.mode, "influences": l.set, "vertices": n, "count": picked.len(), "painted": painted, "encoding": "base64 little endian f32, one per vertex, 1 where the layer has no mask", "mask": text});
    if let Some(j) = a.get("joint").filter(|v| !v.is_null()) {
        let joint = j.as_u64().filter(|x| *x < 65535).map(|x| x as u16).ok_or_else(|| bad("joint must be a joint index"))?;
        if joint as usize >= s.doc.skeleton.as_ref().map_or(0, |k| k.joints.len()) {
            return Err(bad(format!("joint {joint} does not exist")));
        }
        let column = |v: usize| l.rows.get(v).and_then(|r| r.iter().find(|e| e.0 == joint)).map_or(0.0, |e| e.1);
        let values: Vec<f32> = match &list {
            None => (0..n).map(column).collect(),
            Some(list) => list.iter().map(|v| column(*v as usize)).collect(),
        };
        out["joint"] = json!(joint);
        out["values"] = json!(frg_drive::dqmask::encode_f32(&values));
        out["values_encoding"] = json!("base64 little endian f32, one per vertex, signed");
    }
    Ok(out)
}

fn dq_get_schema() -> Value {
    mesh_schema(json!({}), &[])
}

fn dq_get(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let n = s.doc.meshes[mi].positions.len();
    let mask = frg_drive::dqmask::load(&s.doc, mi);
    let painted = mask.as_ref().is_some_and(|m| m.iter().any(|x| *x != 0.0));
    let text = frg_drive::dqmask::encode_f32(&mask.unwrap_or_else(|| vec![0.0; n]));
    Ok(json!({"mesh": mi, "vertices": n, "painted": painted, "encoding": "base64 little endian f32, one per vertex, 0 linear and 1 dual quaternion", "mask": text}))
}

fn dab_of(a: &Value) -> Result<Dab, CommandError> {
    match a.get("mode") {
        None | Some(Value::Null) => Ok(Dab::Replace),
        Some(v) => v.as_str().and_then(Dab::parse).ok_or_else(|| bad("mode must be replace, add, subtract or scale")),
    }
}

fn dq_run(s: &mut Session, mi: usize, label: &str, op: Op) -> Result<Value, CommandError> {
    change(s, mi, label, |doc| frg_weights::blend::edit(doc, mi, op).map(|(n, w)| json!({"changed": n, "warnings": w})))
}

fn dq_paint_schema() -> Value {
    mesh_schema(
        json!({
            "indices": {"type": "array", "description": "Vertex indices the stroke touched."},
            "falloff": {"type": "array", "description": "One 0..1 strength per index."},
            "value": {"type": "number", "description": "0 is linear blend, 1 is dual quaternion."},
            "mode": {"type": "string", "enum": ["replace", "add", "subtract", "scale"]}
        }),
        &["indices", "value"],
    )
}

fn dq_paint(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let indices = vertex_list(a, "indices")?.ok_or_else(|| bad("indices must be an array of vertex indices"))?;
    let fall = falloff(a)?;
    if !fall.is_empty() && fall.len() != indices.len() {
        return Err(bad("falloff must have one value per index"));
    }
    let value = num(a, "value", 0.0, 1.0, None)?;
    dq_run(s, mi, "Paint Blend Mask", Op::Paint { indices, falloff: fall, value, dab: dab_of(a)? })
}

fn dq_flood_schema() -> Value {
    mesh_schema(json!({"value": {"type": "number"}, "mode": {"type": "string", "enum": ["replace", "add", "subtract", "scale"]}}), &["value"])
}

fn dq_flood(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let value = num(a, "value", 0.0, 1.0, None)?;
    dq_run(s, mi, "Flood Blend Mask", Op::Flood { value, dab: dab_of(a)? })
}

fn dq_smooth_schema() -> Value {
    mesh_schema(json!({"iterations": {"type": "integer", "description": "1..50"}, "strength": {"type": "number", "description": "0..1"}}), &["iterations", "strength"])
}

fn dq_smooth(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let iterations = num(a, "iterations", 1.0, 50.0, None)? as usize;
    let strength = num(a, "strength", 0.0, 1.0, None)?;
    dq_run(s, mi, "Smooth Blend Mask", Op::Smooth { iterations, strength })
}

fn dq_gradient_schema() -> Value {
    mesh_schema(
        json!({
            "from": {"type": "array", "description": "Start point, 3 numbers."},
            "to": {"type": "array", "description": "End point, 3 numbers."},
            "value_from": {"type": "number"},
            "value_to": {"type": "number"}
        }),
        &["from", "to", "value_from", "value_to"],
    )
}

fn dq_gradient(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    let (from, to) = (point(a, "from", false)?, point(a, "to", false)?);
    let (value_from, value_to) = (num(a, "value_from", 0.0, 1.0, None)?, num(a, "value_to", 0.0, 1.0, None)?);
    dq_run(s, mi, "Blend Mask Gradient", Op::Gradient { from, to, value_from, value_to })
}

fn dq_clear(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mi = skinned_mesh(s, a)?;
    dq_run(s, mi, "Clear Blend Mask", Op::Clear)
}

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command { id: "layers.list", mcp: "layers_list", group: Group::Skin, label: "List Weight Layers", description: "The paint layers of each skinned mesh: name, enabled, opacity, mode, locked joints, whether a mask or a blend channel exists, how many vertices the layer covers, and which layer weights commands edit. Read only.", keys: &[], hints: READ, schema: list_schema, run: list },
        Command { id: "layers.create", mcp: "layers_create", group: Group::Skin, label: "Add Weight Layer", description: "Add an empty paint layer over the base weights. Every weights command then edits the selected layer; the composite is written to the mesh skin. One undo step.", keys: &[], hints: WRITE, schema: create_schema, run: create },
        Command { id: "layers.set", mcp: "layers_set", group: Group::Skin, label: "Change Weight Layer", description: "Rename a layer, switch it on or off, set its opacity, or lock joints on it.", keys: &[], hints: WRITE, schema: set_schema, run: set },
        Command { id: "layers.select", mcp: "layers_select", group: Group::Skin, label: "Select Weight Layer", description: "Choose the layer that weights commands edit; -1 is the base.", keys: &[], hints: WRITE, schema: select_schema, run: select },
        Command { id: "layers.reorder", mcp: "layers_reorder", group: Group::Skin, label: "Reorder Weight Layers", description: "Move a layer to a new place in the stack.", keys: &[], hints: WRITE, schema: reorder_schema, run: reorder },
        Command { id: "layers.duplicate", mcp: "layers_duplicate", group: Group::Skin, label: "Duplicate Weight Layer", description: "Copy a layer, with its weights, mask and blend channel, just above it.", keys: &[], hints: WRITE, schema: layer_only_schema, run: duplicate },
        Command { id: "layers.delete", mcp: "layers_delete", group: Group::Skin, label: "Delete Weight Layer", description: "Remove a layer; the composite is computed again without it.", keys: &[], hints: WRITE, schema: layer_only_schema, run: delete },
        Command { id: "layers.mask", mcp: "layers_mask", group: Group::Skin, label: "Paint Layer Mask", description: "Paint, flood, invert, clear or set from a selection the per-vertex mask that multiplies a layer. A new layer has no mask, which counts as 1 everywhere.", keys: &[], hints: WRITE, schema: mask_schema, run: mask },
        Command { id: "layers.signed", mcp: "layers_signed", group: Group::Skin, label: "Set Signed Layer Weights", description: "Write a signed weight from -1 to 1 for one joint at some vertices of an add layer. Negative values take weight away from that joint on the row below. One undo step.", keys: &[], hints: WRITE, schema: signed_schema, run: signed },
        Command { id: "layers.convert_mask", mcp: "layers_convert_mask", group: Group::Skin, label: "Convert Layer Mask", description: "Multiply the layer weights by the mask and remove the mask; the composite does not change.", keys: &[], hints: WRITE, schema: layer_only_schema, run: convert_mask },
        Command { id: "layers.merge_down", mcp: "layers_merge_down", group: Group::Skin, label: "Merge Layer Down", description: "Merge a layer into the one below it, or into the base for layer 0, without changing the composite.", keys: &[], hints: WRITE, schema: layer_only_schema, run: merge_down },
        Command { id: "layers.flatten", mcp: "layers_flatten", group: Group::Skin, label: "Flatten Weight Layers", description: "Write the composite into the base weights and remove the layers (or keep them switched off).", keys: &[], hints: WRITE, schema: flatten_schema, run: flatten },
        Command { id: "layers.get", mcp: "layers_get", group: Group::Skin, label: "Get Layer Mask", description: "The per-vertex mask of a layer with its opacity and mode, as base64 little endian f32 (1 where there is no mask). Read only.", keys: &[], hints: READ, schema: get_schema, run: get },
        Command { id: "layers.evaluate", mcp: "layers_evaluate", group: Group::Skin, label: "Check Weight Layers", description: "Row sum error, negative weights, empty rows and the blend mask range of the composite. Read only.", keys: &[], hints: READ, schema: evaluate_schema, run: evaluate },
        Command { id: "dq.get", mcp: "dq_get", group: Group::Skin, label: "Get Blend Mask", description: "The per-vertex mask that mixes linear blend (0) and dual quaternion (1) skinning, as base64 little endian f32. Read only.", keys: &[], hints: READ, schema: dq_get_schema, run: dq_get },
        Command { id: "dq.paint", mcp: "dq_paint", group: Group::Skin, label: "Paint Blend Mask", description: "Paint the blend mask on the selected layer, or on the base when no layer is selected. 0 is linear blend, 1 is dual quaternion.", keys: &[], hints: WRITE, schema: dq_paint_schema, run: dq_paint },
        Command { id: "dq.flood", mcp: "dq_flood", group: Group::Skin, label: "Flood Blend Mask", description: "Set or change the blend mask on every vertex.", keys: &[], hints: WRITE, schema: dq_flood_schema, run: dq_flood },
        Command { id: "dq.smooth", mcp: "dq_smooth", group: Group::Skin, label: "Smooth Blend Mask", description: "Smooth the blend mask over the mesh neighbours.", keys: &[], hints: WRITE, schema: dq_smooth_schema, run: dq_smooth },
        Command { id: "dq.gradient", mcp: "dq_gradient", group: Group::Skin, label: "Blend Mask Gradient", description: "Fill the blend mask with a linear gradient between two points in object space.", keys: &[], hints: WRITE, schema: dq_gradient_schema, run: dq_gradient },
        Command { id: "dq.clear", mcp: "dq_clear", group: Group::Skin, label: "Clear Blend Mask", description: "Remove the blend mask of the selected layer or of the base.", keys: &[], hints: WRITE, schema: dq_clear_schema, run: dq_clear },
    ]
}

fn dq_clear_schema() -> Value {
    mesh_schema(json!({}), &[])
}
