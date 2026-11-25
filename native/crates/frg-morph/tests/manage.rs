#[path = "../../frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, Mesh, Morph};
use frg_morph::{duplicate, estimate_plane, list, remove, rename, reset, scale, smooth};

fn with_morph() -> Document {
    let mut doc = humanoid::character("mixamorig:");
    let n = doc.meshes[0].vertex_count();
    let positions = (0..n).map(|v| if v % 2 == 0 { [0.0, 0.01, 0.0] } else { [0.0; 3] }).collect();
    doc.meshes[0].morphs = vec![Morph { name: "smile".into(), positions, normals: Vec::new() }];
    doc.meshes[0].morph_weights = vec![0.25];
    doc
}

#[test]
fn list_reports_each_morph_with_its_weight_and_moved_vertices() {
    let doc = with_morph();
    let info = list(&doc, None).unwrap();
    assert_eq!(info.len(), 1);
    let m = &info[0].morphs[0];
    assert_eq!((m.name.as_str(), m.weight, m.edited), ("smile", 0.25, false));
    assert_eq!(m.moved, doc.meshes[0].vertex_count().div_ceil(2));
    assert!((m.max_delta - 0.01).abs() < 1e-6);
    assert_eq!(list(&doc, Some(7)).unwrap_err().code, "no_mesh");
}

#[test]
fn scaling_a_morph_multiplies_its_offsets_and_reset_brings_them_back() {
    let mut doc = with_morph();
    let before = doc.meshes[0].morphs[0].positions.clone();
    let change = scale(&mut doc, 0, "smile", 2.0, None).unwrap();
    assert_eq!(change.changed, doc.meshes[0].vertex_count().div_ceil(2));
    assert!((doc.meshes[0].morphs[0].positions[0][1] - 0.02).abs() < 1e-6);
    assert!(list(&doc, None).unwrap()[0].morphs[0].edited);
    reset(&mut doc, 0, "smile").unwrap();
    assert_eq!(doc.meshes[0].morphs[0].positions, before);
    assert_eq!(reset(&mut doc, 0, "smile").unwrap_err().code, "not_edited");
}

#[test]
fn edits_refuse_bad_arguments_and_unknown_morphs() {
    let mut doc = with_morph();
    assert_eq!(scale(&mut doc, 0, "smile", f32::INFINITY, None).unwrap_err().code, "bad_args");
    assert_eq!(smooth(&mut doc, 0, "smile", 0, None).unwrap_err().code, "bad_args");
    assert_eq!(smooth(&mut doc, 0, "smile", 201, None).unwrap_err().code, "bad_args");
    assert!(scale(&mut doc, 0, "frown", 2.0, None).is_err());
    assert!(scale(&mut doc, 3, "smile", 2.0, None).is_err());
}

#[test]
fn renaming_and_copying_refuse_a_clash_unless_asked_to_replace() {
    let mut doc = with_morph();
    assert_eq!(rename(&mut doc, None, "smile", "", false).unwrap_err().code, "bad_args");
    duplicate(&mut doc, None, "smile", "grin", false).unwrap();
    assert_eq!(doc.meshes[0].morphs.len(), 2);
    assert_eq!(doc.meshes[0].morph_weights.len(), 2);
    assert_eq!(rename(&mut doc, None, "grin", "smile", false).unwrap_err().code, "exists");
    rename(&mut doc, None, "grin", "smile", true).unwrap();
    assert_eq!(doc.meshes[0].morphs.len(), 1);
    assert_eq!(doc.meshes[0].morphs[0].name, "smile");
    remove(&mut doc, None, "smile").unwrap();
    assert!(doc.meshes[0].morphs.is_empty());
    assert!(remove(&mut doc, None, "smile").is_err());
}

#[test]
fn the_symmetry_plane_of_a_mirrored_mesh_is_found() {
    let mut mesh = Mesh::default();
    for (x, y) in [(0.1, 0.0), (0.2, 1.0), (0.05, 2.0), (0.4, 0.5)] {
        mesh.positions.push([0.3 + x, y, 0.0]);
        mesh.positions.push([0.3 - x, y, 0.0]);
    }
    assert!((estimate_plane(&mesh) - 0.3).abs() < 0.01);
    assert_eq!(estimate_plane(&Mesh::default()), 0.0);
}
