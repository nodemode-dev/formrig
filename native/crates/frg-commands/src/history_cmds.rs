use frg_core::Document;
use serde_json::{json, Value};

use crate::{no_args, Command, CommandError, Group, History, Session, WRITE};

pub(crate) const IMPORT: &str = "Import";

fn step(s: &mut Session, go: fn(&mut History, &mut Document) -> Option<String>) -> Result<Value, CommandError> {
    let (path, name) = (s.doc.path.clone(), s.doc.name.clone());
    if let Some(label) = go(&mut s.history, &mut s.doc) {
        if label != IMPORT {
            s.doc.path = path;
            s.doc.name = name;
        }
        s.doc.dirty = true;
        s.epoch += 1;
    }
    Ok(json!({"epoch": s.epoch}))
}

fn undo(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    step(s, History::undo)
}

fn redo(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    step(s, History::redo)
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
