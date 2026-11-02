use frg_core::Document;
use frg_morph::{Brush, Change, Fail, Falloff, Mode};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, Command, CommandError, Group, Session, DESTROY, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn conv(f: Fail) -> CommandError {
    CommandError::new(f.code, f.message)
}

fn uint(a: &Value, key: &str) -> Result<usize, CommandError> {
    a.get(key).and_then(Value::as_u64).map(|x| x as usize).ok_or_else(|| bad(format!("{key} must be a non-negative integer")))
}

fn opt_uint(a: &Value, key: &str) -> Result<Option<usize>, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => uint(a, key).map(Some),
    }
}

fn num(a: &Value, key: &str, lo: f64, hi: f64, fallback: Option<f64>) -> Result<f32, CommandError> {
    let x = match a.get(key) {
        Some(v) => v.as_f64().ok_or_else(|| bad(format!("{key} must be a number")))?,
        None => fallback.ok_or_else(|| bad(format!("{key} is required")))?,
    };
    if !x.is_finite() || x < lo || x > hi {
        return Err(bad(format!("{key} must be between {lo} and {hi}")));
    }
    Ok(x as f32)
}

fn flag(a: &Value, key: &str) -> bool {
    a.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn need_doc(s: &Session) -> Result<(), CommandError> {
    if s.doc.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    Ok(())
}

fn run(s: &mut Session, label: &str, f: impl FnOnce(&mut Document) -> Result<(Value, bool), Fail>) -> Result<Value, CommandError> {
    need_doc(s)?;
    let mut doc = s.doc.clone();
    let (shown, changed) = f(&mut doc).map_err(conv)?;
    if changed {
        doc.dirty = true;
        s.replace(label, doc);
    }
    let mut out = summary_of(s);
    out["morph"] = shown;
    Ok(out)
}

fn change_json(c: &Change) -> Value {
    json!({"changed": c.changed, "max_change": c.max_change})
}

fn target_props() -> Value {
    json!({
        "mesh": {"type": "integer", "description": "Engine mesh index in document order."},
        "name": {"type": "string", "description": "Morph target name."}
    })
}

fn region_text() -> &'static str {
    "Optional area of effect on the rest mesh: {center:[x,y,z], radius, soft?:0..1} sphere, {min:[x,y,z], max:[x,y,z]} box, {side:\"left\"|\"right\"} (left is +X), or {vertices:[index]}. Omitted means the whole mesh."
}

fn list_schema() -> Value {
    json!({"type": "object", "properties": {"mesh": {"type": "integer", "description": "Only this engine mesh."}}, "required": [], "additionalProperties": false})
}

fn list(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_doc(s)?;
    let meshes = frg_morph::list(&s.doc, opt_uint(a, "mesh")?).map_err(conv)?;
    let out: Vec<Value> = meshes
        .iter()
        .map(|m| {
            let morphs: Vec<Value> = m.morphs.iter().map(|x| json!({"name": x.name, "index": x.index, "weight": x.weight, "max_delta": x.max_delta, "moved": x.moved, "edited": x.edited})).collect();
            json!({"mesh": m.mesh, "name": m.name, "vertices": m.vertices, "morphs": morphs})
        })
        .collect();
    Ok(json!({"meshes": out}))
}

fn scale_schema() -> Value {
    let mut props = target_props();
    props["factor"] = json!({"type": "number", "description": "Multiplier for the deltas; 1 changes nothing, 0 removes them, negative inverts."});
    props["region"] = json!({"type": "object", "description": region_text()});
    json!({"type": "object", "properties": props, "required": ["mesh", "name", "factor"], "additionalProperties": false})
}

fn scale(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (uint(a, "mesh")?, args::string(a, "name")?.to_string());
    let factor = num(a, "factor", -100.0, 100.0, None)?;
    let region = a.get("region").cloned();
    run(s, "Morph Scale", |doc| {
        let c = frg_morph::scale(doc, mesh, &name, factor, region.as_ref())?;
        Ok((change_json(&c), c.changed > 0))
    })
}

fn mirror_schema() -> Value {
    let mut props = target_props();
    props["from"] = json!({"type": "string", "enum": ["left", "right"], "description": "The side the source morph is on. Left is +X (the character's own left when it faces +Z)."});
    props["to"] = json!({"type": "string", "description": "Name of the mirrored morph. Derived from the source name when it carries Left, Right, _L, _R, .L or .R."});
    props["plane"] = json!({"type": "number", "description": "X of the symmetry plane in mesh space. Estimated from the vertices when omitted."});
    props["side_only"] = json!({"type": "boolean", "description": "Mirror only the deltas on the from side, so spill across the centre line is dropped."});
    props["replace"] = json!({"type": "boolean", "description": "Overwrite an existing morph named to."});
    json!({"type": "object", "properties": props, "required": ["mesh", "name", "from"], "additionalProperties": false})
}

fn mirror(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (uint(a, "mesh")?, args::string(a, "name")?.to_string());
    let left = match args::string(a, "from")? {
        "left" => true,
        "right" => false,
        _ => return Err(bad("from must be left or right")),
    };
    let to = a.get("to").and_then(Value::as_str).map(str::to_string);
    let plane = match a.get("plane") {
        None | Some(Value::Null) => None,
        Some(_) => Some(num(a, "plane", -1.0e6, 1.0e6, None)?),
    };
    let (side_only, replace) = (flag(a, "side_only"), flag(a, "replace"));
    run(s, "Morph Mirror", |doc| {
        let spec = frg_morph::MirrorSpec { from_left: left, to, plane, side_only, replace };
        let m = frg_morph::mirror(doc, mesh, &name, &spec)?;
        Ok((
            json!({"to": m.to, "plane": m.plane, "spatial": m.spatial, "topological": m.topological, "on_plane": m.on_plane, "unmatched": m.unmatched, "symmetry_error": m.symmetry_error, "moved": m.moved, "max_delta": m.max_delta}),
            true,
        ))
    })
}

fn smooth_schema() -> Value {
    let mut props = target_props();
    props["iterations"] = json!({"type": "integer", "description": "Laplacian passes over the deltas, 1 to 200."});
    props["region"] = json!({"type": "object", "description": region_text()});
    json!({"type": "object", "properties": props, "required": ["mesh", "name", "iterations"], "additionalProperties": false})
}

fn smooth(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (uint(a, "mesh")?, args::string(a, "name")?.to_string());
    let iterations = uint(a, "iterations")?;
    let region = a.get("region").cloned();
    run(s, "Morph Smooth", |doc| {
        let c = frg_morph::smooth(doc, mesh, &name, iterations, region.as_ref())?;
        Ok((change_json(&c), c.changed > 0))
    })
}

fn stroke_schema() -> Value {
    let mut props = target_props();
    props["mode"] = json!({"type": "string", "enum": ["grab", "push", "smooth", "erase", "inflate"], "description": "grab drags the deltas under the first point to the last point; push moves along the average normal; inflate along each vertex normal; smooth blends the deltas with their neighbours; erase pulls them toward zero."});
    props["points"] = json!({"type": "array", "description": "Stroke samples [[x, y, z]] in world space, in metres. Grab uses the first and last; the others are resampled at a quarter of the radius."});
    props["radius"] = json!({"type": "number", "description": "Brush radius in world metres."});
    props["strength"] = json!({"type": "number", "description": "0 to 1 (negative to 1 for push and inflate, which then dig). Push and inflate move 0.05 radius per dab at full strength."});
    props["falloff"] = json!({"description": "smooth (default), linear, sharp, constant, or a number 0..1 that is the share of the radius at full strength."});
    props["mirror"] = json!({"type": "boolean", "description": "Apply the mirrored stroke about the symmetry plane as well."});
    props["plane"] = json!({"type": "number", "description": "X of the symmetry plane in mesh space for mirror."});
    props["at_weight"] = json!({"type": "number", "description": "Weight at which the surface under the brush is shown, default 1."});
    json!({"type": "object", "properties": props, "required": ["mesh", "name", "mode", "points", "radius"], "additionalProperties": false})
}

fn falloff_of(a: &Value) -> Result<Falloff, CommandError> {
    match a.get("falloff") {
        None | Some(Value::Null) => Ok(Falloff::Smooth),
        Some(Value::String(t)) => match t.as_str() {
            "smooth" => Ok(Falloff::Smooth),
            "linear" => Ok(Falloff::Linear),
            "sharp" => Ok(Falloff::Sharp),
            "constant" => Ok(Falloff::Constant),
            _ => Err(bad("falloff must be smooth, linear, sharp, constant or a number")),
        },
        Some(v) => {
            let h = v.as_f64().filter(|h| h.is_finite() && (0.0..=1.0).contains(h)).ok_or_else(|| bad("falloff must be smooth, linear, sharp, constant or a number between 0 and 1"))?;
            Ok(if h >= 1.0 { Falloff::Constant } else { Falloff::Hard(h as f32) })
        }
    }
}

fn points_of(a: &Value) -> Result<Vec<[f32; 3]>, CommandError> {
    let list = a.get("points").and_then(Value::as_array).ok_or_else(|| bad("points must be an array of [x, y, z]"))?;
    list.iter()
        .map(|p| {
            let c = p.as_array().filter(|c| c.len() == 3).ok_or_else(|| bad("each point must be [x, y, z]"))?;
            let mut out = [0.0f32; 3];
            for (i, x) in c.iter().enumerate() {
                out[i] = x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| bad("point coordinates must be numbers"))? as f32;
            }
            Ok(out)
        })
        .collect()
}

fn stroke(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (uint(a, "mesh")?, args::string(a, "name")?.to_string());
    let mode = Mode::parse(args::string(a, "mode")?).ok_or_else(|| bad("mode must be grab, push, smooth, erase or inflate"))?;
    let plane = match a.get("plane") {
        None | Some(Value::Null) => None,
        Some(_) => Some(num(a, "plane", -1.0e6, 1.0e6, None)?),
    };
    let brush = Brush {
        mode,
        points: points_of(a)?,
        radius: num(a, "radius", 1e-6, 100.0, None)?,
        strength: num(a, "strength", -1.0, 1.0, Some(1.0))?,
        falloff: falloff_of(a)?,
        mirror: flag(a, "mirror"),
        plane,
        at_weight: num(a, "at_weight", 0.05, 2.0, Some(1.0))?,
    };
    run(s, "Morph Stroke", |doc| {
        let c = frg_morph::stroke(doc, mesh, &name, &brush)?;
        Ok((change_json(&c), c.changed > 0))
    })
}

fn reset_schema() -> Value {
    json!({"type": "object", "properties": target_props(), "required": ["mesh", "name"], "additionalProperties": false})
}

fn reset(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (uint(a, "mesh")?, args::string(a, "name")?.to_string());
    run(s, "Morph Reset", |doc| {
        let c = frg_morph::reset(doc, mesh, &name)?;
        Ok((change_json(&c), true))
    })
}

fn optional_mesh_props() -> Value {
    json!({
        "mesh": {"type": "integer", "description": "Engine mesh index. With it the command acts on that mesh and the meshes sharing its node, so glTF primitives keep equal target counts; without it, on every mesh that has the morph."},
        "name": {"type": "string", "description": "Morph target name."}
    })
}

fn rename_schema() -> Value {
    let mut props = optional_mesh_props();
    props["to"] = json!({"type": "string", "description": "The new name."});
    props["replace"] = json!({"type": "boolean", "description": "Overwrite an existing morph with the new name."});
    json!({"type": "object", "properties": props, "required": ["name", "to"], "additionalProperties": false})
}

fn rename(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name, to) = (opt_uint(a, "mesh")?, args::string(a, "name")?.to_string(), args::string(a, "to")?.to_string());
    let replace = flag(a, "replace");
    run(s, "Morph Rename", |doc| {
        let r = frg_morph::rename(doc, mesh, &name, &to, replace)?;
        Ok((json!({"meshes": r.meshes, "dropped_drivers": r.drivers}), true))
    })
}

fn remove_schema() -> Value {
    json!({"type": "object", "properties": optional_mesh_props(), "required": ["name"], "additionalProperties": false})
}

fn remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name) = (opt_uint(a, "mesh")?, args::string(a, "name")?.to_string());
    run(s, "Morph Remove", |doc| {
        let r = frg_morph::remove(doc, mesh, &name)?;
        Ok((json!({"meshes": r.meshes, "dropped_drivers": r.drivers}), true))
    })
}

fn duplicate_schema() -> Value {
    let mut props = optional_mesh_props();
    props["to"] = json!({"type": "string", "description": "Name of the copy."});
    props["replace"] = json!({"type": "boolean", "description": "Overwrite an existing morph named to."});
    json!({"type": "object", "properties": props, "required": ["name", "to"], "additionalProperties": false})
}

fn duplicate(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (mesh, name, to) = (opt_uint(a, "mesh")?, args::string(a, "name")?.to_string(), args::string(a, "to")?.to_string());
    let replace = flag(a, "replace");
    run(s, "Morph Duplicate", |doc| {
        let r = frg_morph::duplicate(doc, mesh, &name, &to, replace)?;
        Ok((json!({"meshes": r.meshes}), true))
    })
}

fn from_expression_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "expression": {"type": "string", "description": "Name of an entry of the document's expressions."},
            "name": {"type": "string", "description": "Name of the new morph."},
            "replace": {"type": "boolean", "description": "Overwrite an existing morph with this name."}
        },
        "required": ["expression", "name"],
        "additionalProperties": false
    })
}

fn from_expression(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let (expression, name) = (args::string(a, "expression")?.to_string(), args::string(a, "name")?.to_string());
    let replace = flag(a, "replace");
    run(s, "Morph From Expression", |doc| {
        let r = frg_morph::from_expression(doc, &expression, &name, replace)?;
        Ok((json!({"meshes": r.meshes, "missing": r.missing, "joints_skipped": r.joints_skipped, "max_delta": r.max_delta}), true))
    })
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command { id: "morph.list", mcp: "morph_list", group: Group::Face, label: "List Morphs", description: "Every mesh's morph targets with index, weight, largest delta in metres, number of moved vertices and whether the shape was edited since it was generated.", keys: &[], hints: READ, schema: list_schema, run: list },
        Command { id: "morph.scale", mcp: "morph_scale", group: Group::Face, label: "Scale Morph", description: "Multiply a morph's deltas by a factor, over the whole mesh or inside a region. One undo step.", keys: &[], hints: WRITE, schema: scale_schema, run: scale },
        Command { id: "morph.mirror", mcp: "morph_mirror", group: Group::Face, label: "Mirror Morph", description: "Make the mirror image of a morph across the symmetry plane (X) as a new morph, for example mouthSmileRight from mouthSmileLeft. Vertices are paired by position and, where the mesh is not exactly symmetric, by walking the topology outward from the paired ones. Reports pairs, unmatched vertices and the symmetry error.", keys: &[], hints: WRITE, schema: mirror_schema, run: mirror },
        Command { id: "morph.smooth", mcp: "morph_smooth", group: Group::Face, label: "Smooth Morph", description: "Relax a morph's deltas over the mesh graph (seams stay together), over the whole mesh or inside a region. One undo step.", keys: &[], hints: WRITE, schema: smooth_schema, run: smooth },
        Command { id: "morph.stroke", mcp: "morph_stroke", group: Group::Face, label: "Morph Stroke", description: "Sculpt a morph with one brush stroke: grab, push, smooth, erase or inflate, with a falloff measured in world metres. One undo step per call; send it on pointer release.", keys: &[], hints: WRITE, schema: stroke_schema, run: stroke },
        Command { id: "morph.reset", mcp: "morph_reset", group: Group::Face, label: "Reset Morph", description: "Restore a morph to its deltas as they were before its first edit (sparse backup in ext morph_edit).", keys: &[], hints: WRITE, schema: reset_schema, run: reset },
        Command { id: "morph.rename", mcp: "morph_rename", group: Group::Face, label: "Rename Morph", description: "Rename a morph, keeping drivers, correctives, expressions and the edit backup pointing at it.", keys: &[], hints: WRITE, schema: rename_schema, run: rename },
        Command { id: "morph.remove", mcp: "morph_remove", group: Group::Face, label: "Remove Morph", description: "Delete a morph with its clip weight columns, drivers, corrective records, expression entries and edit backup.", keys: &[], hints: DESTROY, schema: remove_schema, run: remove },
        Command { id: "morph.duplicate", mcp: "morph_duplicate", group: Group::Face, label: "Duplicate Morph", description: "Copy a morph under a new name at weight 0.", keys: &[], hints: WRITE, schema: duplicate_schema, run: duplicate },
        Command { id: "morph.from_expression", mcp: "morph_from_expression", group: Group::Face, label: "Morph From Expression", description: "Bake an expression's morph weights into one new morph per mesh. Joint offsets of the expression are not baked.", keys: &[], hints: WRITE, schema: from_expression_schema, run: from_expression },
    ]
}
