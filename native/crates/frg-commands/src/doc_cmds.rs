use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ, WRITE};

pub(crate) fn summary_of(s: &Session) -> Value {
    let doc = &s.doc;
    let meshes: Vec<Value> = doc
        .meshes
        .iter()
        .map(|m| json!({"name": m.name, "vertices": m.vertex_count(), "triangles": m.triangle_count(), "skinned": m.skinned(), "morphs": m.morphs.len(), "influences": m.influences()}))
        .collect();
    let skeleton = doc.skeleton.as_ref().map(|sk| {
        let world = doc.world_matrices();
        let extras = frg_rig::joint_extras(doc);
        let joints: Vec<Value> = sk
            .joints
            .iter()
            .enumerate()
            .map(|(i, j)| {
                let local = doc.nodes.get(j.node).map(|n| n.local_matrix().to_cols_array()).unwrap_or(frg_core::IDENTITY);
                let up = world.get(j.node).map(|m| m.to_cols_array()).unwrap_or(frg_core::IDENTITY);
                let extra = extras.get(i);
                json!({"index": i, "name": j.name, "parent": j.parent, "local": local, "world": up, "roll": extra.map_or(0.0, |e| e.roll), "length": extra.map_or(0.0, |e| e.length)})
            })
            .collect();
        json!({"joints": joints})
    });
    let bounds = doc.bounds().map(|b| json!({"min": b.min, "max": b.max}));
    json!({
        "name": doc.name,
        "path": doc.path,
        "source_format": doc.source_format,
        "dirty": doc.dirty,
        "units": doc.units.name,
        "unit_scale": doc.units.metres_per_unit,
        "units_source": doc.units.source,
        "up": "y",
        "bounds": bounds,
        "meshes": meshes,
        "skeleton": skeleton,
        "warnings": doc.warnings,
        "rig": doc.rig.state(),
        "skin_locks": doc.skin_locks,
        "clips": doc.clips.len(),
    })
}

fn summary(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(summary_of(s))
}

fn units_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "unit": {"type": "string", "enum": ["m", "cm", "mm", "in", "ft"], "description": "Set the unit one model unit means."},
            "metres_per_unit": {"type": "number", "description": "Set the length of one model unit in metres, above 0 and at most 1000. Not together with unit."},
            "detect": {"type": "boolean", "description": "true sets the unit again from the size of the model."}
        },
        "additionalProperties": false
    })
}

fn units_report(s: &Session) -> Value {
    let extent = s.doc.extent();
    let found = frg_core::Units::detect(extent);
    let mut out = s.doc.units.state();
    out["detected"] = json!({"name": found.name, "metres_per_unit": found.metres_per_unit});
    out["extent"] = json!(extent);
    out["extent_m"] = json!(extent * s.doc.units.metres_per_unit);
    out
}

fn units(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let unit = a.get("unit");
    let scale = a.get("metres_per_unit");
    let detect = a.get("detect");
    if unit.is_some() && scale.is_some() {
        return Err(CommandError::new("bad_args", "give either unit or metres_per_unit, not both"));
    }
    let mut next = None;
    if let Some(u) = unit {
        let name = u.as_str().unwrap_or("");
        next = Some(frg_core::Units::named(name, "user").ok_or_else(|| CommandError::new("bad_args", format!("unit must be m, cm, mm, in or ft, not {u}")))?);
    }
    if let Some(v) = scale {
        let f = v.as_f64().filter(|f| f.is_finite() && *f > 0.0 && *f <= 1000.0).ok_or_else(|| CommandError::new("bad_args", "metres_per_unit must be a number above 0 and at most 1000"))?;
        next = Some(frg_core::Units::custom(f as f32, "user"));
    }
    if let Some(d) = detect {
        match d.as_bool() {
            Some(true) if next.is_none() => next = Some(frg_core::Units::detect(s.doc.extent())),
            Some(true) => return Err(CommandError::new("bad_args", "detect cannot be combined with unit or metres_per_unit")),
            Some(false) => {}
            None => return Err(CommandError::new("bad_args", "detect must be true or false")),
        }
    }
    if let Some(u) = next {
        if s.doc.is_empty() {
            return Err(CommandError::new("empty", "there is no model to set units on"));
        }
        if u != s.doc.units {
            let mut doc = s.doc.clone();
            doc.units = u;
            doc.dirty = true;
            s.replace("Set Units", doc);
        }
    }
    Ok(units_report(s))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "doc.summary",
            mcp: "doc_summary",
            group: Group::Doc,
            label: "Document Summary",
            description: "Name, path, source format, dirty flag, units, bounds, meshes (vertices, triangles, skin, morphs, influences), the skeleton joints with local and world matrices, and import warnings.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: summary,
        },
        Command {
            id: "doc.units",
            mcp: "doc_units",
            group: Group::Doc,
            label: "Document Units",
            description: "Read or set the length unit of the document (what one model unit means in metres). Import sets it from the file or from the model size and the project keeps it; every report that prints lengths uses it. Arguments unit (m, cm, mm, in, ft), metres_per_unit or detect true change it (undoable); with none the current unit, its source and what detection says are returned.",
            keys: &[],
            hints: WRITE,
            schema: units_schema,
            run: units,
        },
    ]
}
