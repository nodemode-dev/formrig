#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, Rig, Side, Stage, Template, TemplateKind};
use frg_rig::{apply_template, build, joint_add, joint_remove, joint_rename, joint_reparent, limbs, mirror_point, normalize, LimbKind};
use glam::Vec3;

fn template(kind: TemplateKind) -> Template {
    Template { kind, fingers: 4, spine: 0, neck: 9, tail: 99, face: true, digitigrade: true, legs: 20, segments: 1, ears: true, jaw: true }
}

fn world_of(doc: &Document, joint: usize) -> Vec3 {
    let node = doc.skeleton.as_ref().unwrap().joints[joint].node;
    doc.world_matrices()[node].w_axis.truncate()
}

#[test]
fn normalize_clamps_counts_and_drops_options_a_kind_cannot_have() {
    let h = normalize(template(TemplateKind::Humanoid));
    assert_eq!((h.fingers, h.spine, h.neck, h.tail), (3, 1, 4, 32));
    assert!(h.face && !h.digitigrade && !h.ears && !h.jaw);
    let q = normalize(template(TemplateKind::Quadruped));
    assert_eq!(q.fingers, 0);
    assert!(!q.face && q.digitigrade && q.ears && q.jaw);
    let m = normalize(template(TemplateKind::Multileg));
    assert_eq!((m.legs, m.segments), (8, 3));
}

#[test]
fn mirror_point_reflects_across_the_plane() {
    assert_eq!(mirror_point(Vec3::new(0.3, 1.0, 0.2), Vec3::X, Vec3::ZERO), Vec3::new(-0.3, 1.0, 0.2));
    assert_eq!(mirror_point(Vec3::new(2.0, 0.0, 0.0), Vec3::X, Vec3::new(1.0, 0.0, 0.0)), Vec3::new(0.0, 0.0, 0.0));
}

#[test]
fn applying_a_template_lays_out_paired_markers_and_moves_to_the_markers_stage() {
    let mut rig = Rig::default();
    apply_template(&mut rig, normalize(template(TemplateKind::Humanoid)));
    assert_eq!(rig.stage, Stage::Markers);
    assert!(!rig.markers.is_empty());
    let left = rig.markers.iter().filter(|m| m.side == Side::Left).count();
    let right = rig.markers.iter().filter(|m| m.side == Side::Right).count();
    assert!(left > 0 && left == right);
    assert!(rig.markers.iter().filter(|m| m.side == Side::Left).all(|m| m.mirror.as_deref().and_then(|o| rig.marker(o)).is_some()));
}

#[test]
fn building_needs_a_template_and_every_required_marker() {
    let mut doc = Document::default();
    assert_eq!(build(&mut doc, false, false).unwrap_err().0, "no_template");
    apply_template(&mut doc.rig, normalize(template(TemplateKind::Humanoid)));
    assert_eq!(build(&mut doc, false, false).unwrap_err().0, "missing_markers");
}

#[test]
fn the_limbs_of_a_named_humanoid_are_found_on_both_sides() {
    let doc = humanoid::skeleton("mixamorig:");
    let found = limbs(&doc);
    let arms: Vec<_> = found.iter().filter(|l| l.kind == LimbKind::Arm).collect();
    let legs: Vec<_> = found.iter().filter(|l| l.kind == LimbKind::Leg).collect();
    assert_eq!(arms.len(), 2);
    assert_eq!(legs.len(), 2);
    assert!(arms.iter().any(|l| l.side == Side::Left) && arms.iter().any(|l| l.side == Side::Right));
    let left_leg = legs.iter().find(|l| l.side == Side::Left).unwrap();
    assert!(left_leg.joints.contains(&humanoid::index("LeftLeg")));
}

#[test]
fn an_added_joint_sits_where_asked_and_removing_it_restores_the_count() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let n = humanoid::BONES.len();
    joint_add(&mut doc, humanoid::index("LeftHand"), "LeftHandTip", [0.75, 1.4, 0.0]).unwrap();
    assert_eq!(humanoid::names(&doc).len(), n + 1);
    assert!((world_of(&doc, n) - Vec3::new(0.75, 1.4, 0.0)).length() < 1e-4);
    joint_remove(&mut doc, n).unwrap();
    assert_eq!(humanoid::names(&doc).len(), n);
    assert!(doc.validate().is_ok());
}

#[test]
fn removing_a_middle_joint_hands_its_children_to_its_parent_in_place() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let hand_before = world_of(&doc, humanoid::index("LeftHand"));
    joint_remove(&mut doc, humanoid::index("LeftForeArm")).unwrap();
    let names = humanoid::names(&doc);
    let hand = names.iter().position(|n| n == "mixamorig:LeftHand").unwrap();
    let arm = names.iter().position(|n| n == "mixamorig:LeftArm").unwrap();
    assert_eq!(doc.skeleton.as_ref().unwrap().joints[hand].parent, Some(arm));
    assert!((world_of(&doc, hand) - hand_before).length() < 1e-4);
}

#[test]
fn rename_refuses_an_empty_name_and_reparent_refuses_a_cycle() {
    let mut doc = humanoid::skeleton("mixamorig:");
    assert!(joint_rename(&mut doc, 0, "  ").is_err());
    joint_rename(&mut doc, 0, "Root").unwrap();
    assert_eq!(doc.nodes[0].name, "Root");
    assert!(joint_reparent(&mut doc, humanoid::index("Spine"), humanoid::index("Head")).is_err());
    assert!(joint_rename(&mut doc, 999, "x").is_err());
}

#[test]
fn reparenting_keeps_the_joint_in_place() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let hand = humanoid::index("LeftHand");
    let before = world_of(&doc, hand);
    joint_reparent(&mut doc, hand, humanoid::index("Head")).unwrap();
    assert_eq!(doc.skeleton.as_ref().unwrap().joints[hand].parent, Some(humanoid::index("Head")));
    assert!((world_of(&doc, hand) - before).length() < 1e-4);
}
