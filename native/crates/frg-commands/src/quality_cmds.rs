use serde_json::{json, Value};

use crate::{Command, CommandError, Group, Session, READ};

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "poses": {"type": "string", "enum": ["quick", "rom"], "description": "quick evaluates about sixteen poses, rom adds second axes, deeper bends and 180 degree twists. Default quick."},
            "targets": {"type": "array", "items": {"type": "string", "enum": ["unity", "unreal"]}, "description": "Engines whose influence caps (unity 4, unreal 8) the caps section checks. Default both."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn run(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is no model to score"));
    }
    let rom = a.get("poses").and_then(Value::as_str) == Some("rom");
    let targets = match a.get("targets").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => {
            let mut out = Vec::new();
            for t in list {
                match t.as_str() {
                    Some("unity") => out.push(("unity".to_string(), 4)),
                    Some("unreal") => out.push(("unreal".to_string(), 8)),
                    _ => return Err(CommandError::new("bad_args", "targets must be unity or unreal")),
                }
            }
            out
        }
        _ => frg_quality::default_targets(),
    };
    let report = frg_quality::report(&s.doc, &frg_quality::Options { rom, targets }).map_err(|m| CommandError::new("no_skin", m))?;
    Ok(report.json())
}

pub(crate) fn commands() -> Vec<Command> {
    vec![Command {
        id: "skin.report",
        mcp: "skin_report",
        group: Group::Skin,
        label: "Skin Quality Report",
        description: "Read only quality report on the skin weights: binding health, bleed between unrelated joints, range of motion deformation by linear blend skinning (volume, edge stretch, twist ring collapse), left and right symmetry, loss when capping to the Unity and Unreal influence limits, and rigid parts and cloth. Each section is pass, warn or fail with a value, a detail line and its worst vertices; the score runs 0 to 100. Thresholds are provisional.",
        keys: &[],
        hints: READ,
        schema,
        run,
    }]
}
