use serde_json::{json, Value};

use crate::doc_cmds::summary_of;
use crate::{no_args, Command, CommandError, Group, Session, READ, SET, WRITE};

fn fail(m: String) -> CommandError {
    CommandError::new("convert_failed", m)
}

fn detect(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(frg_convert::detection_json(&s.doc))
}

fn convert_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "mode": {"type": "string", "enum": ["preserve", "rename"], "description": "preserve keeps every joint and its name and stores the map to canonical names. rename also renames the joints to the target convention."},
            "target": {"type": "string", "enum": ["formrig", "mixamo", "ue5", "unity", "vrm", "humanik", "cc", "cc5"], "description": "Naming for rename. Default formrig (VRM humanoid names)."}
        },
        "required": ["mode"],
        "additionalProperties": false
    })
}

fn convert(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mode = a.get("mode").and_then(Value::as_str).unwrap_or("preserve");
    let mut doc = s.doc.clone();
    let report = match mode {
        "preserve" => frg_convert::preserve(&mut doc).map_err(fail)?,
        "rename" => frg_convert::rename(&mut doc, a.get("target").and_then(Value::as_str).unwrap_or("formrig")).map_err(fail)?,
        other => return Err(CommandError::new("bad_args", format!("mode must be preserve or rename, got {other}"))),
    };
    s.replace(if mode == "rename" { "Rename joints" } else { "Keep joint names" }, doc);
    let mut out = summary_of(s);
    out["convert"] = report;
    Ok(out)
}

fn set_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "joint": {"type": "string", "description": "Joint name."},
            "canonical": {"type": ["string", "null"], "description": "VRM humanoid name such as leftUpperArm, or null to leave the joint unmapped."}
        },
        "required": ["joint"],
        "additionalProperties": false
    })
}

fn map_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = a.get("joint").and_then(Value::as_str).ok_or_else(|| CommandError::new("bad_args", "joint is required"))?;
    let canonical = a.get("canonical").and_then(Value::as_str);
    let mut doc = s.doc.clone();
    let report = frg_convert::set_map(&mut doc, joint, canonical).map_err(fail)?;
    s.replace("Set joint mapping", doc);
    let mut out = summary_of(s);
    out["convert"] = report;
    Ok(out)
}

fn clear_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"joint": {"type": "string", "description": "Unmap this one joint. Without it the whole stored map and every override are removed and detection runs again."}},
        "required": [],
        "additionalProperties": false
    })
}

fn map_clear(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let joint = a.get("joint").and_then(Value::as_str);
    let mut doc = s.doc.clone();
    let report = frg_convert::clear_map(&mut doc, joint).map_err(fail)?;
    s.replace("Clear joint mapping", doc);
    let mut out = summary_of(s);
    out["convert"] = report;
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "rig.detect",
            mcp: "rig_detect",
            group: Group::Rig,
            label: "Detect Rig",
            description: "Read only. Identifies the convention of an existing skeleton (Mixamo, Unreal Engine 5, Unity Humanoid, VRM, VRoid, HumanIK, Character Creator and AccuRIG, Rigify, Auto-Rig Pro, CMU or generic BVH) by name tables, then by topology. Returns the convention with a confidence, the scores of the runners up, the joint map to canonical VRM humanoid names with a confidence and a method per joint, the unmapped joints (known extras such as twist and ik joints, or unknown) and the required humanoid slots that are missing.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: detect,
        },
        Command {
            id: "rig.convert",
            mcp: "rig_convert",
            group: Group::Rig,
            label: "Convert Existing Rig",
            description: "Adopts the rig the model already has. preserve keeps every joint and its name and stores the map to canonical humanoid names in the document, so limbs, control.build, retarget and face work on the existing skeleton. rename also renames joints to the target convention (formrig, mixamo, ue5, unity, vrm, humanik, cc), updating clips, controls, drivers, helpers, springs, face joints and expressions that refer to joints by name. Skin weights, joint order and the bind pose are never touched, so there is no re-skinning. Undoable.",
            keys: &[],
            hints: WRITE,
            schema: convert_schema,
            run: convert,
        },
        Command {
            id: "rig.map.set",
            mcp: "rig_map_set",
            group: Group::Rig,
            label: "Set Joint Mapping",
            description: "Maps one joint to a canonical VRM humanoid name (or null to leave it unmapped). A joint that already held that name becomes unmapped. Undoable.",
            keys: &[],
            hints: SET,
            schema: set_schema,
            run: map_set,
        },
        Command {
            id: "rig.map.clear",
            mcp: "rig_map_clear",
            group: Group::Rig,
            label: "Clear Joint Mapping",
            description: "With a joint, leaves that joint unmapped. Without one, removes the stored map and all overrides so detection runs again. Undoable.",
            keys: &[],
            hints: SET,
            schema: clear_schema,
            run: map_clear,
        },
    ]
}
