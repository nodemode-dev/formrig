#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, Mesh};
use frg_skin::{bind, Method, Mode, Options};

fn unskinned() -> Document {
    let mut doc = humanoid::character("mixamorig:");
    doc.meshes[0].skin.clear();
    doc
}

fn dominant(mesh: &Mesh, v: usize) -> u16 {
    let set = &mesh.skin[0];
    let (k, _) = set.weights[v].iter().enumerate().fold((0, -1.0), |best, (k, w)| if *w > best.1 { (k, *w) } else { best });
    set.joints[v][k]
}

#[test]
fn method_and_mode_names_round_trip_and_unknown_names_are_none() {
    for m in [Method::Voxel, Method::Closest, Method::Hierarchy, Method::Heat] {
        assert_eq!(Method::parse(m.as_str()), Some(m));
    }
    for m in [Mode::Body, Mode::Rigid, Mode::Cloth, Mode::Hair, Mode::Ignore] {
        assert_eq!(Mode::parse(m.as_str()), Some(m));
    }
    assert_eq!(Method::parse("magic"), None);
    assert_eq!(Mode::parse("Body"), None);
}

#[test]
fn binding_needs_a_skeleton_and_a_mesh() {
    let mut empty = Document::default();
    assert!(bind(&mut empty, &Options::default()).is_err());
    let mut bones = humanoid::skeleton("mixamorig:");
    assert!(bind(&mut bones, &Options::default()).unwrap_err().contains("no mesh"));
}

#[test]
fn a_bad_part_override_is_refused() {
    let mut doc = unskinned();
    let opt = Options { parts: vec![frg_skin::Override { component: 9999, mode: Mode::Rigid, joint: None }], ..Options::default() };
    assert!(bind(&mut doc, &opt).is_err());
}

#[test]
fn closest_binding_gives_normalised_weights_within_the_cap() {
    let mut doc = unskinned();
    let opt = Options { method: Method::Closest, max_influences: 2, ..Options::default() };
    let report = bind(&mut doc, &opt).unwrap();
    assert_eq!(report.method, Method::Closest);
    let mesh = &doc.meshes[0];
    assert!(mesh.skinned());
    for v in 0..mesh.vertex_count() {
        let total: f32 = mesh.skin.iter().map(|s| s.weights[v].iter().sum::<f32>()).sum();
        assert!((total - 1.0).abs() < 1e-4, "vertex {v} sums to {total}");
    }
    assert!(mesh.influences() <= 2);
}

#[test]
fn a_vertex_beside_the_left_hand_follows_the_left_arm() {
    let mut doc = unskinned();
    bind(&mut doc, &Options { method: Method::Closest, ..Options::default() }).unwrap();
    let mesh = &doc.meshes[0];
    let v = mesh.positions.iter().position(|p| p[0] > 0.6).unwrap();
    let arm = ["LeftArm", "LeftForeArm", "LeftHand"].map(|n| humanoid::index(n) as u16);
    assert!(arm.contains(&dominant(mesh, v)));
    let w = mesh.positions.iter().position(|p| p[0] < -0.6).unwrap();
    let right = ["RightArm", "RightForeArm", "RightHand"].map(|n| humanoid::index(n) as u16);
    assert!(right.contains(&dominant(mesh, w)));
}
