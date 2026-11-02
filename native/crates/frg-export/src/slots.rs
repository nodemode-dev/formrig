use std::collections::BTreeMap;

use frg_core::Document;
use glam::{Mat4, Vec3};

pub fn slot_map(doc: &Document) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = frg_convert::canonical_map(doc).into_iter().map(|(joint, slot)| (slot, joint)).collect();
    let state = frg_io::vrm_state(doc);
    if let Some(bones) = state.pointer("/humanoid/bones").and_then(|b| b.as_object()) {
        for (slot, name) in bones {
            if let Some(n) = name.as_str() {
                map.entry(slot.clone()).or_insert_with(|| n.to_string());
            }
        }
    }
    map
}

pub fn joint_position(doc: &Document, world: &[Mat4], name: &str) -> Option<Vec3> {
    let joint = doc.skeleton.as_ref()?.joints.iter().find(|j| j.name == name)?;
    world.get(joint.node).map(|m| m.w_axis.truncate())
}
