#[path = "support/humanoid.rs"]
mod humanoid;

use frg_core::{Document, Mesh, Node, Side, SkinSet, Stage, TemplateKind, Units};

#[test]
fn a_built_character_validates_measures_in_metres_and_has_one_skeleton_root() {
    let mut doc = humanoid::character("mixamorig:");
    assert!(doc.validate().is_ok());
    assert!((doc.extent() - 1.75).abs() < 1e-4);
    doc.detect_units();
    assert_eq!(doc.units.name, "m");
    assert_eq!(doc.roots(), vec![0, humanoid::BONES.len()]);
    assert_eq!(doc.meshes[0].influences(), 1);
}

fn node(name: &str, parent: Option<usize>, translation: [f32; 3]) -> Node {
    Node { name: name.into(), parent, translation, ..Node::default() }
}

#[test]
fn unit_names_map_to_their_metre_factors_and_unknown_names_to_none() {
    assert_eq!(Units::factor_of("cm"), Some(0.01));
    assert_eq!(Units::factor_of("ft"), Some(0.3048));
    assert_eq!(Units::factor_of("yard"), None);
    assert!(Units::named("parsec", "user").is_none());
    assert_eq!(Units::named("mm", "declared").unwrap().metres_per_unit, 0.001);
}

#[test]
fn a_custom_factor_that_equals_a_named_unit_takes_its_name() {
    assert_eq!(Units::custom(0.0254, "user").name, "in");
    assert_eq!(Units::custom(0.5, "user").name, "custom");
}

#[test]
fn units_are_detected_from_the_extent() {
    assert_eq!(Units::detect(1.8).name, "m");
    assert_eq!(Units::detect(180.0).name, "cm");
    assert_eq!(Units::detect(1800.0).name, "mm");
    assert_eq!(Units::detect(1800.0).source, "detected");
}

#[test]
fn unit_state_round_trips_and_refuses_a_bad_factor() {
    let u = Units::named("cm", "declared").unwrap();
    assert_eq!(Units::from_state(&u.state()), Some(u));
    assert!(Units::from_state(&serde_json::json!({"name": "cm", "metres_per_unit": 0.0})).is_none());
    assert!(Units::from_state(&serde_json::json!({"name": "cm", "metres_per_unit": -1.0})).is_none());
    let odd = Units::from_state(&serde_json::json!({"name": "furlong", "metres_per_unit": 2.0, "source": "elsewhere"})).unwrap();
    assert_eq!((odd.name.as_str(), odd.source.as_str()), ("custom", "user"));
}

#[test]
fn world_matrices_compose_parent_translations() {
    let doc = Document { nodes: vec![node("root", None, [1.0, 0.0, 0.0]), node("child", Some(0), [0.0, 2.0, 0.0]), node("leaf", Some(1), [0.0, 0.0, 3.0])], ..Document::default() };
    let world = doc.world_matrices();
    assert_eq!(world[2].w_axis.truncate().to_array(), [1.0, 2.0, 3.0]);
    assert_eq!(doc.roots(), vec![0]);
    assert!(!doc.is_empty());
}

#[test]
fn bounds_place_an_unskinned_mesh_by_its_node_and_an_empty_document_has_none() {
    let mut doc = Document::default();
    assert!(doc.bounds().is_none());
    assert_eq!(doc.extent(), 0.0);
    doc.meshes = vec![Mesh { positions: vec![[0.0, 0.0, 0.0], [1.0, 2.0, 0.0]], ..Mesh::default() }];
    doc.nodes = vec![Node { meshes: vec![0], translation: [10.0, 0.0, 0.0], ..Node::default() }];
    let b = doc.bounds().unwrap();
    assert_eq!(b.min, [10.0, 0.0, 0.0]);
    assert_eq!(b.max, [11.0, 2.0, 0.0]);
    assert_eq!(doc.extent(), 2.0);
}

#[test]
fn validate_refuses_an_index_outside_the_vertices_and_a_node_pointing_outside() {
    let mut doc = Document { meshes: vec![Mesh { positions: vec![[0.0; 3]; 3], indices: vec![0, 1, 3], ..Mesh::default() }], ..Document::default() };
    assert!(doc.validate().is_err());
    doc.meshes[0].indices = vec![0, 1, 2];
    assert!(doc.validate().is_ok());
    doc.nodes = vec![Node { meshes: vec![4], ..Node::default() }];
    assert!(doc.validate().is_err());
}

#[test]
fn normalize_weights_makes_each_vertex_sum_to_one_and_counts_influences() {
    let mut mesh = Mesh {
        positions: vec![[0.0; 3]; 2],
        skin: vec![SkinSet { joints: vec![[0, 1, 0, 0]; 2], weights: vec![[2.0, 2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]] }],
        ..Mesh::default()
    };
    mesh.normalize_weights();
    assert_eq!(mesh.skin[0].weights[0], [0.5, 0.5, 0.0, 0.0]);
    assert_eq!(mesh.skin[0].weights[1], [0.0; 4]);
    assert_eq!(mesh.influences(), 2);
    assert!(mesh.skinned());
}

#[test]
fn compute_normals_points_along_the_face_normal() {
    let mut mesh = Mesh { positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], indices: vec![0, 1, 2], ..Mesh::default() };
    mesh.compute_normals();
    assert_eq!(mesh.normals, vec![[0.0, 0.0, 1.0]; 3]);
    assert_eq!(mesh.triangle_count(), 1);
}

#[test]
fn stage_side_and_template_names_round_trip() {
    for stage in [Stage::None, Stage::Markers, Stage::Skeleton, Stage::Bound] {
        assert_eq!(Stage::parse(stage.as_str()), stage);
    }
    assert_eq!(Stage::parse("nonsense"), Stage::None);
    assert_eq!(Side::parse("left"), Side::Left);
    assert_eq!(Side::parse("LEFT"), Side::Center);
    for kind in TemplateKind::ALL {
        assert_eq!(TemplateKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(TemplateKind::parse("dragon"), None);
}
