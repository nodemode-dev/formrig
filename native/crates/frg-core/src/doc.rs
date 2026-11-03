use glam::{Mat4, Quat, Vec3};

use crate::{Mat, Mesh};

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub name: String,
    pub mime: String,
    pub bytes: std::sync::Arc<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub base_tex: Option<usize>,
    pub normal_tex: Option<usize>,
    pub emissive_tex: Option<usize>,
    pub occlusion_tex: Option<usize>,
    pub metal_rough_tex: Option<usize>,
    pub specular_color_tex: Option<usize>,
}

impl Default for Material {
    fn default() -> Self {
        Material { name: String::new(), base_color: [0.8, 0.8, 0.8, 1.0], emissive: [0.0; 3], base_tex: None, normal_tex: None, emissive_tex: None, occlusion_tex: None, metal_rough_tex: None, specular_color_tex: None }
    }
}

impl Material {
    pub fn texture_slots(&self) -> [(&'static str, Option<usize>); 5] {
        [("base_color", self.base_tex), ("normal", self.normal_tex), ("emissive", self.emissive_tex), ("occlusion", self.occlusion_tex), ("metallic_roughness", self.metal_rough_tex)]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub meshes: Vec<usize>,
    pub skinned: bool,
}

impl Default for Node {
    fn default() -> Self {
        Node { name: String::new(), parent: None, children: Vec::new(), translation: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], meshes: Vec::new(), skinned: false }
    }
}

impl Node {
    pub fn local_matrix(&self) -> Mat4 {
        let q = Quat::from_array(self.rotation);
        let q = if q.length_squared() > 0.0 { q.normalize() } else { Quat::IDENTITY };
        Mat4::from_scale_rotation_translation(Vec3::from(self.scale), q, Vec3::from(self.translation))
    }

    pub fn set_matrix(&mut self, m: Mat4) {
        let (s, r, t) = m.to_scale_rotation_translation();
        self.scale = s.to_array();
        self.rotation = r.to_array();
        self.translation = t.to_array();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    pub name: String,
    pub node: usize,
    pub parent: Option<usize>,
    pub inverse_bind: Mat,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skeleton {
    pub joints: Vec<Joint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub name: String,
    pub path: Option<String>,
    pub source_format: Option<String>,
    pub dirty: bool,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    pub meshes: Vec<Mesh>,
    pub nodes: Vec<Node>,
    pub skeleton: Option<Skeleton>,
    pub warnings: Vec<String>,
    pub rig: crate::Rig,
    pub clips: Vec<crate::Clip>,
    pub skin_locks: Vec<usize>,
    pub ext: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Document {
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty() && self.nodes.is_empty()
    }

    pub fn roots(&self) -> Vec<usize> {
        self.nodes.iter().enumerate().filter(|(_, n)| n.parent.is_none()).map(|(i, _)| i).collect()
    }

    pub fn world_matrices(&self) -> Vec<Mat4> {
        let mut out: Vec<Option<Mat4>> = vec![None; self.nodes.len()];
        for start in 0..self.nodes.len() {
            let mut chain = Vec::new();
            let mut at = Some(start);
            while let Some(i) = at {
                if out[i].is_some() || chain.len() > self.nodes.len() {
                    break;
                }
                chain.push(i);
                at = self.nodes[i].parent;
            }
            for i in chain.into_iter().rev() {
                let up = self.nodes[i].parent.and_then(|p| out[p]).unwrap_or(Mat4::IDENTITY);
                out[i] = Some(up * self.nodes[i].local_matrix());
            }
        }
        out.into_iter().map(|m| m.unwrap_or(Mat4::IDENTITY)).collect()
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let world = self.world_matrices();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut grow = |p: Vec3| {
            min = min.min(p);
            max = max.max(p);
        };
        let mut placed = vec![false; self.meshes.len()];
        for (ni, node) in self.nodes.iter().enumerate() {
            for mi in &node.meshes {
                let Some(mesh) = self.meshes.get(*mi) else { continue };
                placed[*mi] = true;
                let m = if mesh.skinned() { Mat4::IDENTITY } else { world[ni] };
                mesh.positions.iter().for_each(|p| grow(m.transform_point3(Vec3::from(*p))));
            }
        }
        for (mi, mesh) in self.meshes.iter().enumerate() {
            if !placed[mi] {
                mesh.positions.iter().for_each(|p| grow(Vec3::from(*p)));
            }
        }
        if min.x > max.x {
            return None;
        }
        Some(Bounds { min: min.to_array(), max: max.to_array() })
    }

    pub fn validate(&self) -> Result<(), String> {
        for mesh in &self.meshes {
            mesh.valid()?;
        }
        let n = self.nodes.len();
        for node in &self.nodes {
            if node.parent.is_some_and(|p| p >= n) || node.children.iter().any(|c| *c >= n) || node.meshes.iter().any(|m| *m >= self.meshes.len()) {
                return Err(format!("node {} points outside the document", node.name));
            }
        }
        if let Some(skeleton) = &self.skeleton {
            let count = skeleton.joints.len();
            if skeleton.joints.iter().any(|j| j.node >= n || j.parent.is_some_and(|p| p >= count)) {
                return Err("a joint points outside the document".into());
            }
            for mesh in &self.meshes {
                if mesh.skin.iter().any(|s| s.joints.iter().any(|j| j.iter().any(|x| *x as usize >= count))) {
                    return Err(format!("mesh {} uses a joint the skeleton does not have", mesh.name));
                }
            }
        } else if self.meshes.iter().any(|m| m.skinned()) {
            return Err("a skinned mesh has no skeleton".into());
        }
        Ok(())
    }
}
