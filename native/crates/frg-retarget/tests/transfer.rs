#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_anim::{Motion, SrcJoint};
use frg_retarget::twist::{swing_twist, twist_degrees};
use frg_retarget::{chain_names, resample, retarget, set_enabled, set_override, Options};
use glam::{DQuat, DVec3, Quat};

fn walk(frames: usize, fps: f32) -> Motion {
    let joint = |name: &str, parent: Option<usize>, t: [f32; 3]| SrcJoint { name: name.into(), parent, rest_t: t, rest_q: [0.0, 0.0, 0.0, 1.0], rest_s: [1.0; 3] };
    let joints = vec![
        joint("Hips", None, [0.0, 1.0, 0.0]),
        joint("Spine", Some(0), [0.0, 0.1, 0.0]),
        joint("LeftUpLeg", Some(0), [0.1, -0.05, 0.0]),
        joint("LeftLeg", Some(2), [0.0, -0.45, 0.0]),
        joint("LeftFoot", Some(3), [0.0, -0.42, 0.0]),
        joint("RightUpLeg", Some(0), [-0.1, -0.05, 0.0]),
        joint("RightLeg", Some(5), [0.0, -0.45, 0.0]),
        joint("RightFoot", Some(6), [0.0, -0.42, 0.0]),
    ];
    let mut m = Motion::new("walk", "test", fps, joints, frames);
    for j in 0..m.joints.len() {
        m.rotations[j] = (0..frames).map(|f| if j == 2 { Quat::from_rotation_x(f as f32 * 0.05).to_array() } else { [0.0, 0.0, 0.0, 1.0] }).collect();
    }
    m.translations[0] = (0..frames).map(|f| [0.0, 1.0, f as f32 * 0.02]).collect();
    m
}

#[test]
fn swing_and_twist_recompose_the_rotation_and_the_twist_keeps_its_angle() {
    let axis = DVec3::Y;
    let q = DQuat::from_rotation_x(0.4) * DQuat::from_rotation_y(0.9);
    let (swing, twist) = swing_twist(q, axis);
    assert!((swing * twist).angle_between(q) < 1e-9);
    assert!(((swing * DVec3::Y).dot(DVec3::Y) - (q * DVec3::Y).dot(DVec3::Y)).abs() < 1e-9);
    assert!((twist_degrees(twist, axis) - 0.9f64.to_degrees()).abs() < 1e-6);
    let (s, t) = swing_twist(DQuat::from_rotation_y(-0.5), axis);
    assert!(s.angle_between(DQuat::IDENTITY) < 1e-9);
    assert!((twist_degrees(t, axis) + 0.5f64.to_degrees()).abs() < 1e-6);
}

#[test]
fn resampling_changes_the_frame_count_and_keeps_the_ends() {
    let m = walk(31, 30.0);
    let r = resample(&m, 60.0);
    assert_eq!(r.frames, 61);
    assert_eq!(r.fps, 60.0);
    assert_eq!(r.translations[0][60], m.translations[0][30]);
    assert!((r.translations[0][1][2] - 0.01).abs() < 1e-6);
    assert_eq!(resample(&m, 30.0).frames, 31);
    assert_eq!(resample(&m, 0.0).frames, 31);
}

#[test]
fn chains_can_be_switched_off_and_overridden_only_with_known_names() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let chains = chain_names();
    assert!(chains.iter().any(|c| c == "tail"));
    assert!(set_enabled(&mut doc, "wings", false).is_err());
    set_enabled(&mut doc, &chains[0], false).unwrap();
    assert!(doc.ext["retarget"]["disabled"].as_array().unwrap().iter().any(|c| c == chains[0].as_str()));
    set_enabled(&mut doc, &chains[0], true).unwrap();
    assert!(doc.ext["retarget"]["disabled"].as_array().unwrap().is_empty());
    assert!(set_override(&mut doc, &chains[0], Some(vec!["nobody".into()])).is_err());
    set_override(&mut doc, &chains[0], Some(vec!["mixamorig:Spine".into()])).unwrap();
    set_override(&mut doc, &chains[0], None).unwrap();
    assert!(doc.ext["retarget"]["chains"].as_object().unwrap().is_empty());
}

#[test]
fn a_motion_retargets_onto_a_skeleton_with_one_track_per_mapped_joint() {
    let doc = humanoid::skeleton("mixamorig:");
    let out = retarget(&doc, &walk(31, 30.0), &Options::default()).unwrap();
    assert!(out.report.mapped >= 8);
    assert!(out.clip.tracks.iter().any(|t| t.joint == "mixamorig:LeftUpLeg"));
    assert!((out.clip.duration - 1.0).abs() < 1e-3);
    assert!(out.clip.tracks.iter().all(|t| t.rotations.iter().all(|q| q.iter().all(|x| x.is_finite()))));
}

#[test]
fn retargeting_refuses_a_document_without_a_skeleton() {
    assert!(retarget(&frg_core::Document::default(), &walk(5, 30.0), &Options::default()).is_err());
}
