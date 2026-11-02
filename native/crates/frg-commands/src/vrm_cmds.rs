use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, READ, SET};

fn state(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    Ok(frg_io::vrm_state(&s.doc))
}

fn meta_schema() -> Value {
    let text = |note: &str| json!({"type": ["string", "null"], "description": note});
    let flag = |note: &str| json!({"type": ["boolean", "null"], "description": note});
    let choice = |note: &str, options: &[&str]| {
        let mut allowed: Vec<Value> = options.iter().map(|o| json!(o)).collect();
        allowed.push(Value::Null);
        json!({"type": ["string", "null"], "enum": allowed, "description": note})
    };
    json!({
        "type": "object",
        "properties": {
            "name": text("Model name. Empty falls back to the document name."),
            "version": text("Model version."),
            "authors": {"type": ["array", "null"], "items": {"type": "string"}, "description": "Authors, at least one non-empty name. Default Unknown."},
            "copyrightInformation": text("Copyright holder."),
            "contactInformation": text("Public contact such as a site or social account. Leave out private details."),
            "references": {"type": ["array", "null"], "items": {"type": "string"}, "description": "Original works this model refers to."},
            "thirdPartyLicenses": text("Third party licences, line breaks allowed."),
            "otherLicenseUrl": text("URL of further licence terms."),
            "licenseUrl": text("Only https://vrm.dev/licenses/1.0/ is accepted."),
            "avatarPermission": choice("Who may use the model as an avatar. Default onlyAuthor.", &["onlyAuthor", "onlySeparatelyLicensedPerson", "everyone"]),
            "commercialUsage": choice("Default personalNonProfit.", &["personalNonProfit", "personalProfit", "corporation"]),
            "creditNotation": choice("Default required.", &["required", "unnecessary"]),
            "modification": choice("Default prohibited.", &["prohibited", "allowModification", "allowModificationRedistribution"]),
            "allowRedistribution": flag("Default false."),
            "allowExcessivelyViolentUsage": flag("Default false."),
            "allowExcessivelySexualUsage": flag("Default false."),
            "allowPoliticalOrReligiousUsage": flag("Default false."),
            "allowAntisocialOrHateUsage": flag("Default false.")
        },
        "required": [],
        "additionalProperties": false
    })
}

fn meta_set(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let mut doc = s.doc.clone();
    let meta = frg_io::vrm_meta_set(&mut doc, a).map_err(|m| CommandError::new("bad_args", m))?;
    doc.dirty = true;
    s.replace("VRM meta", doc);
    Ok(json!({"meta": meta}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "vrm.state",
            mcp: "vrm_state",
            group: Group::File,
            label: "VRM State",
            description: "Read only. Checks the document for VRM 1.0 export: the humanoid bone mapping found on the skeleton (VRM names, Mixamo names, then limb detection), the required bones still missing, warnings for hierarchy, T-pose and facing, the meta with its safe defaults, the look-at setup, and how many expressions, morph binds, colliders and spring chains would be written.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state,
        },
        Command {
            id: "vrm.meta.set",
            mcp: "vrm_meta_set",
            group: Group::File,
            label: "Set VRM Meta",
            description: "Set VRM 1.0 model information and licence terms stored in the project (ext vrm meta). Only the fields given change; null resets a field to its safe default (onlyAuthor, personalNonProfit, no redistribution, no modification, credit required). Undoable. Returns the effective meta.",
            keys: &[],
            hints: SET,
            schema: meta_schema,
            run: meta_set,
        },
    ]
}
