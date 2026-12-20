use frg_analyze::{check, fix_degenerate, fix_merge, fix_origin, fix_scale, unit_factor};
use frg_core::{Document, Mesh};

fn boxed(size: [f32; 3], lift: f32) -> Document {
    let [x, y, z] = size;
    let mut mesh = Mesh { name: "box".into(), ..Mesh::default() };
    for k in 0..8 {
        let p = [if k & 1 == 0 { -x / 2.0 } else { x / 2.0 }, if k & 2 == 0 { lift } else { lift + y }, if k & 4 == 0 { -z / 2.0 } else { z / 2.0 }];
        mesh.positions.push(p);
    }
    mesh.indices = vec![0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5];
    mesh.compute_normals();
    Document { meshes: vec![mesh], ..Document::default() }
}

#[test]
fn unit_factors_cover_the_named_units_only() {
    assert_eq!(unit_factor("cm"), Some(0.01));
    assert_eq!(unit_factor("in"), Some(0.0254));
    assert_eq!(unit_factor("furlong"), None);
}

#[test]
fn a_closed_box_has_no_open_edges_and_a_missing_face_opens_some() {
    let doc = boxed([0.5, 1.8, 0.3], 0.0);
    let report = check(&doc);
    assert_eq!(report.open_edges, 0);
    assert_eq!(report.degenerate, 0);
    assert!((report.height_m - 1.8).abs() < 1e-4);
    let mut open = doc.clone();
    open.meshes[0].indices.truncate(33);
    assert!(check(&open).open_edges > 0);
}

#[test]
fn scaling_refuses_a_bad_factor_and_a_no_op_and_scales_a_centimetre_model() {
    let doc = boxed([50.0, 180.0, 30.0], 0.0);
    assert_eq!(fix_scale(&doc, Some(0.0)).unwrap_err().code, "bad_args");
    assert_eq!(fix_scale(&doc, Some(f32::NAN)).unwrap_err().code, "bad_args");
    assert_eq!(fix_scale(&doc, Some(1.0)).unwrap_err().code, "no_change");
    let scaled = fix_scale(&doc, Some(0.01)).unwrap();
    assert!((check(&scaled).height_m - 1.8).abs() < 1e-4);
    assert_eq!(doc.meshes[0].positions[7], [25.0, 180.0, 15.0]);
}

#[test]
fn duplicate_vertices_are_merged_once_and_then_there_is_nothing_to_merge() {
    let mut doc = boxed([1.0, 2.0, 1.0], 0.0);
    let copy = doc.meshes[0].positions[7];
    doc.meshes[0].positions.push(copy);
    doc.meshes[0].normals.push([0.0, 1.0, 0.0]);
    let last = doc.meshes[0].indices.len() - 1;
    doc.meshes[0].indices[last] = 8;
    assert!(check(&doc).duplicate_vertices > 0);
    let merged = fix_merge(&doc).unwrap();
    assert_eq!(merged.meshes[0].positions.len(), 8);
    assert!(merged.meshes[0].indices.iter().all(|i| *i < 8));
    assert_eq!(fix_merge(&merged).unwrap_err().code, "no_change");
}

#[test]
fn degenerate_triangles_are_removed() {
    let mut doc = boxed([1.0, 2.0, 1.0], 0.0);
    doc.meshes[0].indices.extend_from_slice(&[0, 0, 1]);
    let fixed = fix_degenerate(&doc).unwrap();
    assert_eq!(fixed.meshes[0].indices.len(), 36);
    assert_eq!(fix_degenerate(&fixed).unwrap_err().code, "no_change");
}

#[test]
fn a_floating_model_is_moved_onto_the_origin() {
    let doc = boxed([0.5, 1.8, 0.3], 2.0);
    let moved = fix_origin(&doc).unwrap();
    let after = check(&moved).origin_offset;
    assert!(after.iter().all(|v| v.abs() < 1e-4), "{after:?}");
    assert_eq!(fix_origin(&moved).unwrap_err().code, "no_change");
}
