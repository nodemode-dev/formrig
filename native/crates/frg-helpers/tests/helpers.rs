#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::Document;
use frg_helpers::{add, remove, state, Options};

fn sums_to_one(doc: &Document) -> bool {
    let mesh = &doc.meshes[0];
    (0..mesh.vertex_count()).all(|v| (mesh.skin.iter().map(|s| s.weights[v].iter().sum::<f32>()).sum::<f32>() - 1.0).abs() < 1e-3)
}

#[test]
fn helpers_need_a_skeleton_and_a_bound_skin() {
    assert!(add(&mut Document::default(), &Options::default()).is_err());
    let mut bones = humanoid::skeleton("mixamorig:");
    assert!(add(&mut bones, &Options::default()).unwrap_err().contains("bind the skin"));
}

#[test]
fn the_arms_and_legs_of_a_named_humanoid_are_detected() {
    let doc = humanoid::character("mixamorig:");
    let s = state(&doc);
    assert_eq!(s["present"], false);
    assert_eq!(s["detected"]["arms"].as_array().unwrap().len(), 2);
    assert_eq!(s["detected"]["legs"].as_array().unwrap().len(), 2);
    let left_leg = s["detected"]["legs"].as_array().unwrap().iter().find(|l| l["side"] == "left").unwrap();
    assert_eq!(left_leg["upper"], "mixamorig:LeftUpLeg");
    assert_eq!(left_leg["lower"], "mixamorig:LeftLeg");
}

#[test]
fn adding_helpers_inserts_twist_and_volume_joints_and_keeps_weights_normalised() {
    let mut doc = humanoid::character("mixamorig:");
    let before = humanoid::names(&doc).len();
    let said = add(&mut doc, &Options::default()).unwrap();
    let twist = said["twist_joints"].as_u64().unwrap() as usize;
    let volume = said["volume_joints"].as_u64().unwrap() as usize;
    assert_eq!(twist, 2 * (2 + 2 + 2 + 1));
    assert_eq!(volume, 4);
    assert_eq!(humanoid::names(&doc).len(), before + twist + volume);
    assert!(said["vertices_changed"].as_u64().unwrap() > 0);
    assert!(sums_to_one(&doc));
    assert!(doc.validate().is_ok());
    assert_eq!(state(&doc)["present"], true);
}

#[test]
fn removing_helpers_restores_the_original_skeleton() {
    let original = humanoid::character("mixamorig:");
    let mut doc = original.clone();
    add(&mut doc, &Options::default()).unwrap();
    let said = remove(&mut doc, None).unwrap();
    assert!(said["removed"].as_u64().unwrap() > 0);
    assert_eq!(humanoid::names(&doc), humanoid::names(&original));
    assert!(sums_to_one(&doc));
    assert!(!doc.ext.contains_key("helpers"));
    assert_eq!(remove(&mut doc, None).unwrap()["removed"], 0);
}

#[test]
fn zero_counts_add_no_twist_joints() {
    let mut doc = humanoid::character("mixamorig:");
    let opts = Options { twist: [0; 4], volume: [false; 5], ..Options::default() };
    let said = add(&mut doc, &opts).unwrap();
    assert_eq!(said["twist_joints"], 0);
    assert_eq!(said["volume_joints"], 0);
    assert_eq!(humanoid::names(&doc).len(), humanoid::BONES.len());
}
