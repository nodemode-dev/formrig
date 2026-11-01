use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, Session, WRITE};

fn undo(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    if s.history.undo(&mut s.doc).is_some() {
        s.doc.dirty = true;
        s.epoch += 1;
    }
    Ok(json!({"epoch": s.epoch}))
}

fn redo(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    if s.history.redo(&mut s.doc).is_some() {
        s.doc.dirty = true;
        s.epoch += 1;
    }
    Ok(json!({"epoch": s.epoch}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "history.undo",
            mcp: "history_undo",
            group: Group::History,
            label: "Undo",
            description: "Undo the last document change. Does nothing when there is nothing to undo.",
            keys: &["Mod+Z"],
            hints: WRITE,
            schema: no_args,
            run: undo,
        },
        Command {
            id: "history.redo",
            mcp: "history_redo",
            group: Group::History,
            label: "Redo",
            description: "Redo the last undone document change. Does nothing when there is nothing to redo.",
            keys: &["Mod+Shift+Z"],
            hints: WRITE,
            schema: no_args,
            run: redo,
        },
    ]
}
