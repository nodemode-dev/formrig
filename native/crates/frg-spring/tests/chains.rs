#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_spring::{add_chain, add_collider, load, remove_chain, remove_collider, validate, Overrides, Shape};

fn name(bone: &str) -> String {
    format!("mixamorig:{bone}")
}

#[test]
fn a_chain_follows_the_longest_branch_from_its_root_without_a_tip() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let said = add_chain(&mut doc, &name("LeftArm"), None, None, &Overrides::default()).unwrap();
    assert_eq!(said["joints"], serde_json::json!([name("LeftArm"), name("LeftForeArm"), name("LeftHand")]));
    let cfg = load(&doc);
    assert_eq!(cfg.springs.len(), 1);
    assert!(validate(&doc, &cfg).is_ok());
}

#[test]
fn a_chain_with_a_tip_takes_the_path_between_and_its_tuning() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let tune = Overrides { stiffness: Some(2.5), ..Overrides::default() };
    let said = add_chain(&mut doc, &name("Spine"), Some(&name("Head")), Some("back"), &tune).unwrap();
    assert_eq!(said["chain"], "back");
    let spring = &load(&doc).springs[0];
    assert_eq!(spring.joints.len(), 5);
    assert!(spring.joints.iter().all(|j| j.stiffness == 2.5));
}

#[test]
fn chains_refuse_unknown_joints_a_tip_off_the_branch_a_leaf_and_a_shared_joint() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let none = Overrides::default();
    assert!(add_chain(&mut doc, "nobody", None, None, &none).is_err());
    assert!(add_chain(&mut doc, &name("LeftArm"), Some(&name("RightHand")), None, &none).unwrap_err().contains("not an ancestor"));
    assert!(add_chain(&mut doc, &name("HeadTop_End"), None, None, &none).is_err());
    add_chain(&mut doc, &name("LeftArm"), None, None, &none).unwrap();
    assert!(add_chain(&mut doc, &name("LeftForeArm"), None, None, &none).unwrap_err().contains("at once"));
    assert!(add_chain(&mut frg_core::Document::default(), "a", None, None, &none).is_err());
}

#[test]
fn colliders_need_a_real_joint_and_a_positive_radius() {
    let mut doc = humanoid::skeleton("mixamorig:");
    assert!(add_collider(&mut doc, &name("Head"), Shape::Sphere { offset: [0.0; 3], radius: 0.0 }, Some("bad"), None).is_err());
    assert!(add_collider(&mut doc, "nobody", Shape::Sphere { offset: [0.0; 3], radius: 0.1 }, Some("bad"), None).is_err());
    add_collider(&mut doc, &name("Head"), Shape::Sphere { offset: [0.0; 3], radius: 0.1 }, Some("head"), None).unwrap();
    assert_eq!(load(&doc).colliders.len(), 1);
    remove_collider(&mut doc, "head").unwrap();
    assert!(load(&doc).colliders.is_empty());
}

#[test]
fn removing_a_chain_leaves_no_spring() {
    let mut doc = humanoid::skeleton("mixamorig:");
    add_chain(&mut doc, &name("RightArm"), None, Some("sleeve"), &Overrides::default()).unwrap();
    remove_chain(&mut doc, "sleeve", true).unwrap();
    assert!(load(&doc).springs.is_empty());
    assert!(remove_chain(&mut doc, "sleeve", true).is_err());
    assert_eq!(humanoid::names(&doc).len(), humanoid::BONES.len());
}
