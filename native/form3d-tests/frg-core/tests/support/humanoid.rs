#![allow(dead_code)]

use frg_core::{Document, Joint, Mesh, Node, Skeleton, SkinSet};
use glam::{Mat4, Vec3};

pub const BONES: [(&str, Option<&str>, [f32; 3]); 23] = [
    ("Hips", None, [0.0, 1.0, 0.0]),
    ("Spine", Some("Hips"), [0.0, 1.1, 0.0]),
    ("Spine1", Some("Spine"), [0.0, 1.2, 0.0]),
    ("Spine2", Some("Spine1"), [0.0, 1.3, 0.0]),
    ("Neck", Some("Spine2"), [0.0, 1.45, 0.0]),
    ("Head", Some("Neck"), [0.0, 1.55, 0.0]),
    ("HeadTop_End", Some("Head"), [0.0, 1.75, 0.0]),
    ("LeftShoulder", Some("Spine2"), [0.05, 1.4, 0.0]),
    ("LeftArm", Some("LeftShoulder"), [0.15, 1.4, 0.0]),
    ("LeftForeArm", Some("LeftArm"), [0.4, 1.4, 0.0]),
    ("LeftHand", Some("LeftForeArm"), [0.65, 1.4, 0.0]),
    ("RightShoulder", Some("Spine2"), [-0.05, 1.4, 0.0]),
    ("RightArm", Some("RightShoulder"), [-0.15, 1.4, 0.0]),
    ("RightForeArm", Some("RightArm"), [-0.4, 1.4, 0.0]),
    ("RightHand", Some("RightForeArm"), [-0.65, 1.4, 0.0]),
    ("LeftUpLeg", Some("Hips"), [0.1, 0.95, 0.0]),
    ("LeftLeg", Some("LeftUpLeg"), [0.1, 0.5, 0.0]),
    ("LeftFoot", Some("LeftLeg"), [0.1, 0.08, 0.0]),
    ("LeftToeBase", Some("LeftFoot"), [0.1, 0.0, 0.12]),
    ("RightUpLeg", Some("Hips"), [-0.1, 0.95, 0.0]),
    ("RightLeg", Some("RightUpLeg"), [-0.1, 0.5, 0.0]),
    ("RightFoot", Some("RightLeg"), [-0.1, 0.08, 0.0]),
    ("RightToeBase", Some("RightFoot"), [-0.1, 0.0, 0.12]),
];

pub fn index(name: &str) -> usize {
    BONES.iter().position(|b| b.0 == name).expect("a bone of the test humanoid")
}

pub fn skeleton(prefix: &str) -> Document {
    let mut doc = Document { name: "humanoid".into(), ..Document::default() };
    let mut joints = Vec::new();
    for (i, (name, parent, at)) in BONES.iter().enumerate() {
        let p = parent.map(index);
        let up = p.map_or(Vec3::ZERO, |p| Vec3::from(BONES[p].2));
        let local = Vec3::from(*at) - up;
        doc.nodes.push(Node { name: format!("{prefix}{name}"), parent: p, translation: local.to_array(), ..Node::default() });
        if let Some(p) = p {
            doc.nodes[p].children.push(i);
        }
        joints.push(Joint { name: format!("{prefix}{name}"), node: i, parent: p, inverse_bind: Mat4::from_translation(-Vec3::from(*at)).to_cols_array() });
    }
    doc.skeleton = Some(Skeleton { joints });
    doc
}

pub fn body() -> Mesh {
    let mut mesh = Mesh { name: "Body".into(), ..Mesh::default() };
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    let r = 0.04;
    for (j, (_, parent, at)) in BONES.iter().enumerate() {
        let Some(p) = parent.map(index) else { continue };
        let (a, b) = (Vec3::from(BONES[p].2), Vec3::from(*at));
        let axis = (b - a).normalize();
        let side = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = axis.cross(side).normalize() * r;
        let v = axis.cross(u).normalize() * r;
        let base = mesh.positions.len() as u32;
        for (end, owner) in [(a, p), (b, j)] {
            for corner in [u + v, u - v, -u - v, -u + v] {
                mesh.positions.push((end + corner).to_array());
                joints.push([owner as u16, 0, 0, 0]);
                weights.push([1.0, 0.0, 0.0, 0.0]);
            }
        }
        for k in 0..4u32 {
            let n = (k + 1) % 4;
            mesh.indices.extend_from_slice(&[base + k, base + n, base + 4 + k, base + n, base + 4 + n, base + 4 + k]);
        }
        mesh.indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2, base + 4, base + 5, base + 6, base + 4, base + 6, base + 7]);
    }
    mesh.skin = vec![SkinSet { joints, weights }];
    mesh.compute_normals();
    mesh
}

pub fn character(prefix: &str) -> Document {
    let mut doc = skeleton(prefix);
    doc.meshes.push(body());
    doc.nodes.push(Node { name: "Body".into(), meshes: vec![0], skinned: true, ..Node::default() });
    doc
}

pub fn names(doc: &Document) -> Vec<String> {
    doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default()
}
