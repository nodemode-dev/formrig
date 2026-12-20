#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, SkinSet};
use frg_export::{arm_degrees, check, find, has_errors, list, needs_bake, prepare, slot_map, summary, Finding, Resolved};
use serde_json::json;

#[test]
fn every_profile_writes_its_default_format_and_allows_its_default_influences() {
    assert!(!list().is_empty());
    for p in list() {
        assert!(p.formats.contains(&p.format), "{}", p.id);
        assert!(p.influences_allowed.contains(&p.influences), "{}", p.id);
        assert_eq!(find(&p.id).map(|x| x.id.as_str()), Some(p.id.as_str()));
    }
    assert!(find("nowhere").is_none());
}

#[test]
fn options_are_resolved_against_the_profile_and_refused_outside_it() {
    let unity = find("unity").unwrap();
    let r = Resolved::from_options(unity, &json!({})).unwrap();
    assert_eq!((r.format.as_str(), r.influences, r.pose.as_str()), ("fbx", 4, "auto"));
    assert_eq!(Resolved::from_options(unity, &json!({"influences": 8})).unwrap().influences, 8);
    assert!(Resolved::from_options(unity, &json!({"influences": 5})).is_err());
    assert!(Resolved::from_options(unity, &json!({"format": "obj"})).is_err());
    assert!(Resolved::from_options(unity, &json!({"forward": "up"})).is_err());
    assert!(Resolved::from_options(unity, &json!({"pose": "sideways"})).is_err());
    assert!(Resolved::from_options(unity, &json!({"axilla_iterations": 0})).is_err());
    assert!(Resolved::from_options(unity, &json!({"unit": "km"})).is_err());
}

#[test]
fn summary_counts_findings_by_severity() {
    let findings = vec![Finding::error("a", "x", "y"), Finding::warning("b", "x", "y"), Finding::info("c", "x"), Finding::info("d", "x")];
    assert_eq!(summary(&findings), json!({"error": 1, "warning": 1, "info": 2}));
    assert!(has_errors(&findings));
    assert!(!has_errors(&findings[1..]));
}

#[test]
fn a_character_without_a_skeleton_fails_a_humanoid_profile() {
    let unity = find("unity").unwrap();
    let o = Resolved::from_options(unity, &json!({})).unwrap();
    let mut doc = humanoid::character("mixamorig:");
    doc.skeleton = None;
    doc.meshes[0].skin.clear();
    let found = check(&doc, unity, &o);
    assert!(found.iter().any(|f| f.id == "skeleton.missing"));
    assert!(has_errors(&found));
}

#[test]
fn a_t_posed_humanoid_needs_no_bake_and_lowered_arms_do() {
    let doc = humanoid::skeleton("mixamorig:");
    let map = slot_map(&doc);
    assert_eq!(map.get("leftHand").map(String::as_str), Some("mixamorig:LeftHand"));
    assert!(arm_degrees(&doc).iter().all(|(_, d)| d.abs() < 1e-3));
    assert!(!needs_bake(&doc));
    let mut low = doc.clone();
    let arm = humanoid::index("LeftForeArm");
    low.nodes[arm].translation = [0.1, -0.2, 0.0];
    assert!(needs_bake(&low));
}

#[test]
fn prepare_limits_influences_to_the_profile_and_renormalises() {
    let unity = find("unity").unwrap();
    let o = Resolved::from_options(unity, &json!({})).unwrap();
    let mut doc: Document = humanoid::character("mixamorig:");
    let n = doc.meshes[0].vertex_count();
    doc.meshes[0].skin.push(SkinSet { joints: vec![[5, 6, 7, 8]; n], weights: vec![[0.1, 0.1, 0.05, 0.05]; n] });
    doc.meshes[0].skin[0].weights = vec![[0.4, 0.2, 0.1, 0.0]; n];
    doc.meshes[0].skin[0].joints = vec![[1, 2, 3, 0]; n];
    let out = prepare(&doc, unity, &o);
    assert!(!out.fixed.is_empty());
    let mesh = &out.doc.meshes[0];
    assert!(mesh.influences() <= 4);
    let total: f32 = mesh.skin.iter().map(|s| s.weights[0].iter().sum::<f32>()).sum();
    assert!((total - 1.0).abs() < 1e-4);
}
