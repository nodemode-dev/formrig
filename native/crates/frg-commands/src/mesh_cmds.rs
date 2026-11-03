use frg_analyze::{Component, Issue, Problem, Report};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{args, no_args, Command, CommandError, Group, Session, READ, WRITE};

fn fix_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "fix": {"type": "string", "enum": ["facing", "origin", "scale", "up", "merge", "degenerate"], "description": "facing turns the model to +z, origin puts the feet centre at the world origin, scale converts to metres, up rotates Z up to Y up, merge welds duplicate vertices, degenerate drops zero area triangles."},
            "value": {"type": ["number", "string"], "description": "scale only: a factor (0.01) or a unit (m, cm, mm, in). Omitted, the unit hint from mesh.check is used."}
        },
        "required": ["fix"],
        "additionalProperties": false
    })
}

fn component_json(c: &Component) -> Value {
    json!({
        "index": c.index,
        "mesh": c.mesh,
        "vertices": c.vertices,
        "triangles": c.triangles,
        "bounds": {"min": c.min, "max": c.max},
        "closed": c.closed,
        "kind": c.kind.as_str(),
    })
}

fn issue_json(i: &Issue) -> Value {
    json!({"code": i.code, "message": i.message, "fix": i.fix})
}

fn report_json(r: &Report) -> Value {
    json!({
        "components": r.components.iter().map(component_json).collect::<Vec<Value>>(),
        "open_edges": r.open_edges,
        "non_manifold_edges": r.non_manifold_edges,
        "degenerate": r.degenerate,
        "duplicate_vertices": r.duplicate_vertices,
        "height_m": r.height_m,
        "unit_hint": r.unit_hint,
        "facing": r.facing.as_str(),
        "up": r.up.as_str(),
        "origin_offset": r.origin_offset,
        "symmetry": {"axis": r.symmetry.axis, "error": r.symmetry.error},
        "pose": r.pose,
        "arm_angle_deg": r.arm_angle_deg,
        "issues": r.issues.iter().map(issue_json).collect::<Vec<Value>>(),
    })
}

fn check(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(report_json(&frg_analyze::check(&s.doc)))
}

fn scale_factor(a: &Value) -> Result<Option<f32>, CommandError> {
    let bad = || CommandError::new("bad_args", "value must be a positive factor or one of m, cm, mm, in");
    match a.get("value") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_f64().map(|x| Some(x as f32)).ok_or_else(bad),
        Some(Value::String(t)) => {
            let t = t.trim();
            if let Some(f) = frg_analyze::unit_factor(&t.to_lowercase()) {
                return Ok(Some(f));
            }
            t.parse::<f32>().map(Some).map_err(|_| bad())
        }
        Some(_) => Err(bad()),
    }
}

fn fix(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let which = args::string(a, "fix")?;
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is no model to fix"));
    }
    let (label, outcome): (&str, Result<_, Problem>) = match which {
        "facing" => ("Fix Facing", frg_analyze::fix_facing(&s.doc)),
        "origin" => ("Fix Origin", frg_analyze::fix_origin(&s.doc)),
        "scale" => ("Fix Scale", frg_analyze::fix_scale(&s.doc, scale_factor(a)?)),
        "up" => ("Fix Up Axis", frg_analyze::fix_up(&s.doc)),
        "merge" => ("Merge Vertices", frg_analyze::fix_merge(&s.doc)),
        _ => ("Remove Degenerate Triangles", frg_analyze::fix_degenerate(&s.doc)),
    };
    let mut next = outcome.map_err(|p| CommandError::new(p.code, p.message))?;
    next.dirty = true;
    if which == "scale" {
        let (was, now) = (s.doc.extent(), next.extent());
        if was > 1e-9 && now > 1e-9 {
            next.units = frg_core::Units::custom(s.doc.units.metres_per_unit * was / now, "user");
        }
    }
    s.replace(label, next);
    Ok(summary_of(s))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "mesh.check",
            mcp: "mesh_check",
            group: Group::Doc,
            label: "Check Mesh",
            description: "Read only report on the loaded mesh: welded components with a kind guess, open, non-manifold and degenerate counts, height and unit hint, up axis, facing, origin offset, symmetry plane error, T or A pose with arm angle, and an issue list where each issue names the mesh.fix that repairs it.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: check,
        },
        Command {
            id: "mesh.fix",
            mcp: "mesh_fix",
            group: Group::Doc,
            label: "Fix Mesh",
            description: "Apply one repair from mesh.check: facing, origin, scale, up, merge or degenerate. Undoable. Returns the document summary.",
            keys: &[],
            hints: WRITE,
            schema: fix_schema,
            run: fix,
        },
    ]
}
