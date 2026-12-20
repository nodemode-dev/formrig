#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use std::collections::HashSet;

use frg_commands::{catalogue, commands, dispatch, dispatch_json, find, History, Session, DEFAULT_STEPS};
use frg_core::Document;
use serde_json::json;

fn loaded() -> Session {
    let mut s = Session::default();
    s.reset(humanoid::character("mixamorig:"));
    s
}

#[test]
fn every_command_has_a_unique_dotted_id_a_unique_tool_name_and_an_object_schema() {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for c in commands() {
        assert!(ids.insert(c.id), "{} twice", c.id);
        assert!(names.insert(c.mcp), "{} twice", c.mcp);
        assert!(c.id.contains('.'), "{}", c.id);
        assert_eq!(c.mcp, c.id.replace('.', "_"), "{}", c.id);
        assert_eq!((c.schema)()["type"], "object", "{}", c.id);
        assert!(!c.label.is_empty() && !c.description.is_empty(), "{}", c.id);
    }
    assert_eq!(catalogue()["commands"].as_array().map(Vec::len), Some(commands().len()));
}

#[test]
fn a_command_is_found_by_its_id_or_its_tool_name() {
    assert_eq!(find("doc.units").map(|c| c.id), Some("doc.units"));
    assert_eq!(find("doc_units").map(|c| c.id), Some("doc.units"));
    assert!(find("doc.nothing").is_none());
}

#[test]
fn unknown_commands_and_non_object_arguments_are_refused_with_codes() {
    let mut s = Session::default();
    assert_eq!(dispatch(&mut s, "no.such", &json!({})).unwrap_err().code, "unknown_command");
    assert_eq!(dispatch(&mut s, "doc.summary", &json!([1])).unwrap_err().code, "bad_args");
    let reply = dispatch_json(&mut s, "doc.summary", "{not json");
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "bad_args");
}

#[test]
fn arguments_outside_the_schema_are_refused() {
    let mut s = loaded();
    assert!(dispatch(&mut s, "doc.units", &json!({"unit": "parsec"})).is_err());
    assert!(dispatch(&mut s, "doc.units", &json!({"surprise": 1})).is_err());
    assert_eq!(dispatch(&mut s, "doc.units", &json!({"unit": "cm", "metres_per_unit": 0.01})).unwrap_err().code, "bad_args");
    assert_eq!(dispatch(&mut s, "doc.units", &json!({"metres_per_unit": 5000})).unwrap_err().code, "bad_args");
}

#[test]
fn setting_units_is_undoable_and_redoable() {
    let mut s = loaded();
    let read = dispatch(&mut s, "doc.units", &json!({})).unwrap();
    assert_eq!(read["detected"]["name"], "m");
    let epoch = s.epoch;
    dispatch(&mut s, "doc.units", &json!({"unit": "cm"})).unwrap();
    assert_eq!(s.doc.units.name, "cm");
    assert!(s.epoch > epoch);
    dispatch(&mut s, "history.undo", &json!({})).unwrap();
    assert_eq!(s.doc.units.name, "m");
    dispatch(&mut s, "history.redo", &json!({})).unwrap();
    assert_eq!(s.doc.units.name, "cm");
}

#[test]
fn units_cannot_be_set_on_an_empty_document() {
    let mut s = Session::default();
    assert_eq!(dispatch(&mut s, "doc.units", &json!({"unit": "cm"})).unwrap_err().code, "empty");
}

#[test]
fn the_summary_reports_the_meshes_and_the_skeleton() {
    let mut s = loaded();
    let said = dispatch_json(&mut s, "doc_summary", "");
    assert_eq!(said["ok"], true, "{said}");
    let text = said["result"].to_string();
    assert!(text.contains("mixamorig:LeftForeArm"));
}

#[test]
fn history_keeps_at_most_the_default_number_of_steps_and_a_new_edit_clears_redo() {
    let mut h = History::default();
    let mut current = Document::default();
    for i in 0..DEFAULT_STEPS + 5 {
        h.record(&format!("step {i}"), Document { name: format!("{i}"), ..Document::default() });
    }
    let mut undone = 0;
    while h.undo(&mut current).is_some() {
        undone += 1;
    }
    assert_eq!(undone, DEFAULT_STEPS);
    assert_eq!(current.name, "5");
    assert!(h.can_redo());
    h.record("again", Document::default());
    assert!(!h.can_redo());
}
