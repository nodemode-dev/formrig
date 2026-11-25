#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, Mesh};
use frg_face::{components, find_joint, midline, mirror_name, set_landmark, set_part, state, store, subtree, FaceState, LANDMARKS};

#[test]
fn landmark_names_mirror_by_their_side_token() {
    assert_eq!(mirror_name("eye_l_center").as_deref(), Some("eye_r_center"));
    assert_eq!(mirror_name("jaw_pivot_r").as_deref(), Some("jaw_pivot_l"));
    assert_eq!(mirror_name("nose_tip"), None);
    for name in LANDMARKS {
        if let Some(other) = mirror_name(name) {
            assert!(LANDMARKS.contains(&other.as_str()), "{name} mirrors to {other}");
        }
    }
}

#[test]
fn a_placed_landmark_is_mirrored_across_the_midline_of_the_eyes() {
    let mut doc = Document::default();
    set_landmark(&mut doc, "eye_l_center", [0.05, 1.6, 0.1], false).unwrap();
    set_landmark(&mut doc, "eye_r_center", [-0.03, 1.6, 0.1], false).unwrap();
    assert!((midline(&state(&doc)) - 0.01).abs() < 1e-6);
    set_landmark(&mut doc, "mouth_l", [0.04, 1.5, 0.12], true).unwrap();
    let s = state(&doc);
    let right = s.landmarks["mouth_r"].p;
    assert!((right[0] - (-0.02)).abs() < 1e-6 && right[1] == 1.5);
    assert!(doc.dirty);
}

#[test]
fn bad_landmarks_are_refused() {
    let mut doc = Document::default();
    assert!(set_landmark(&mut doc, "third_eye", [0.0; 3], false).is_err());
    assert!(set_landmark(&mut doc, "chin", [f32::NAN, 0.0, 0.0], false).is_err());
    assert!(doc.ext.is_empty());
}

#[test]
fn an_empty_state_is_not_stored() {
    let mut doc = Document::default();
    store(&mut doc, &FaceState { tier: Some("basic".into()), ..FaceState::default() });
    assert_eq!(state(&doc).tier.as_deref(), Some("basic"));
    store(&mut doc, &FaceState::default());
    assert!(!doc.ext.contains_key("face"));
}

#[test]
fn components_number_connected_pieces_and_skip_unused_vertices() {
    let mesh = Mesh { positions: vec![[0.0; 3]; 7], indices: vec![0, 1, 2, 4, 5, 6, 2, 3, 0], ..Mesh::default() };
    assert_eq!(components(&mesh), vec![0, 0, 0, 0, 1, 1, 1]);
    let lone = Mesh { positions: vec![[0.0; 3]; 4], indices: vec![1, 2, 3], ..Mesh::default() };
    assert_eq!(components(&lone), vec![u32::MAX, 0, 0, 0]);
}

#[test]
fn the_head_is_found_by_name_and_its_subtree_holds_only_its_descendants() {
    let doc = humanoid::skeleton("mixamorig:");
    let head = find_joint(&doc, "head").unwrap();
    assert_eq!(head, humanoid::index("Head"));
    assert_eq!(find_joint(&doc, "neck"), Some(humanoid::index("Neck")));
    assert_eq!(find_joint(&doc, "jaw"), None);
    let under = subtree(&doc, head);
    assert!(under[head] && under[humanoid::index("HeadTop_End")]);
    assert!(!under[humanoid::index("Neck")] && !under[humanoid::index("LeftHand")]);
}

#[test]
fn parts_take_only_known_roles_and_existing_meshes() {
    let mut doc = humanoid::character("mixamorig:");
    assert!(set_part(&mut doc, 0, None, "antenna").is_err());
    assert!(set_part(&mut doc, 4, None, "skin").is_err());
    set_part(&mut doc, 0, Some(0), "hair").unwrap();
    assert!(state(&doc).parts.iter().any(|p| p.mesh == 0 && p.component == Some(0) && p.role == "hair"));
}
