#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, SkinSet};
use frg_weights::{at, counts, has_skin, is_left, limit, mirror_name, normalize, prune, set_locks};

fn spread() -> Document {
    let mut doc = humanoid::character("mixamorig:");
    let n = doc.meshes[0].vertex_count();
    doc.meshes[0].skin = vec![SkinSet { joints: vec![[1, 2, 3, 4]; n], weights: vec![[0.5, 0.3, 0.15, 0.05]; n] }];
    doc
}

fn sum(doc: &Document, v: usize) -> f32 {
    at(doc, 0, v).unwrap().iter().map(|e| e.2).sum()
}

#[test]
fn mirror_names_swap_the_side_word_or_suffix() {
    assert_eq!(mirror_name("mixamorig:LeftHand").as_deref(), Some("mixamorig:RightHand"));
    assert_eq!(mirror_name("hand_l").as_deref(), Some("hand_r"));
    assert_eq!(mirror_name("upperarm.R").as_deref(), Some("upperarm.L"));
    assert_eq!(mirror_name("spine"), None);
    assert_eq!(is_left("thigh_L"), Some(true));
    assert_eq!(is_left("RightFoot"), Some(false));
    assert_eq!(is_left("head"), None);
}

#[test]
fn operations_need_a_skeleton_with_skin() {
    let mut bones = humanoid::skeleton("mixamorig:");
    assert!(!has_skin(&bones));
    assert_eq!(normalize(&mut bones).unwrap_err().code, "no_skin");
    assert!(has_skin(&humanoid::character("mixamorig:")));
    assert_eq!(counts(&humanoid::character("mixamorig:")), vec![humanoid::body().vertex_count()]);
}

#[test]
fn prune_drops_small_weights_and_renormalises() {
    let mut doc = spread();
    assert!(prune(&mut doc, 1.5).is_err());
    prune(&mut doc, 0.1).unwrap();
    let row = at(&doc, 0, 0).unwrap();
    assert_eq!(row.len(), 3);
    assert!((sum(&doc, 0) - 1.0).abs() < 1e-4);
    assert!(row.iter().all(|e| e.2 >= 0.1));
}

#[test]
fn limit_keeps_the_strongest_influences_up_to_the_cap() {
    let mut doc = spread();
    assert!(limit(&mut doc, 0).is_err());
    assert!(limit(&mut doc, 9).is_err());
    limit(&mut doc, 2).unwrap();
    let row = at(&doc, 0, 0).unwrap();
    let joints: Vec<usize> = row.iter().map(|e| e.0).collect();
    assert_eq!(joints.len(), 2);
    assert!(joints.contains(&1) && joints.contains(&2));
    assert!((sum(&doc, 0) - 1.0).abs() < 1e-4);
    assert!((row.iter().find(|e| e.0 == 1).unwrap().2 - 0.625).abs() < 1e-3);
}

#[test]
fn normalize_makes_unnormalised_rows_sum_to_one() {
    let mut doc = spread();
    doc.meshes[0].skin[0].weights[3] = [2.0, 2.0, 0.0, 0.0];
    normalize(&mut doc).unwrap();
    assert!((sum(&doc, 3) - 1.0).abs() < 1e-4);
}

#[test]
fn reading_a_vertex_names_its_joints_and_refuses_out_of_range() {
    let doc = spread();
    let row = at(&doc, 0, 0).unwrap();
    assert_eq!(row[0].1, "mixamorig:Spine");
    assert!(at(&doc, 5, 0).is_err());
    assert!(at(&doc, 0, 1_000_000).is_err());
}

#[test]
fn locks_are_kept_sorted_and_refuse_a_missing_joint() {
    let mut doc = spread();
    assert!(set_locks(&mut doc, &[3, 1, 3], true).unwrap());
    assert_eq!(doc.skin_locks, vec![1, 3]);
    assert!(!set_locks(&mut doc, &[1], true).unwrap());
    assert!(set_locks(&mut doc, &[999], true).is_err());
    assert!(set_locks(&mut Document::default(), &[0], true).is_err());
}

#[test]
fn a_locked_joint_keeps_its_weight_through_prune() {
    let mut doc = spread();
    set_locks(&mut doc, &[4], true).unwrap();
    prune(&mut doc, 0.1).unwrap();
    let row = at(&doc, 0, 0).unwrap();
    assert!((row.iter().find(|e| e.0 == 4).map(|e| e.2).unwrap() - 0.05).abs() < 1e-4);
    assert!((sum(&doc, 0) - 1.0).abs() < 1e-4);
}
