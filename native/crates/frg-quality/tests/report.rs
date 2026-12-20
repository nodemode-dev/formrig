#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::SkinSet;
use frg_quality::{default_targets, report, Options, Status};

fn options() -> Options {
    Options { rom: false, targets: default_targets() }
}

#[test]
fn a_report_needs_a_skeleton_and_skin_weights() {
    let refusal = |doc: &frg_core::Document| report(doc, &options()).err().unwrap_or_default();
    assert!(refusal(&frg_core::Document::default()).contains("skeleton"));
    let mut doc = humanoid::character("mixamorig:");
    doc.meshes[0].skin.clear();
    assert!(refusal(&doc).contains("skin weights"));
}

#[test]
fn a_rigidly_bound_character_gets_a_bounded_score_and_named_sections() {
    let doc = humanoid::character("mixamorig:");
    let out = report(&doc, &options()).unwrap();
    assert!((0.0..=100.0).contains(&out.score), "{}", out.score);
    assert!(!out.sections.is_empty());
    let json = out.json();
    assert_eq!(json["sections"].as_array().unwrap().len(), out.sections.len());
    for s in &out.sections {
        assert!(["pass", "warn", "fail"].contains(&s.status.as_str()));
        assert!(!s.id.is_empty());
    }
}

#[test]
fn weights_beyond_the_engine_caps_lower_the_caps_section() {
    let good = humanoid::character("mixamorig:");
    let mut wide = good.clone();
    let n = wide.meshes[0].vertex_count();
    wide.meshes[0].skin = vec![
        SkinSet { joints: vec![[1, 2, 3, 4]; n], weights: vec![[0.2; 4]; n] },
        SkinSet { joints: vec![[5, 6, 7, 8]; n], weights: vec![[0.05; 4]; n] },
    ];
    let caps = |doc: &frg_core::Document| report(doc, &options()).unwrap().sections.into_iter().find(|s| s.id == "caps").map(|s| s.status);
    assert_eq!(caps(&good), Some(Status::Pass));
    assert_ne!(caps(&wide), Some(Status::Pass));
}
