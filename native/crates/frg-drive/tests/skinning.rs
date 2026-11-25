#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_drive::{base_weights, dqs, lbs, mix_by_mask, Skel};
use glam::{Mat4, Quat, Vec3};

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (Vec3::from(a) - Vec3::from(b)).length() < 1e-4
}

#[test]
fn the_skeleton_reads_names_parents_and_an_order_with_parents_first() {
    let doc = humanoid::skeleton("mixamorig:");
    let skel = Skel::new(&doc).unwrap();
    assert_eq!(skel.len(), humanoid::BONES.len());
    assert_eq!(skel.find("mixamorig:LeftHand"), Some(humanoid::index("LeftHand")));
    let place: Vec<usize> = (0..skel.len()).map(|j| skel.order.iter().position(|o| *o == j).unwrap()).collect();
    for j in 0..skel.len() {
        if let Some(p) = skel.parent[j] {
            assert!(place[p] < place[j]);
        }
    }
    assert!(Skel::new(&frg_core::Document::default()).is_none());
}

#[test]
fn rest_pose_skinning_leaves_every_vertex_where_it_is() {
    let doc = humanoid::character("mixamorig:");
    let skel = Skel::new(&doc).unwrap();
    let rest = skel.rest.clone();
    let linear = lbs(&doc, &rest);
    let dual = dqs(&doc, &rest);
    for (v, p) in doc.meshes[0].positions.iter().enumerate() {
        assert!(close(linear[0][v], *p), "linear {v}");
        assert!(close(dual[0][v], *p), "dual {v}");
    }
}

#[test]
fn turning_the_left_arm_moves_the_left_hand_and_leaves_the_right_side() {
    let doc = humanoid::character("mixamorig:");
    let skel = Skel::new(&doc).unwrap();
    let mut locals = skel.rest.clone();
    let arm = humanoid::index("LeftArm");
    locals[arm] *= Mat4::from_quat(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2));
    let posed = lbs(&doc, &locals);
    let hand = humanoid::index("LeftHand") as u16;
    let mesh = &doc.meshes[0];
    let v = (0..mesh.vertex_count()).find(|v| mesh.skin[0].joints[*v][0] == hand).unwrap();
    let before = Vec3::from(mesh.positions[v]);
    let after = Vec3::from(posed[0][v]);
    assert!(after.y < before.y - 0.3, "{before} to {after}");
    let shoulder = Vec3::new(0.15, 1.4, 0.0);
    assert!(((after - shoulder).length() - (before - shoulder).length()).abs() < 1e-3);
    let right = humanoid::index("RightHand") as u16;
    let r = (0..mesh.vertex_count()).find(|v| mesh.skin[0].joints[*v][0] == right).unwrap();
    assert!(close(posed[0][r], mesh.positions[r]));
}

#[test]
fn the_mask_picks_linear_at_zero_dual_at_one_and_a_mix_between() {
    let a = [[0.0, 0.0, 0.0]; 3];
    let b = [[2.0, 4.0, 6.0]; 3];
    let out = mix_by_mask(&a, &b, Some(&[-1.0, 0.25, 3.0]));
    assert_eq!(out, vec![[0.0, 0.0, 0.0], [0.5, 1.0, 1.5], [2.0, 4.0, 6.0]]);
    assert_eq!(mix_by_mask(&a, &b, None), a.to_vec());
}

#[test]
fn base_weights_default_missing_morph_weights_to_zero() {
    let mut doc = humanoid::character("mixamorig:");
    doc.meshes[0].morphs = vec![frg_core::Morph::default(), frg_core::Morph::default()];
    doc.meshes[0].morph_weights = vec![0.7];
    assert_eq!(base_weights(&doc), vec![vec![0.7, 0.0]]);
}
