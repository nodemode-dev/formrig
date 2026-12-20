use frg_facefit::geom::{adjacency, boundary_flags, closest_on_triangle, edges, on_boundary, tri_normals};
use frg_facefit::look::weights;
use frg_facefit::mappings::{defaults, from_override, parse};
use frg_facefit::template::template;
use glam::Vec3;
use serde_json::json;

const A: Vec3 = Vec3::new(0.0, 0.0, 0.0);
const B: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const C: Vec3 = Vec3::new(0.0, 1.0, 0.0);

#[test]
fn the_closest_point_is_inside_on_an_edge_or_at_a_corner() {
    let (p, bary) = closest_on_triangle(Vec3::new(0.25, 0.25, 3.0), A, B, C);
    assert!((p - Vec3::new(0.25, 0.25, 0.0)).length() < 1e-6);
    assert!((bary[0] - 0.5).abs() < 1e-6 && (bary[1] - 0.25).abs() < 1e-6);
    assert_eq!(closest_on_triangle(Vec3::new(-1.0, -1.0, 0.0), A, B, C), (A, [1.0, 0.0, 0.0]));
    assert_eq!(closest_on_triangle(Vec3::new(5.0, -1.0, 0.0), A, B, C).0, B);
    let (edge, w) = closest_on_triangle(Vec3::new(0.5, -2.0, 0.0), A, B, C);
    assert!((edge - Vec3::new(0.5, 0.0, 0.0)).length() < 1e-6);
    assert_eq!(w[2], 0.0);
}

#[test]
fn edges_are_shared_once_and_open_edges_are_flagged() {
    let tris = [[0, 1, 2], [2, 1, 3]];
    assert_eq!(edges(&tris).len(), 5);
    let adj = adjacency(4, &tris);
    assert_eq!(adj[1].len(), 3);
    let flags = boundary_flags(&tris);
    assert_eq!(flags[0], [false, true, true]);
    assert!(on_boundary(&flags[0], &[0.5, 0.0, 0.5]));
    assert!(!on_boundary(&flags[0], &[0.0, 0.5, 0.5]));
    assert_eq!(tri_normals(&[A, B, C], &[[0, 1, 2]]), vec![Vec3::Z]);
}

#[test]
fn eye_look_weights_scale_with_the_angle_up_to_the_range() {
    let ranges = [(20.0, 1.0); 4];
    assert_eq!(weights(10.0, 0.0, ranges), [0.0, 0.0, 0.5, 0.0]);
    assert_eq!(weights(-40.0, 0.0, ranges), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(weights(0.0, -5.0, ranges), [0.25, 0.0, 0.0, 0.0]);
    assert_eq!(weights(0.0, 20.0, [(20.0, 1.0), (20.0, 0.5), (20.0, 1.0), (20.0, 1.0)]), [0.0, 0.5, 0.0, 0.0]);
}

#[test]
fn the_bundled_mappings_name_52_arkit_shapes_and_every_reference_resolves() {
    let m = defaults();
    assert_eq!(m.arkit.len(), 52);
    for w in m.visemes.values().chain(m.vrm_presets.values()) {
        assert!(w.keys().all(|k| m.arkit.contains(k)));
    }
    for w in m.rhubarb.values() {
        assert!(w.keys().all(|k| m.visemes.contains_key(k)));
    }
}

#[test]
fn a_bad_mapping_override_is_refused_and_falls_back_to_the_defaults() {
    let mut bad: serde_json::Value = serde_json::from_str(frg_facefit::mappings::DEFAULT_JSON).unwrap();
    bad["visemes"]["aa"] = json!({"notAShape": 1.0});
    assert!(parse(&bad.to_string()).unwrap_err().contains("notAShape"));
    assert_eq!(from_override(Some(&bad)).visemes, defaults().visemes);
    assert!(parse("{}").is_err());
}

#[test]
fn the_face_template_is_consistent() {
    let t = template();
    assert!(!t.verts.is_empty() && !t.tris.is_empty());
    let n = t.verts.len() as u32;
    assert!(t.tris.iter().all(|tri| tri.iter().all(|i| *i < n)));
    assert_eq!(t.mirror.len(), t.verts.len());
    assert!(t.mirror.iter().all(|m| *m < n));
    assert!(t.landmarks.iter().all(|(_, v)| *v < n));
}
