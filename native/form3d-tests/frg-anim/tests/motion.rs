#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_anim::{canonical, detect, map_names, parse_bvh, range_of_motion, retarget, sample, Convention};
use frg_core::Track;
use glam::{Quat, Vec3};

const WAVE: &str = "HIERARCHY
ROOT Hips
{
  OFFSET 0 100 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT LeftUpLeg
  {
    OFFSET 10 -5 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 -45 0
    }
  }
  JOINT Spine
  {
    OFFSET 0 10 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    End Site
    {
      OFFSET 0 10 0
    }
  }
}
MOTION
Frames: 3
Frame Time: 0.0333333
0 0 0 0 0 0 0 0 0 0 0 0
0 0 5 0 0 0 0 45 0 0 0 0
0 0 10 0 0 0 0 90 0 0 0 0
";

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn conventions_are_detected_from_joint_names() {
    assert_eq!(detect(&strings(&["mixamorig:Hips", "mixamorig:Spine"])), Convention::Mixamo);
    assert_eq!(detect(&strings(&["root", "lfemur", "lhumerus"])), Convention::Cmu);
    assert_eq!(detect(&strings(&["pelvis", "spine"])), Convention::Generic);
}

#[test]
fn sided_names_map_to_their_canonical_slot() {
    assert_eq!(canonical("mixamorig:LeftForeArm", Convention::Mixamo).as_deref(), Some("leftLowerArm"));
    assert_eq!(canonical("mixamorig:RightUpLeg", Convention::Mixamo).as_deref(), Some("rightUpperLeg"));
    assert_eq!(canonical("mixamorig:Hips", Convention::Mixamo).as_deref(), Some("hips"));
}

#[test]
fn map_names_matches_across_conventions_and_uses_each_target_once() {
    let target = strings(&["mixamorig:Hips", "mixamorig:LeftUpLeg", "mixamorig:Spine"]);
    let source = strings(&["Hips", "LeftUpLeg", "Spine", "Hips"]);
    assert_eq!(map_names(&target, &source), vec![Some(0), Some(1), Some(2), None]);
}

#[test]
fn sample_interpolates_between_keys_and_holds_the_ends() {
    let half = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let track = Track { joint: "a".into(), times: vec![0.0, 1.0], rotations: vec![Quat::IDENTITY.to_array(), half.to_array()], translations: vec![[0.0; 3], [2.0, 0.0, 0.0]] };
    let (q, t) = sample(&track, 0.5).unwrap();
    assert!(q.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)) < 1e-4);
    assert!((t.unwrap() - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5);
    assert_eq!(sample(&track, -3.0).unwrap().1, Some(Vec3::ZERO));
    assert!(sample(&track, 9.0).unwrap().0.dot(half).abs() > 1.0 - 1e-6);
    assert!(sample(&Track::default(), 0.0).is_none());
}

#[test]
fn a_bvh_file_parses_its_hierarchy_frames_and_rate() {
    let motion = parse_bvh(WAVE, "wave", "test").unwrap();
    assert_eq!(motion.joints.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), vec!["Hips", "LeftUpLeg", "Spine"]);
    assert_eq!(motion.joints[1].parent, Some(0));
    assert_eq!(motion.frames, 3);
    assert!((motion.fps - 30.0).abs() < 0.01);
    assert_eq!(motion.joints[1].rest_t, [10.0, -5.0, 0.0]);
    let q = Quat::from_array(motion.rotations[1][2]);
    assert!(q.angle_between(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)) < 1e-4);
}

#[test]
fn a_broken_bvh_file_is_refused_with_a_reason() {
    assert!(parse_bvh("nonsense", "x", "t").is_err());
    assert!(parse_bvh(&WAVE.replace("Frames: 3", "Frames: 0"), "x", "t").is_err());
    assert!(parse_bvh(&WAVE.replace("0 0 10 0 0 0 0 90 0 0 0 0\n", ""), "x", "t").is_err());
    assert!(parse_bvh(&WAVE.replace("Zrotation Xrotation Yrotation\n    End", "Wrotation Xrotation Yrotation\n    End"), "x", "t").is_err());
}

#[test]
fn a_parsed_motion_retargets_onto_a_mixamo_skeleton() {
    let doc = humanoid::skeleton("mixamorig:");
    let motion = parse_bvh(WAVE, "wave", "test").unwrap();
    let out = retarget(&doc, &motion).unwrap();
    assert_eq!(out.mapped, 3);
    assert!(out.clip.tracks.iter().any(|t| t.joint == "mixamorig:LeftUpLeg"));
    assert!(out.clip.duration > 0.0);
}

#[test]
fn range_of_motion_needs_a_skeleton_and_moves_a_built_one() {
    assert!(range_of_motion(&frg_core::Document::default()).is_err());
    let clip = range_of_motion(&humanoid::skeleton("mixamorig:")).unwrap();
    assert!(!clip.tracks.is_empty());
    assert!(clip.duration > 0.0);
}
