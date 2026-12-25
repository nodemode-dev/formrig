use frg_helpers::{Options, Tune};
use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{follow, no_args, Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn add_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "protect_rom": {"type": "boolean", "description": "Default true. Leave out helper kinds that would lower the range of motion score."},
            "twist": {
                "type": "object",
                "description": "Twist joints inserted along each segment: upper_arm 0 to 3, forearm 0 to 3, thigh 0 to 3, shin 0 to 2. Defaults 2, 2, 2, 1.",
                "properties": {
                    "upper_arm": {"type": "integer"},
                    "forearm": {"type": "integer"},
                    "thigh": {"type": "integer"},
                    "shin": {"type": "integer"}
                },
                "additionalProperties": false
            },
            "volume": {
                "type": "object",
                "description": "Half rotation volume helpers at the hips, knees, elbows, shoulders and wrists. Defaults: hips and knees on.",
                "properties": {
                    "hips": {"type": "boolean"},
                    "knees": {"type": "boolean"},
                    "elbows": {"type": "boolean"},
                    "shoulders": {"type": "boolean"},
                    "wrists": {"type": "boolean"}
                },
                "additionalProperties": false
            },
            "tune": {
                "type": "object",
                "description": "Advanced: share of a blended vertex that moves to a volume helper (0 to 1), radius of the helper zone in bone lengths, gamma of the blend falloff, driver fraction of volume helpers, bias of the twist split along the bone.",
                "properties": {
                    "share": {"type": "number"},
                    "radius": {"type": "number"},
                    "gamma": {"type": "number"},
                    "fraction": {"type": "number"},
                    "bias": {"type": "number"},
                    "pure": {"type": "number"},
                    "pure_p": {"type": "number"},
                    "crotch": {"type": "number"},
                    "reach": {"type": "number"},
                    "pure_hip": {"type": "number"},
                    "pure_hip_p": {"type": "number"}
                },
                "additionalProperties": false
            }
        },
        "required": [],
        "additionalProperties": false
    })
}

fn number(o: &Value, key: &str, lo: f64, hi: f64) -> Result<Option<f64>, CommandError> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let x = v.as_f64().ok_or_else(|| bad(format!("{key} must be a number")))?;
            if !x.is_finite() || x < lo || x > hi {
                return Err(bad(format!("{key} must be between {lo} and {hi}")));
            }
            Ok(Some(x))
        }
    }
}

fn options_of(a: &Value) -> Result<Options, CommandError> {
    let mut o = Options::default();
    if let Some(t) = a.get("twist") {
        for (i, (key, hi)) in [("upper_arm", 3.0), ("forearm", 3.0), ("thigh", 3.0), ("shin", 2.0)].into_iter().enumerate() {
            if let Some(x) = number(t, key, 0.0, hi)? {
                o.twist[i] = x as usize;
            }
        }
    }
    if let Some(v) = a.get("volume") {
        for (i, key) in ["hips", "knees", "elbows", "shoulders", "wrists"].into_iter().enumerate() {
            match v.get(key) {
                None | Some(Value::Null) => {}
                Some(b) => o.volume[i] = b.as_bool().ok_or_else(|| bad(format!("{key} must be true or false")))?,
            }
        }
    }
    if let Some(t) = a.get("tune") {
        let mut tune = Tune::default();
        if let Some(x) = number(t, "share", 0.0, 1.0)? {
            tune.share = x as f32;
        }
        if let Some(x) = number(t, "radius", 0.05, 4.0)? {
            tune.radius = x as f32;
        }
        if let Some(x) = number(t, "gamma", 0.1, 8.0)? {
            tune.gamma = x as f32;
        }
        if let Some(x) = number(t, "fraction", 0.0, 1.0)? {
            tune.fraction = x as f32;
        }
        if let Some(x) = number(t, "bias", -0.5, 0.5)? {
            tune.bias = x as f32;
        }
        if let Some(x) = number(t, "pure", 0.0, 1.0)? {
            tune.pure = x as f32;
        }
        if let Some(x) = number(t, "pure_p", 0.0, 1.0)? {
            tune.pure_p = x as f32;
        }
        if let Some(x) = number(t, "crotch", 0.0, 1.0)? {
            tune.crotch = x as f32;
        }
        if let Some(x) = number(t, "pure_hip", 0.0, 1.0)? {
            tune.pure_hip = x as f32;
        }
        if let Some(x) = number(t, "pure_hip_p", 0.0, 1.0)? {
            tune.pure_hip_p = x as f32;
        }
        if let Some(x) = number(t, "reach", 0.1, 3.0)? {
            tune.reach = x as f32;
        }
        o.tune = tune;
    }
    Ok(o)
}

fn rom_of(doc: &frg_core::Document) -> Option<(f64, f64)> {
    let report = frg_quality::report(doc, &frg_quality::Options { rom: true, targets: frg_quality::default_targets() }).ok()?.json();
    let section = report["sections"].as_array()?.iter().find(|s| s["id"] == "rom")?;
    Some((section["score"].as_f64()?, section["value"].as_f64()?))
}

fn rom_lower(before: (f64, f64), after: (f64, f64)) -> bool {
    after.0 < before.0 - 0.01 || (after.0 <= before.0 + 0.01 && after.1 > before.1 + 0.005)
}

fn add(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut options = options_of(a)?;
    let before = if a.get("protect_rom").and_then(Value::as_bool).unwrap_or(true) { rom_of(&s.doc) } else { None };
    let mut left_out: Vec<&str> = Vec::new();
    let mut after = None;
    let (mut doc, report) = loop {
        let mut doc = s.doc.clone();
        let report = frg_helpers::add(&mut doc, &options).map_err(|m| CommandError::new("helpers_failed", m))?;
        let Some(b) = before else { break (doc, report) };
        after = rom_of(&doc);
        if !after.is_some_and(|af| rom_lower(b, af)) {
            break (doc, report);
        }
        if let Some(i) = options.volume.iter().position(|v| *v) {
            options.volume[i] = false;
            left_out.push(["hip volume", "knee volume", "elbow volume", "shoulder volume", "wrist volume"][i]);
        } else if options.twist.iter().any(|t| *t > 0) {
            options.twist = [0; 4];
            left_out.push("twist joints");
        } else {
            break (doc, report);
        }
    };
    follow::layers(&s.doc, &mut doc);
    s.replace("Add helpers", doc);
    let mut out = summary_of(s);
    out["helpers"] = report;
    if let (Some(b), Some(af)) = (before, after) {
        out["rom"] = json!({"score_before": b.0, "score_after": af.0, "stretch_before": b.1, "stretch_after": af.1, "left_out": left_out});
    }
    Ok(out)
}

fn remove_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"kind": {"type": "string", "enum": ["twist", "volume"], "description": "Remove only this kind. Default both."}},
        "required": [],
        "additionalProperties": false
    })
}

fn remove(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let kind = a.get("kind").and_then(Value::as_str);
    let mut doc = s.doc.clone();
    let report = frg_helpers::remove(&mut doc, kind).map_err(|m| CommandError::new("helpers_failed", m))?;
    if report.get("removed").and_then(Value::as_u64).unwrap_or(0) > 0 {
        follow::layers(&s.doc, &mut doc);
        s.replace("Remove helpers", doc);
    }
    let mut out = summary_of(s);
    out["helpers"] = report;
    Ok(out)
}

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(frg_helpers::state(&s.doc))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "helpers.add",
            mcp: "helpers_add",
            group: Group::Skin,
            label: "Add Helpers",
            description: "Inserts twist joints along the upper arms, forearms, thighs and shins and half rotation volume helper joints at the hips, knees, elbows, shoulders and wrists of a bound character, writes the copy rotation drivers that move them and splits the existing skin weights onto them so the bind stays valid (sums exact, influence caps kept). Replaces helpers added earlier. Undoable. The range of motion score is measured before and after; when the helpers would lower it, the helper kinds that hurt are left out (hips first) and the result's rom field says what was left out (protect_rom false skips the guard).",
            keys: &[],
            hints: WRITE,
            schema: add_schema,
            run: add,
        },
        Command {
            id: "helpers.remove",
            mcp: "helpers_remove",
            group: Group::Skin,
            label: "Remove Helpers",
            description: "Removes the helper joints and their drivers and gives their weights back to the joints they were taken from. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: remove_schema,
            run: remove,
        },
        Command {
            id: "helpers.state",
            mcp: "helpers_state",
            group: Group::Skin,
            label: "Helpers State",
            description: "Read only. The helper joints present (twist chains with their fractions, volume helpers), the tuning used, and the arm and leg joints found by name.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
    ]
}
