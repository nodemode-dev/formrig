use frg_skin::{Method, Mode, Options, Override};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{no_args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn need_skeleton(s: &Session) -> Result<(), CommandError> {
    if s.doc.meshes.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    if s.doc.skeleton.as_ref().is_none_or(|k| k.joints.is_empty()) {
        return Err(CommandError::new("no_skeleton", "build or import a skeleton first"));
    }
    Ok(())
}

fn parts(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    if s.doc.meshes.is_empty() {
        return Err(CommandError::new("no_mesh", "import a mesh first"));
    }
    let list = frg_skin::parts(&s.doc);
    let names: Vec<String> = s.doc.skeleton.as_ref().map(|k| k.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    let rows: Vec<Value> = list
        .iter()
        .map(|p| {
            json!({
                "component": p.component,
                "mesh": p.mesh,
                "mesh_index": p.mesh_index,
                "vertices": p.vertices,
                "kind": p.kind,
                "mode": p.mode.as_str(),
                "joint": p.joint,
                "joint_name": p.joint.and_then(|j| names.get(j).cloned()),
                "reason": p.reason,
            })
        })
        .collect();
    Ok(json!({"parts": rows}))
}

fn bind_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "method": {"type": "string", "enum": ["voxel", "closest", "hierarchy", "heat"], "description": "voxel is geodesic voxel binding through the solid (default), closest is distance to bone segments, hierarchy is closest with a preference for the parent bone, heat is bone heat diffusion on closed surfaces and falls back to voxel on open ones."},
            "max_influences": {"type": "integer", "enum": [4, 8], "description": "Influences kept per vertex, 4 or 8. Default 4."},
            "resolution": {"type": "integer", "description": "Voxels along the longest axis of the model, 64 to 512. Default 256."},
            "smooth": {"type": "integer", "description": "Weight smoothing iterations, 0 to 20. Default 2."},
            "prune": {"type": "number", "description": "Weights below this are dropped, 0 to 0.2. Default 0.01."},
            "parts": {
                "type": "array",
                "description": "Overrides for the suggestions of skin.parts.",
                "items": {
                    "type": "object",
                    "properties": {
                        "component": {"type": "integer"},
                        "mode": {"type": "string", "enum": ["body", "rigid", "cloth", "hair", "ignore"]},
                        "joint": {"type": "integer", "description": "Joint index for rigid and hair parts."}
                    },
                    "required": ["component", "mode"],
                    "additionalProperties": false
                }
            }
        },
        "required": [],
        "additionalProperties": false
    })
}

fn ranged(a: &Value, key: &str, lo: f64, hi: f64, fallback: f64) -> Result<f64, CommandError> {
    let x = match a.get(key) {
        None | Some(Value::Null) => return Ok(fallback),
        Some(v) => v.as_f64().ok_or_else(|| bad(format!("{key} must be a number")))?,
    };
    if !x.is_finite() || x < lo || x > hi {
        return Err(bad(format!("{key} must be between {lo} and {hi}")));
    }
    Ok(x)
}

fn options_of(a: &Value) -> Result<Options, CommandError> {
    let method = match a.get("method").and_then(Value::as_str) {
        None => Method::Voxel,
        Some(t) => Method::parse(t).ok_or_else(|| bad("method must be voxel, closest, hierarchy or heat"))?,
    };
    let max = ranged(a, "max_influences", 4.0, 8.0, 4.0)? as usize;
    if max != 4 && max != 8 {
        return Err(bad("max_influences must be 4 or 8"));
    }
    let mut parts = Vec::new();
    if let Some(list) = a.get("parts").and_then(Value::as_array) {
        for p in list {
            let component = p.get("component").and_then(Value::as_u64).ok_or_else(|| bad("a part needs a component index"))? as usize;
            let mode = p.get("mode").and_then(Value::as_str).and_then(Mode::parse).ok_or_else(|| bad("a part mode must be body, rigid, cloth, hair or ignore"))?;
            let joint = p.get("joint").and_then(Value::as_u64).map(|j| j as usize);
            parts.push(Override { component, mode, joint });
        }
    }
    Ok(Options {
        method,
        max_influences: max,
        resolution: ranged(a, "resolution", 64.0, 512.0, 256.0)? as usize,
        smooth: ranged(a, "smooth", 0.0, 20.0, 2.0)? as usize,
        prune: ranged(a, "prune", 0.0, 0.2, 0.01)? as f32,
        parts,
        tune: None,
    })
}

fn bind(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    need_skeleton(s)?;
    let options = options_of(a)?;
    let mut doc = s.doc.clone();
    let report = frg_skin::bind(&mut doc, &options).map_err(|e| CommandError::new("bind_failed", e))?;
    doc.dirty = true;
    s.replace("Bind skin", doc);
    let per_part: Vec<Value> = report
        .per_part
        .iter()
        .map(|r| json!({"component": r.component, "mode": r.mode.as_str(), "method": r.method, "vertices": r.vertices, "seconds": (r.seconds * 1000.0).round() / 1000.0, "note": r.note}))
        .collect();
    let mut out = summary_of(s);
    out["bind"] = json!({"method": report.method.as_str(), "seconds": (report.seconds * 1000.0).round() / 1000.0, "per_part": per_part, "warnings": report.warnings});
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "skin.parts",
            mcp: "skin_parts",
            group: Group::Skin,
            label: "Skin Parts",
            description: "Read only. Lists the welded components of every mesh with the suggested binding mode: body, rigid (eyes, teeth, tongue, props), cloth (garments over the body), hair or ignore, and the joint for rigid and hair parts. Component indices are the ones skin.bind overrides refer to.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: parts,
        },
        Command {
            id: "skin.bind",
            mcp: "skin_bind",
            group: Group::Skin,
            label: "Bind Skin",
            description: "Computes skin weights for the current skeleton, replacing any skin. Solves each welded component on its own: voxel (geodesic voxel binding), closest, hierarchy or heat for body parts, cloth transfer with inpainting for garments, rigid for eyes, teeth and props, a chain gradient for hair. Then smooths, prunes, caps to 4 or 8 influences and renormalises exactly. Undoable. Returns the document summary plus the bind report.",
            keys: &[],
            hints: WRITE,
            schema: bind_schema,
            run: bind,
        },
    ]
}
