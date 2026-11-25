use frg_ai::{canonical_of, parents_first, parse, parse_joints, parse_weight_sets, JointIn, MAX_JOINTS};
use serde_json::json;

fn joint(name: &str, parent: Option<&str>) -> JointIn {
    JointIn { name: name.into(), parent: parent.map(str::to_string), position: [0.0; 3] }
}

#[test]
fn joints_parse_with_optional_parents_and_finite_positions() {
    let out = parse_joints(&json!([{"name": "Hips", "position": [0, 1, 0]}, {"name": "Spine", "parent": "Hips", "position": [0, 1.1, 0]}])).unwrap();
    assert_eq!(out[1], JointIn { name: "Spine".into(), parent: Some("Hips".into()), position: [0.0, 1.1, 0.0] });
    assert_eq!(out[0].parent, None);
}

#[test]
fn malformed_joints_are_refused() {
    assert!(parse_joints(&json!([])).is_err());
    assert!(parse_joints(&json!({"name": "a"})).is_err());
    assert!(parse_joints(&json!([{"name": "", "position": [0, 0, 0]}])).is_err());
    assert!(parse_joints(&json!([{"name": "a", "position": [0, 0]}])).is_err());
    assert!(parse_joints(&json!([{"name": "a", "parent": 3, "position": [0, 0, 0]}])).is_err());
    let many: Vec<_> = (0..=MAX_JOINTS).map(|i| json!({"name": format!("j{i}"), "position": [0, 0, 0]})).collect();
    assert!(parse_joints(&json!(many)).is_err());
}

#[test]
fn parents_come_before_children_whatever_the_input_order() {
    let joints = vec![joint("hand", Some("arm")), joint("arm", Some("root")), joint("root", None)];
    assert_eq!(parents_first(&joints).unwrap(), vec![2, 1, 0]);
}

#[test]
fn duplicate_names_unknown_parents_and_cycles_are_refused() {
    assert!(parents_first(&[joint("a", None), joint("a", None)]).unwrap_err().contains("a appears twice"));
    assert!(parents_first(&[joint("a", Some("ghost"))]).unwrap_err().contains("ghost"));
    assert!(parents_first(&[joint("a", Some("b")), joint("b", Some("a"))]).is_err());
}

#[test]
fn weight_rows_drop_zero_and_negative_weights_and_reject_two_sets_for_one_mesh() {
    let (first, rest) = parse_weight_sets(&json!({"rows": [[0, "a", 0.5], [1, "a", 0.0], [2, "a", -1.0]]})).unwrap();
    assert_eq!(first.unwrap().rows, vec![(0, "a".to_string(), 0.5)]);
    assert!(rest.is_empty());
    assert!(parse_weight_sets(&json!([{"mesh": 0, "rows": []}, {"mesh": 0, "rows": []}])).is_err());
    assert!(parse_weight_sets(&json!({"rows": [[0, "a"]]})).is_err());
    let (a, b) = parse_weight_sets(&json!([{"mesh": 0, "rows": []}, {"mesh": 1, "rows": []}])).unwrap();
    assert_eq!((a.unwrap().mesh, b[0].mesh), (0, 1));
}

#[test]
fn the_whole_input_defaults_its_source_and_accepts_only_four_or_eight_influences() {
    let joints = json!([{"name": "Hips", "position": [0, 1, 0]}]);
    let input = parse(&json!({"joints": joints})).unwrap();
    assert_eq!((input.source.as_str(), input.max_influences), ("external", 4));
    assert_eq!(parse(&json!({"joints": joints, "max_influences": 8})).unwrap().max_influences, 8);
    assert!(parse(&json!({"joints": joints, "max_influences": 6})).is_err());
    assert!(parse(&json!({})).is_err());
    let long = "x".repeat(200);
    assert_eq!(parse(&json!({"joints": joints, "source": long})).unwrap().source.len(), 64);
}

#[test]
fn canonical_names_are_read_from_a_named_joint_list() {
    let joints = parse_joints(&json!([
        {"name": "mixamorig:Hips", "position": [0, 1, 0]},
        {"name": "mixamorig:Spine", "parent": "mixamorig:Hips", "position": [0, 1.1, 0]},
        {"name": "mixamorig:LeftUpLeg", "parent": "mixamorig:Hips", "position": [0.1, 0.95, 0]},
        {"name": "mixamorig:LeftLeg", "parent": "mixamorig:LeftUpLeg", "position": [0.1, 0.5, 0]}
    ])).unwrap();
    let map = canonical_of(&joints).unwrap();
    assert_eq!(map.get("mixamorig:Hips").map(String::as_str), Some("hips"));
    assert_eq!(map.get("mixamorig:LeftLeg").map(String::as_str), Some("leftLowerLeg"));
}
