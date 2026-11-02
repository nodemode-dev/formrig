use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ};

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
        "units": "m",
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

pub(crate) fn commands() -> Vec<Command> {
    vec![Command {
        id: "doc.summary",
        mcp: "doc_summary",
        group: Group::Doc,
        label: "Document Summary",
        description: "Name, path, source format, dirty flag, bounds, meshes (vertices, triangles, skin, morphs, influences), the skeleton joints with local and world matrices, and import warnings.",
        keys: &[],
        hints: READ,
        schema: no_args,
        run: summary,
    }]
}
