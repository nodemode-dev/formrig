#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use std::collections::HashSet;

use frg_control::{build, clear, load, quat_of, store, Options, Pose};
use glam::{Quat, Vec3};

#[test]
fn quat_of_normalises_and_turns_a_zero_quaternion_into_identity() {
    assert_eq!(quat_of([0.0; 4]), Quat::IDENTITY);
    let q = quat_of([0.0, 0.0, 0.0, 2.0]);
    assert!((q.length() - 1.0).abs() < 1e-6);
}

#[test]
fn the_pose_reads_world_positions_from_the_document() {
    let doc = humanoid::skeleton("mixamorig:");
    let pose = Pose::new(&doc);
    assert!((pose.pos(humanoid::index("LeftHand")) - Vec3::new(0.65, 1.4, 0.0)).length() < 1e-5);
}

#[test]
fn building_controls_needs_a_skeleton() {
    assert!(build(&frg_core::Document::default(), Options::default(), None).is_err());
}

#[test]
fn a_humanoid_gets_uniquely_named_controls_on_real_joints_for_both_sides() {
    let doc = humanoid::skeleton("mixamorig:");
    let out = build(&doc, Options::default(), None).unwrap();
    let names: Vec<&str> = out.rig.controls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());
    assert!(names.contains(&"master"));
    let joints: HashSet<String> = humanoid::names(&doc).into_iter().collect();
    assert!(out.rig.controls.iter().all(|c| c.joint.is_empty() || joints.contains(&c.joint)));
    for side in ["left", "right"] {
        assert!(out.rig.controls.iter().any(|c| c.side == side && c.joint.ends_with("Hand")), "{side} hand");
        assert!(out.rig.controls.iter().any(|c| c.side == side && c.joint.contains("Foot")), "{side} foot");
    }
    assert!(out.rig.limbs.len() >= 4);
}

#[test]
fn a_built_rig_stores_loads_back_and_clears() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let out = build(&doc, Options::default(), None).unwrap();
    assert!(load(&doc).is_none());
    store(&mut doc, &out.rig);
    let back = load(&doc).unwrap();
    assert_eq!(back.controls.len(), out.rig.controls.len());
    assert!(clear(&mut doc));
    assert!(!clear(&mut doc));
}

#[test]
fn turning_ik_off_leaves_no_ik_controls() {
    let doc = humanoid::skeleton("mixamorig:");
    let with = build(&doc, Options::default(), None).unwrap();
    let without = build(&doc, Options { ik: false, ..Options::default() }, None).unwrap();
    let ik = |r: &frg_control::Rig| r.controls.iter().filter(|c| c.kind.contains("ik")).count();
    assert!(ik(&with.rig) > 0);
    assert_eq!(ik(&without.rig), 0);
}
