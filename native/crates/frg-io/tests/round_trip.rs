#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use std::path::PathBuf;

use frg_io::{import_file, open_project, save_project, to_bvh, to_glb};

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("frg-io-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_project_saves_and_opens_with_its_skeleton_skin_name_and_units() {
    let mut doc = humanoid::character("mixamorig:");
    doc.name = "Hero".into();
    doc.units = frg_core::Units::named("cm", "user").unwrap();
    let bytes = save_project(&doc, "0.0.0-test").unwrap();
    let back = open_project(bytes).unwrap();
    assert_eq!(back.name, "Hero");
    assert_eq!(humanoid::names(&back), humanoid::names(&doc));
    assert_eq!(back.meshes[0].vertex_count(), doc.meshes[0].vertex_count());
    assert!(back.meshes[0].skinned());
    assert_eq!(back.units.name, "cm");
    assert_eq!(back.source_format.as_deref(), Some("frig"));
}

#[test]
fn opening_refuses_bytes_that_are_not_a_project() {
    assert!(open_project(b"not a zip at all".to_vec()).is_err());
    assert!(open_project(Vec::new()).is_err());
}

#[test]
fn a_glb_written_from_a_character_imports_back_with_the_same_joints() {
    let doc = humanoid::character("mixamorig:");
    let bytes = to_glb(&doc).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    let dir = Scratch::new("glb");
    let path = dir.0.join("hero.glb");
    std::fs::write(&path, &bytes).unwrap();
    let back = import_file(path.to_str().unwrap()).unwrap();
    assert_eq!(humanoid::names(&back), humanoid::names(&doc));
    assert_eq!(back.meshes[0].triangle_count(), doc.meshes[0].triangle_count());
    let world = back.world_matrices();
    let hand = back.skeleton.as_ref().unwrap().joints[humanoid::index("LeftHand")].node;
    assert!((world[hand].w_axis.truncate() - glam::Vec3::new(0.65, 1.4, 0.0)).length() < 1e-4);
}

#[test]
fn import_refuses_a_missing_file_and_an_unknown_extension() {
    let dir = Scratch::new("bad");
    assert!(import_file(dir.0.join("nothing.glb").to_str().unwrap()).is_err());
    let odd = dir.0.join("model.xyz");
    std::fs::write(&odd, b"data").unwrap();
    assert!(import_file(odd.to_str().unwrap()).is_err());
}

#[test]
fn bvh_export_writes_every_joint_and_reads_back() {
    let doc = humanoid::skeleton("mixamorig:");
    let (text, _) = to_bvh(&doc, None, "cm", "ZXY", None).unwrap();
    assert!(text.starts_with("HIERARCHY"));
    let motion = frg_anim::parse_bvh(&text, "back", "test").unwrap();
    assert!(motion.joints.len() >= humanoid::BONES.len() - 1);
    assert!(motion.joints.iter().any(|j| j.name.ends_with("LeftForeArm")));
}

#[test]
fn bvh_export_refuses_a_bad_unit_order_or_clip_and_an_empty_document() {
    let doc = humanoid::skeleton("mixamorig:");
    assert!(to_bvh(&doc, None, "km", "ZXY", None).is_err());
    assert!(to_bvh(&doc, None, "cm", "QQQ", None).is_err());
    assert!(to_bvh(&doc, Some(3), "cm", "ZXY", None).is_err());
    assert!(to_bvh(&frg_core::Document::default(), None, "cm", "ZXY", None).is_err());
}
