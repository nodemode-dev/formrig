mod ai_cmds;
mod anim_cmds;
mod args;
mod blend_cmds;
mod control_cmds;
mod convert_cmds;
mod doc_cmds;
mod drive_cmds;
mod export_cmds;
mod face_ai_cmds;
mod face_cmds;
mod face_rig_cmds;
mod face_shape_cmds;
mod file_cmds;
mod follow;
mod game_export_cmds;
mod helpers_cmds;
mod history;
mod history_cmds;
mod lipsync_cmds;
mod mesh_cmds;
mod morph_cmds;
mod motion_cmds;
mod pose_cmds;
mod quality_cmds;
mod retarget_cmds;
mod rig_cmds;
mod roundtrip;
mod roundtrip_cmds;
mod skin_cmds;
mod spring_cmds;
mod system_cmds;
mod vrm_cmds;
mod weights_cmds;

use std::sync::LazyLock;

use frg_core::Document;
use serde::Serialize;
use serde_json::{json, Value};

pub use history::{History, DEFAULT_STEPS};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    System,
    File,
    Doc,
    History,
    Rig,
    Skin,
    Anim,
    Control,
    Drive,
    Face,
    Motion,
    Export,
    Ai,
}

#[derive(Debug, Clone, Copy, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Hints {
    pub read_only_hint: bool,
    pub destructive_hint: bool,
    pub idempotent_hint: bool,
    pub open_world_hint: bool,
}

pub const READ: Hints = Hints { read_only_hint: true, destructive_hint: false, idempotent_hint: true, open_world_hint: false };
pub const WRITE: Hints = Hints { read_only_hint: false, destructive_hint: false, idempotent_hint: false, open_world_hint: false };
pub const SET: Hints = Hints { read_only_hint: false, destructive_hint: false, idempotent_hint: true, open_world_hint: false };
pub const DESTROY: Hints = Hints { read_only_hint: false, destructive_hint: true, idempotent_hint: false, open_world_hint: false };
pub const EXTERNAL: Hints = Hints { read_only_hint: false, destructive_hint: true, idempotent_hint: false, open_world_hint: true };

pub struct Command {
    pub id: &'static str,
    pub mcp: &'static str,
    pub group: Group,
    pub label: &'static str,
    pub description: &'static str,
    pub keys: &'static [&'static str],
    pub hints: Hints,
    pub schema: fn() -> Value,
    pub run: fn(&mut Session, &Value) -> Result<Value, CommandError>,
}

#[derive(Debug, Default)]
pub struct Session {
    pub doc: Document,
    pub history: History,
    pub epoch: u64,
    pub spring: frg_spring::Sim,
    pub weight_clip: Option<frg_weights::Clip>,
}

impl Session {
    pub fn replace(&mut self, label: &str, next: Document) {
        let before = std::mem::replace(&mut self.doc, next);
        if !before.is_empty() {
            self.history.record(label, before);
        }
        self.epoch += 1;
    }

    pub fn reset(&mut self, next: Document) {
        self.doc = next;
        self.history.clear();
        self.weight_clip = None;
        self.epoch += 1;
    }
}

pub fn glb(session: &Session) -> Result<Vec<u8>, String> {
    if session.doc.is_empty() {
        return Ok(Vec::new());
    }
    frg_io::to_glb(&session.doc)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

pub(crate) fn no_args() -> Value {
    json!({"type": "object", "properties": {}, "required": [], "additionalProperties": false})
}

mod preview_cmds;

static COMMANDS: LazyLock<Vec<Command>> = LazyLock::new(|| {
    let mut all = Vec::new();
    all.extend(system_cmds::commands());
    all.extend(file_cmds::commands());
    all.extend(doc_cmds::commands());
    all.extend(mesh_cmds::commands());
    all.extend(history_cmds::commands());
    all.extend(rig_cmds::commands());
    all.extend(skin_cmds::commands());
    all.extend(weights_cmds::commands());
    all.extend(quality_cmds::commands());
    all.extend(anim_cmds::commands());
    all.extend(control_cmds::commands());
    all.extend(pose_cmds::commands());
    all.extend(drive_cmds::commands());
    all.extend(preview_cmds::commands());
    all.extend(helpers_cmds::commands());
    all.extend(face_cmds::commands());
    all.extend(face_shape_cmds::commands());
    all.extend(face_rig_cmds::commands());
    all.extend(face_ai_cmds::commands());
    all.extend(morph_cmds::commands());
    all.extend(spring_cmds::commands());
    all.extend(lipsync_cmds::commands());
    all.extend(vrm_cmds::commands());
    all.extend(convert_cmds::commands());
    all.extend(retarget_cmds::commands());
    all.extend(motion_cmds::commands());
    all.extend(export_cmds::commands());
    all.extend(game_export_cmds::commands());
    all.extend(ai_cmds::commands());
    all.extend(blend_cmds::commands());
    all.extend(roundtrip_cmds::commands());
    all
});

pub fn commands() -> &'static [Command] {
    &COMMANDS
}

pub fn find(name: &str) -> Option<&'static Command> {
    commands().iter().find(|c| c.id == name || c.mcp == name)
}

pub fn dispatch(session: &mut Session, name: &str, args: &Value) -> Result<Value, CommandError> {
    let command = find(name).ok_or_else(|| CommandError::new("unknown_command", format!("no command named {name}")))?;
    let mut args = if args.is_null() { json!({}) } else { args.clone() };
    if !args.is_object() {
        return Err(CommandError::new("bad_args", "arguments must be a JSON object"));
    }
    let schema = (command.schema)();
    args::coerce_scalars(&schema, &mut args);
    args::validate(&schema, &args)?;
    (command.run)(session, &args)
}

pub fn reply(result: Result<Value, CommandError>) -> Value {
    match result {
        Ok(result) => json!({"ok": true, "result": result}),
        Err(err) => json!({"ok": false, "error": err}),
    }
}

pub fn dispatch_json(session: &mut Session, name: &str, args_json: &str) -> Value {
    let parsed: Result<Value, _> = if args_json.trim().is_empty() { Ok(json!({})) } else { serde_json::from_str(args_json) };
    match parsed {
        Ok(args) => reply(dispatch(session, name, &args)),
        Err(e) => reply(Err(CommandError::new("bad_args", format!("arguments are not JSON: {e}")))),
    }
}

pub fn catalogue() -> Value {
    let commands: Vec<Value> = commands()
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.mcp,
                "group": c.group,
                "label": c.label,
                "description": c.description,
                "keys": c.keys,
                "annotations": c.hints,
                "inputSchema": (c.schema)(),
            })
        })
        .collect();
    json!({"engine": frg_core::ENGINE_NAME, "version": frg_io::APP_VERSION, "form3d": frg_io::engine_version(), "commands": commands})
}
