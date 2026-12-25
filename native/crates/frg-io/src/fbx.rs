use std::collections::HashMap;

use frg_core::{Document, Joint, Material, Mesh, Morph, Node, Skeleton, SkinSet};

fn flat(m: &ufbx::Matrix) -> [f32; 16] {
    [
        m.m00 as f32, m.m10 as f32, m.m20 as f32, 0.0, m.m01 as f32, m.m11 as f32, m.m21 as f32, 0.0, m.m02 as f32, m.m12 as f32, m.m22 as f32, 0.0, m.m03 as f32, m.m13 as f32, m.m23 as f32, 1.0,
    ]
}

fn point(m: &ufbx::Matrix, p: &ufbx::Vec3) -> [f32; 3] {
    [
        (m.m00 * p.x + m.m01 * p.y + m.m02 * p.z + m.m03) as f32,
        (m.m10 * p.x + m.m11 * p.y + m.m12 * p.z + m.m13) as f32,
        (m.m20 * p.x + m.m21 * p.y + m.m22 * p.z + m.m23) as f32,
    ]
}

fn direction(m: &ufbx::Matrix, p: &ufbx::Vec3) -> [f32; 3] {
    [(m.m00 * p.x + m.m01 * p.y + m.m02 * p.z) as f32, (m.m10 * p.x + m.m11 * p.y + m.m12 * p.z) as f32, (m.m20 * p.x + m.m21 * p.y + m.m22 * p.z) as f32]
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-12 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

const MAX_IMAGE: u64 = 256 * 1024 * 1024;

fn texture_image(tex: &ufbx::Texture, folder: &std::path::Path) -> Result<frg_core::Image, String> {
    let mut bytes: Vec<u8> = tex.content.to_vec();
    let mut stem = String::new();
    for raw in [tex.relative_filename.to_string(), tex.filename.to_string(), tex.absolute_filename.to_string()] {
        if raw.is_empty() {
            continue;
        }
        let unified = raw.replace('\\', "/");
        let given = std::path::Path::new(&unified);
        if stem.is_empty() {
            stem = given.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        }
        if !bytes.is_empty() {
            break;
        }
        let beside = given.file_name().map(|n| folder.join(n));
        let tries = [Some(if given.is_absolute() { given.to_path_buf() } else { folder.join(given) }), beside];
        for full in tries.into_iter().flatten() {
            if std::fs::metadata(&full).is_ok_and(|m| m.is_file() && m.len() <= MAX_IMAGE) {
                bytes = std::fs::read(&full).map_err(|e| format!("could not read {}: {e}", full.display()))?;
                break;
            }
        }
    }
    if bytes.is_empty() {
        return Err("the image file was not found beside the model".into());
    }
    let mime = crate::gltf_in::sniff_image(&bytes).ok_or("only png, jpeg, webp and bmp images are kept")?;
    let name = if stem.is_empty() { format!("texture_{}", tex.element.typed_id) } else { stem };
    Ok(frg_core::Image { name, mime: mime.to_string(), bytes: std::sync::Arc::new(bytes) })
}

#[derive(Default)]
struct Part {
    source: Vec<u32>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    seen: HashMap<(u32, [u32; 3], [u32; 2]), u32>,
}

type Slot = [(u16, f32); 8];

pub fn read(path: &str) -> Result<Document, String> {
    let opts = ufbx::LoadOpts {
        ignore_animation: true,
        target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
        target_unit_meters: 1.0,
        space_conversion: ufbx::SpaceConversion::AdjustTransforms,
        geometry_transform_handling: ufbx::GeometryTransformHandling::ModifyGeometry,
        generate_missing_normals: true,
        ..Default::default()
    };
    let scene = ufbx::load_file(path, opts).map_err(|e| format!("could not read the FBX file: {}", e.description))?;
    let mut doc = Document::default();
    let nodes: Vec<&ufbx::Node> = scene.nodes.iter().map(|n| &**n).collect();

    let mut at: HashMap<u32, usize> = HashMap::new();
    for node in nodes.iter().filter(|n| !n.is_root) {
        at.insert(node.element.typed_id, doc.nodes.len());
        let t = &node.local_transform;
        doc.nodes.push(Node {
            name: node.element.name.to_string(),
            translation: [t.translation.x as f32, t.translation.y as f32, t.translation.z as f32],
            rotation: [t.rotation.x as f32, t.rotation.y as f32, t.rotation.z as f32, t.rotation.w as f32],
            scale: [t.scale.x as f32, t.scale.y as f32, t.scale.z as f32],
            ..Node::default()
        });
    }
    for node in nodes.iter().filter(|n| !n.is_root) {
        let me = at[&node.element.typed_id];
        let world = glam::Mat4::from_cols_array(&flat(&node.node_to_world));
        let local = match node.parent.as_ref().filter(|p| !p.is_root) {
            Some(parent) => {
                let up = at[&parent.element.typed_id];
                doc.nodes[me].parent = Some(up);
                doc.nodes[up].children.push(me);
                glam::Mat4::from_cols_array(&flat(&parent.node_to_world)).inverse() * world
            }
            None => world,
        };
        doc.nodes[me].set_matrix(local);
    }

    let mut joint_of: HashMap<u32, usize> = HashMap::new();
    let mut joints: Vec<Joint> = Vec::new();
    let add_joint = |node: &ufbx::Node, inverse_bind: [f32; 16], joints: &mut Vec<Joint>, joint_of: &mut HashMap<u32, usize>| {
        if joint_of.contains_key(&node.element.typed_id) {
            return;
        }
        joint_of.insert(node.element.typed_id, joints.len());
        joints.push(Joint { name: node.element.name.to_string(), node: at[&node.element.typed_id], parent: None, inverse_bind });
    };
    let mut bind_of: HashMap<u32, ufbx::Matrix> = HashMap::new();
    for node in &nodes {
        let Some(mesh) = node.mesh.as_ref() else { continue };
        let Some(deformer) = mesh.skin_deformers.first() else { continue };
        for cluster in deformer.clusters.iter() {
            if let Some(bone) = cluster.bone_node.as_ref() {
                bind_of.entry(bone.element.typed_id).or_insert(cluster.bind_to_world);
                add_joint(bone, flat(&ufbx::matrix_invert(&cluster.bind_to_world)), &mut joints, &mut joint_of);
            }
        }
    }
    let mut k = 0;
    while k < joints.len() {
        let node = nodes.iter().find(|n| at.get(&n.element.typed_id) == Some(&joints[k].node)).copied();
        if let Some(parent) = node.and_then(|n| n.parent.as_ref()).filter(|p| !p.is_root && p.bone.is_some()) {
            add_joint(parent, flat(&ufbx::matrix_invert(&parent.node_to_world)), &mut joints, &mut joint_of);
        }
        k += 1;
    }
    let parents: Vec<Option<usize>> = joints
        .iter()
        .map(|joint| {
            let node = nodes.iter().find(|n| at.get(&n.element.typed_id) == Some(&joint.node)).copied();
            let mut up = node.and_then(|n| n.parent.as_ref());
            while let Some(p) = up {
                if let Some(pj) = joint_of.get(&p.element.typed_id) {
                    return Some(*pj);
                }
                up = p.parent.as_ref();
            }
            None
        })
        .collect();
    for (joint, parent) in joints.iter_mut().zip(parents) {
        joint.parent = parent;
    }

    let mut material_of: HashMap<u32, usize> = HashMap::new();
    let mut image_of: HashMap<u32, Option<usize>> = HashMap::new();
    let folder = std::path::Path::new(path).parent().unwrap_or_else(|| std::path::Path::new("."));
    for node in &nodes {
        let Some(mesh) = node.mesh.as_ref() else { continue };
        let me = at[&node.element.typed_id];
        let deformer = mesh.skin_deformers.first().filter(|d| !d.clusters.is_empty());
        let to_space = match deformer.and_then(|d| d.clusters.first()) {
            Some(c) => ufbx::matrix_mul(c.bone_node.as_ref().and_then(|b| bind_of.get(&b.element.typed_id)).unwrap_or(&c.bind_to_world), &c.geometry_to_bone),
            None => node.geometry_to_node,
        };

        let mut slots: Vec<Slot> = Vec::new();
        let mut sets = 0;
        if let Some(d) = deformer {
            let map: Vec<Option<u16>> = d.clusters.iter().map(|c| c.bone_node.as_ref().and_then(|b| joint_of.get(&b.element.typed_id)).map(|j| *j as u16)).collect();
            for sv in d.vertices.iter() {
                let mut list: Vec<(u16, f32)> = Vec::new();
                for w in d.weights.iter().skip(sv.weight_begin as usize).take(sv.num_weights as usize) {
                    if let Some(Some(j)) = map.get(w.cluster_index as usize) {
                        list.push((*j, w.weight as f32));
                    }
                }
                list.sort_by(|a, b| b.1.total_cmp(&a.1));
                let mut slot: Slot = [(0, 0.0); 8];
                for (n, w) in list.into_iter().take(8).enumerate() {
                    slot[n] = w;
                    sets = sets.max(if n >= 4 { 2 } else { 1 });
                }
                slots.push(slot);
            }
        }

        let mut dense: Vec<(String, f32, Vec<[f32; 3]>)> = Vec::new();
        if let Some(blend) = mesh.blend_deformers.first() {
            for channel in blend.channels.iter() {
                let Some(key) = channel.keyframes.last() else { continue };
                let mut deltas = vec![[0.0f32; 3]; mesh.num_vertices];
                for (o, v) in key.shape.offset_vertices.iter().enumerate() {
                    if let (Some(slot), Some(off)) = (deltas.get_mut(*v as usize), key.shape.position_offsets.get(o)) {
                        *slot = direction(&to_space, off);
                    }
                }
                dense.push((channel.element.name.to_string(), channel.weight as f32, deltas));
            }
        }

        let material_count = mesh.materials.len().max(1);
        let mut parts: Vec<Part> = (0..material_count).map(|_| Part::default()).collect();
        let mut corners: Vec<u32> = Vec::new();
        for (fi, face) in mesh.faces.iter().enumerate() {
            let m = mesh.face_material.get(fi).copied().unwrap_or(0) as usize;
            let part = &mut parts[m.min(material_count - 1)];
            let tris = ufbx::triangulate_face_vec(&mut corners, mesh, *face);
            for c in corners.iter().take(tris as usize * 3) {
                let c = *c as usize;
                let vi = mesh.vertex_indices[c];
                let normal = if mesh.vertex_normal.exists { mesh.vertex_normal[c] } else { ufbx::Vec3 { x: 0.0, y: 1.0, z: 0.0 } };
                let uv = if mesh.vertex_uv.exists { mesh.vertex_uv[c] } else { ufbx::Vec2 { x: 0.0, y: 0.0 } };
                let key = (vi, [normal.x as f32, normal.y as f32, normal.z as f32].map(f32::to_bits), [uv.x as f32, uv.y as f32].map(f32::to_bits));
                let next = part.positions.len() as u32;
                let index = *part.seen.entry(key).or_insert(next);
                if index == next {
                    part.source.push(vi);
                    part.positions.push(point(&to_space, &mesh.vertices[vi as usize]));
                    part.normals.push(unit(direction(&to_space, &normal)));
                    part.uvs.push([uv.x as f32, 1.0 - uv.y as f32]);
                }
                part.indices.push(index);
            }
        }

        let several = parts.iter().filter(|p| !p.indices.is_empty()).count() > 1;
        for (pi, part) in parts.into_iter().enumerate() {
            if part.indices.is_empty() {
                continue;
            }
            let mut out = Mesh {
                name: if several { format!("{}_{pi}", doc.nodes[me].name) } else { doc.nodes[me].name.clone() },
                positions: part.positions,
                normals: part.normals,
                indices: part.indices,
                ..Mesh::default()
            };
            if mesh.vertex_uv.exists {
                out.uvs = part.uvs;
            }
            if let Some(mat) = mesh.materials.get(pi) {
                let id = mat.element.typed_id;
                let slot = *material_of.entry(id).or_insert_with(|| {
                    let c = &mat.pbr.base_color;
                    let base_color = if c.has_value { [c.value_vec4.x as f32, c.value_vec4.y as f32, c.value_vec4.z as f32, 1.0] } else { [0.8, 0.8, 0.8, 1.0] };
                    let mut pick = |map: &ufbx::MaterialMap| -> Option<usize> {
                        let tex = map.texture.as_ref()?;
                        let key = tex.element.typed_id;
                        if let Some(found) = image_of.get(&key) {
                            return *found;
                        }
                        let found = match texture_image(tex, folder) {
                            Ok(img) => match doc.images.iter().position(|old| old.bytes == img.bytes) {
                                Some(same) => Some(same),
                                None => {
                                    doc.images.push(img);
                                    Some(doc.images.len() - 1)
                                }
                            },
                            Err(e) => {
                                doc.warnings.push(format!("texture {} was skipped: {e}", tex.element.name));
                                None
                            }
                        };
                        image_of.insert(key, found);
                        found
                    };
                    let base_tex = pick(&mat.pbr.base_color);
                    let normal_tex = pick(&mat.pbr.normal_map);
                    let emissive_tex = pick(&mat.pbr.emission_color);
                    let e = &mat.pbr.emission_color;
                    let emissive = if e.has_value && e.value_components >= 3 { [e.value_vec4.x as f32, e.value_vec4.y as f32, e.value_vec4.z as f32] } else { [0.0; 3] };
                    doc.materials.push(Material { name: mat.element.name.to_string(), base_color, emissive, base_tex, normal_tex, emissive_tex, ..Material::default() });
                    doc.materials.len() - 1
                });
                out.material = Some(slot);
            }
            if deformer.is_some() {
                for set in 0..sets {
                    let mut s = SkinSet::default();
                    for vi in &part.source {
                        let slot = slots.get(*vi as usize).copied().unwrap_or([(0, 0.0); 8]);
                        s.joints.push([slot[set * 4].0, slot[set * 4 + 1].0, slot[set * 4 + 2].0, slot[set * 4 + 3].0]);
                        s.weights.push([slot[set * 4].1, slot[set * 4 + 1].1, slot[set * 4 + 2].1, slot[set * 4 + 3].1]);
                    }
                    out.skin.push(s);
                }
                out.normalize_weights();
            }
            for (name, weight, deltas) in &dense {
                out.morphs.push(Morph { name: name.clone(), positions: part.source.iter().map(|v| deltas[*v as usize]).collect(), normals: Vec::new() });
                out.morph_weights.push(*weight);
            }
            doc.meshes.push(out);
            let idx = doc.meshes.len() - 1;
            doc.nodes[me].meshes.push(idx);
            doc.nodes[me].skinned |= !doc.meshes[idx].skin.is_empty();
        }
    }
    if doc.meshes.is_empty() {
        return Err("the FBX file has no triangle meshes".into());
    }
    if !joints.is_empty() {
        doc.skeleton = Some(Skeleton { joints });
    }
    Ok(doc)
}
