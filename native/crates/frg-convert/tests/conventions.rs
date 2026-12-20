#[path = "../../../form3d-tests/frg-core/tests/support/humanoid.rs"]
mod humanoid;

use frg_convert::{canonical_map, canonical_slots, clear_map, detect, rename, set_map, tables};

#[test]
fn the_canonical_slots_hold_the_body_both_hands_and_every_required_name() {
    let slots = canonical_slots();
    assert_eq!(slots.len(), 55);
    assert!(tables::required().iter().all(|r| tables::is_slot(r)));
    assert!(tables::is_slot("leftThumbMetacarpal"));
    assert!(!tables::is_slot("leftThumbIntermediate"));
}

#[test]
fn norm_keeps_only_lower_case_letters_and_digits() {
    assert_eq!(tables::norm("mixamorig:Left_Arm-01"), "mixamorigleftarm01");
}

#[test]
fn spine_chains_spread_chest_and_upper_chest_over_long_chains() {
    assert_eq!(tables::chain_slots("spine", 2), vec!["spine", "chest"]);
    assert_eq!(tables::chain_slots("spine", 5), vec!["spine", "", "chest", "", "upperChest"]);
    assert_eq!(tables::chain_slots("neck", 2), vec!["neck", ""]);
    assert!(tables::chain_slots("spine", 0).is_empty());
}

#[test]
fn every_convention_names_every_required_slot_and_reads_its_own_names_back() {
    assert!(!tables::tables().is_empty());
    for table in tables::tables() {
        for slot in tables::required() {
            let name = tables::name_for(table, slot).unwrap_or_else(|| panic!("{} names no {}", table.conv.id, slot));
            let base = tables::strip_prefix(table.conv, &name).unwrap_or(&name);
            assert!(table.lookup.contains_key(&tables::norm(base)) || table.lookup.contains_key(&tables::norm(&name)), "{} cannot read {}", table.conv.id, name);
        }
    }
}

#[test]
fn a_mixamo_skeleton_is_detected_with_every_required_slot() {
    let doc = humanoid::skeleton("mixamorig:");
    let found = detect(&doc);
    assert_eq!(found.convention, "mixamo");
    assert!(found.missing.is_empty(), "{:?}", found.missing);
    let map = canonical_map(&doc);
    assert_eq!(map.get("mixamorig:LeftForeArm").map(String::as_str), Some("leftLowerArm"));
    assert_eq!(map.get("mixamorig:Hips").map(String::as_str), Some("hips"));
}

#[test]
fn renaming_to_another_convention_renames_joints_and_nodes_and_keeps_the_mapping() {
    let mut doc = humanoid::skeleton("mixamorig:");
    let said = rename(&mut doc, "ue5").unwrap();
    assert!(said["renamed"].as_u64().unwrap() >= 15);
    let names = humanoid::names(&doc);
    assert!(names.contains(&"pelvis".to_string()));
    assert!(names.contains(&"lowerarm_l".to_string()));
    assert_eq!(doc.nodes[humanoid::index("LeftForeArm")].name, "lowerarm_l");
    assert_eq!(detect(&doc).convention, "ue5");
}

#[test]
fn renaming_refuses_an_unknown_convention_and_an_empty_document() {
    let mut doc = humanoid::skeleton("mixamorig:");
    assert!(rename(&mut doc, "nobody").is_err());
    assert!(rename(&mut frg_core::Document::default(), "ue5").is_err());
}

#[test]
fn a_user_mapping_moves_a_slot_and_clearing_it_restores_detection() {
    let mut doc = humanoid::skeleton("mixamorig:");
    assert!(set_map(&mut doc, "mixamorig:Spine", Some("notaslot")).is_err());
    assert!(set_map(&mut doc, "nobody", Some("hips")).is_err());
    let said = set_map(&mut doc, "mixamorig:Spine", Some("hips")).unwrap();
    assert_eq!(said["displaced"], "mixamorig:Hips");
    let map = canonical_map(&doc);
    assert_eq!(map.get("mixamorig:Spine").map(String::as_str), Some("hips"));
    assert!(!map.contains_key("mixamorig:Hips"));
    clear_map(&mut doc, None).unwrap();
    assert_eq!(canonical_map(&doc).get("mixamorig:Hips").map(String::as_str), Some("hips"));
}
