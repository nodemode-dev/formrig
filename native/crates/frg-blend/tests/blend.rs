#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_blend::{blend, compare, snapshot};
use serde_json::json;

#[test]
fn every_operation_needs_a_skeleton_with_skin() {
    let mut bones = humanoid::skeleton("mixamorig:");
    assert_eq!(compare(&bones, &json!({"b": "live"})).unwrap_err().code, "no_skin");
    assert_eq!(blend(&mut bones, &json!({"from": "geometric"})).unwrap_err().code, "no_skin");
    assert_eq!(snapshot(&mut frg_core::Document::default(), None, "x").unwrap_err().code, "no_skeleton");
}

#[test]
fn blend_refuses_a_missing_or_live_source_and_out_of_range_numbers() {
    let mut doc = humanoid::character("mixamorig:");
    for args in [json!({}), json!({"from": "live"}), json!({"from": "geometric", "amount": 1.5}), json!({"from": "geometric", "falloff": 33})] {
        assert_eq!(blend(&mut doc, &args).unwrap_err().code, "bad_args", "{args}");
    }
    assert!(compare(&doc, &json!({})).is_err());
}

#[test]
fn live_weights_agree_completely_with_themselves() {
    let doc = humanoid::character("mixamorig:");
    let out = compare(&doc, &json!({"a": "live", "b": "live", "report": false})).unwrap();
    assert_eq!(out["dominant_agreement_percent"], 100.0);
}

#[test]
fn a_snapshot_keeps_the_live_weights_as_a_candidate_that_agrees_with_them() {
    let mut doc = humanoid::character("mixamorig:");
    let snap = snapshot(&mut doc, None, "kept").unwrap();
    assert_eq!(snap["candidate"], 0);
    assert_eq!(snap["rows"], doc.meshes[0].vertex_count());
    assert_eq!(snap["count"], 1);
    assert_eq!(snapshot(&mut doc, Some(5), "kept").unwrap_err().code, "bad_args");
    let out = compare(&doc, &json!({"a": "live", "b": 0, "report": false})).unwrap();
    assert_eq!(out["dominant_agreement_percent"], 100.0);
}

#[test]
fn blending_needs_regions_and_nothing_changes_at_zero_amount_or_from_identical_weights() {
    let mut doc = humanoid::character("mixamorig:");
    snapshot(&mut doc, None, "kept").unwrap();
    let before = doc.meshes[0].skin.clone();
    assert_eq!(blend(&mut doc, &json!({"from": 0})).unwrap_err().code, "bad_args");
    let arm = json!([{"joints": ["mixamorig:LeftArm"], "descendants": true}]);
    assert!(blend(&mut doc, &json!({"from": 0, "regions": [{"joints": ["nobody"]}]})).is_err());
    let (out, changed) = blend(&mut doc, &json!({"from": 0, "regions": arm})).unwrap();
    assert!(!changed);
    assert_eq!(out["changed"], 0);
    let (_, changed) = blend(&mut doc, &json!({"from": "geometric", "amount": 0.0, "regions": arm})).unwrap();
    assert!(!changed);
    assert_eq!(doc.meshes[0].skin, before);
}
