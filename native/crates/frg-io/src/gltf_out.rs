use std::collections::HashMap;

use frg_core::{AlphaMode, Document, Material};
use serde_json::{json, Map, Value};

use crate::gltf_in::NODE_EXTRAS;

const F32: u32 = 5126;
const U16: u32 = 5123;
const U32: u32 = 5125;
const ARRAY: u32 = 34962;
const ELEMENTS: u32 = 34963;

pub(crate) fn alpha_mode(m: &Material) -> AlphaMode {
    match m.alpha_mode {
        AlphaMode::Auto if m.base_color[3] < 1.0 => AlphaMode::Blend,
        AlphaMode::Auto => AlphaMode::Opaque,
        chosen => chosen,
    }
}

#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Builder {
    fn accessor(&mut self, bytes: &[u8], target: Option<u32>, component: u32, count: usize, kind: &str, bounds: Option<(Vec<f32>, Vec<f32>)>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let mut view = json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()});
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        let mut acc = json!({"bufferView": self.views.len() - 1, "componentType": component, "count": count, "type": kind});
        if let Some((min, max)) = bounds {
            acc["min"] = json!(min);
            acc["max"] = json!(max);
        }
        self.accessors.push(acc);
        self.accessors.len() - 1
    }

    fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()}));
        self.bin.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn floats(&mut self, data: &[f32], target: Option<u32>, count: usize, kind: &str, bounds: Option<(Vec<f32>, Vec<f32>)>) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.accessor(&bytes, target, F32, count, kind, bounds)
    }
}

fn vec3_bounds(items: &[[f32; 3]]) -> (Vec<f32>, Vec<f32>) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in items {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    (min.to_vec(), max.to_vec())
}

pub(crate) fn build(doc: &Document, buffer_uri: Option<&str>) -> Result<(Value, Vec<u8>), String> {
    doc.validate()?;
    let mut b = Builder::default();

    let mut prim_values: Vec<Value> = Vec::new();
    let mut prim_names: Vec<Vec<String>> = Vec::new();
    let mut prim_weights: Vec<Vec<f32>> = Vec::new();
    for mesh in &doc.meshes {
        let mut attrs = Map::new();
        let flat: Vec<f32> = mesh.positions.iter().flatten().copied().collect();
        attrs.insert("POSITION".into(), json!(b.floats(&flat, Some(ARRAY), mesh.positions.len(), "VEC3", Some(vec3_bounds(&mesh.positions)))));
        if !mesh.normals.is_empty() {
            let flat: Vec<f32> = mesh.normals.iter().flatten().copied().collect();
            attrs.insert("NORMAL".into(), json!(b.floats(&flat, Some(ARRAY), mesh.normals.len(), "VEC3", None)));
        }
        if !mesh.uvs.is_empty() {
            let flat: Vec<f32> = mesh.uvs.iter().flatten().copied().collect();
            attrs.insert("TEXCOORD_0".into(), json!(b.floats(&flat, Some(ARRAY), mesh.uvs.len(), "VEC2", None)));
        }
        let mut exact: Vec<Vec<[f32; 4]>> = mesh.skin.iter().map(|s| s.weights.clone()).collect();
        for v in 0..mesh.positions.len() {
            let mut top = None;
            let mut best = 0.0f32;
            let mut total = 0.0f64;
            for (si, set) in exact.iter().enumerate() {
                if let Some(w) = set.get(v) {
                    for (k, x) in w.iter().enumerate() {
                        total += *x as f64;
                        if *x > best {
                            best = *x;
                            top = Some((si, k));
                        }
                    }
                }
            }
            if let Some((si, k)) = top {
                let rest = total - best as f64;
                exact[si][v][k] = (1.0 - rest) as f32;
            }
        }
        for (si, set) in mesh.skin.iter().enumerate() {
            let bytes: Vec<u8> = set.joints.iter().flatten().flat_map(|j| j.to_le_bytes()).collect();
            attrs.insert(format!("JOINTS_{si}"), json!(b.accessor(&bytes, Some(ARRAY), U16, set.joints.len(), "VEC4", None)));
            let flat: Vec<f32> = exact[si].iter().flatten().copied().collect();
            attrs.insert(format!("WEIGHTS_{si}"), json!(b.floats(&flat, Some(ARRAY), exact[si].len(), "VEC4", None)));
        }
        let mut prim = json!({"attributes": Value::Object(attrs), "mode": 4});
        if !mesh.indices.is_empty() {
            let bytes: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            prim["indices"] = json!(b.accessor(&bytes, Some(ELEMENTS), U32, mesh.indices.len(), "SCALAR", None));
        }
        if let Some(m) = mesh.material {
            if m < doc.materials.len() {
                prim["material"] = json!(m);
            }
        }
        if !mesh.morphs.is_empty() {
            let mut targets = Vec::new();
            for morph in &mesh.morphs {
                let mut t = Map::new();
                let flat: Vec<f32> = morph.positions.iter().flatten().copied().collect();
                t.insert("POSITION".into(), json!(b.floats(&flat, Some(ARRAY), morph.positions.len(), "VEC3", Some(vec3_bounds(&morph.positions)))));
                if !morph.normals.is_empty() {
                    let flat: Vec<f32> = morph.normals.iter().flatten().copied().collect();
                    t.insert("NORMAL".into(), json!(b.floats(&flat, Some(ARRAY), morph.normals.len(), "VEC3", None)));
                }
                targets.push(Value::Object(t));
            }
            prim["targets"] = Value::Array(targets);
        }
        prim_values.push(prim);
        prim_names.push(mesh.morphs.iter().map(|m| m.name.clone()).collect());
        prim_weights.push((0..mesh.morphs.len()).map(|i| mesh.morph_weights.get(i).copied().unwrap_or(0.0)).collect());
    }

    let mut gltf_meshes: Vec<Value> = Vec::new();
    let mut by_group: HashMap<Vec<usize>, usize> = HashMap::new();
    let mut group_of = |ids: &[usize], gltf_meshes: &mut Vec<Value>| -> usize {
        if let Some(i) = by_group.get(ids) {
            return *i;
        }
        let first = ids[0];
        let mut m = json!({"name": doc.meshes[first].name, "primitives": ids.iter().map(|i| prim_values[*i].clone()).collect::<Vec<_>>()});
        let mut extras = Map::new();
        if !prim_weights[first].is_empty() {
            m["weights"] = json!(prim_weights[first]);
            extras.insert("targetNames".into(), json!(prim_names[first]));
        }
        if ids.len() > 1 {
            extras.insert("primitiveNames".into(), json!(ids.iter().map(|i| doc.meshes[*i].name.clone()).collect::<Vec<_>>()));
        }
        if !extras.is_empty() {
            m["extras"] = Value::Object(extras);
        }
        gltf_meshes.push(m);
        by_group.insert(ids.to_vec(), gltf_meshes.len() - 1);
        gltf_meshes.len() - 1
    };

    let has_skin = doc.skeleton.as_ref().is_some_and(|s| !s.joints.is_empty());
    let node_extras: HashMap<&str, &Value> = doc.ext.get(NODE_EXTRAS).and_then(Value::as_array).into_iter().flatten().filter_map(|e| Some((e["joint"].as_str()?, e.get("extras")?))).collect();
    let mut nodes: Vec<Value> = Vec::new();
    let mut placed = vec![false; doc.meshes.len()];
    let mut mesh_node: Vec<Option<usize>> = vec![None; doc.meshes.len()];
    for node in &doc.nodes {
        let mut n = Map::new();
        n.insert("name".into(), json!(node.name));
        if !node.children.is_empty() {
            n.insert("children".into(), json!(node.children));
        }
        if node.translation != [0.0; 3] {
            n.insert("translation".into(), json!(node.translation));
        }
        if node.rotation != [0.0, 0.0, 0.0, 1.0] {
            n.insert("rotation".into(), json!(node.rotation));
        }
        if node.scale != [1.0; 3] {
            n.insert("scale".into(), json!(node.scale));
        }
        if !node.meshes.is_empty() {
            node.meshes.iter().for_each(|m| {
                placed[*m] = true;
                mesh_node[*m].get_or_insert(nodes.len());
            });
            n.insert("mesh".into(), json!(group_of(&node.meshes, &mut gltf_meshes)));
            if has_skin && node.meshes.iter().any(|m| doc.meshes[*m].skinned()) {
                n.insert("skin".into(), json!(0));
            }
        }
        if let Some(extras) = node_extras.get(node.name.as_str()) {
            n.insert("extras".into(), (*extras).clone());
        }
        nodes.push(Value::Object(n));
    }
    let mut roots: Vec<usize> = doc.roots();
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        if placed[mi] {
            continue;
        }
        let mut n = json!({"name": mesh.name, "mesh": group_of(&[mi], &mut gltf_meshes)});
        if has_skin && mesh.skinned() {
            n["skin"] = json!(0);
        }
        nodes.push(n);
        roots.push(nodes.len() - 1);
        mesh_node[mi] = Some(nodes.len() - 1);
    }

    let mut root = Map::new();
    root.insert("asset".into(), json!({"version": "2.0", "generator": format!("FormRig {}", crate::APP_VERSION)}));
    let carried: std::collections::BTreeMap<&String, &Value> = doc.ext.iter().filter(|(k, _)| !["paint_layers", NODE_EXTRAS].contains(&k.as_str())).collect();
    if !carried.is_empty() {
        root.insert("extras".into(), json!({"formrig": carried}));
    }
    root.insert("scene".into(), json!(0));
    root.insert("scenes".into(), json!([{"name": doc.name, "nodes": roots}]));
    if !nodes.is_empty() {
        root.insert("nodes".into(), Value::Array(nodes));
    }
    if !gltf_meshes.is_empty() {
        root.insert("meshes".into(), Value::Array(gltf_meshes));
    }
    if !doc.materials.is_empty() {
        let live = |t: Option<usize>| t.filter(|i| *i < doc.images.len()).map(|i| json!({"index": i}));
        let mats: Vec<Value> = doc
            .materials
            .iter()
            .map(|m| {
                let mut v = json!({"name": m.name, "pbrMetallicRoughness": {"baseColorFactor": m.base_color, "metallicFactor": m.metallic, "roughnessFactor": m.roughness}});
                match alpha_mode(m) {
                    AlphaMode::Mask => {
                        v["alphaMode"] = json!("MASK");
                        v["alphaCutoff"] = json!(m.alpha_cutoff);
                    }
                    AlphaMode::Blend => v["alphaMode"] = json!("BLEND"),
                    AlphaMode::Auto | AlphaMode::Opaque => {}
                }
                if m.double_sided {
                    v["doubleSided"] = json!(true);
                }
                if let Some(t) = live(m.base_tex) {
                    v["pbrMetallicRoughness"]["baseColorTexture"] = t;
                }
                if let Some(t) = live(m.metal_rough_tex) {
                    v["pbrMetallicRoughness"]["metallicRoughnessTexture"] = t;
                }
                if let Some(mut t) = live(m.normal_tex) {
                    if m.normal_scale != 1.0 {
                        t["scale"] = json!(m.normal_scale);
                    }
                    v["normalTexture"] = t;
                }
                if let Some(mut t) = live(m.occlusion_tex) {
                    if m.occlusion_strength != 1.0 {
                        t["strength"] = json!(m.occlusion_strength);
                    }
                    v["occlusionTexture"] = t;
                }
                if let Some(t) = live(m.emissive_tex) {
                    v["emissiveTexture"] = t;
                }
                if let Some(t) = live(m.specular_color_tex) {
                    v["extensions"] = json!({"KHR_materials_specular": {"specularColorTexture": t}});
                }
                if m.emissive != [0.0; 3] || m.emissive_tex.is_some() {
                    v["emissiveFactor"] = json!(if m.emissive == [0.0; 3] { [1.0, 1.0, 1.0] } else { m.emissive });
                }
                v
            })
            .collect();
        root.insert("materials".into(), Value::Array(mats));
        if doc.materials.iter().any(|m| m.specular_color_tex.is_some_and(|i| i < doc.images.len())) {
            root.insert("extensionsUsed".into(), json!(["KHR_materials_specular"]));
        }
    }
    if !doc.images.is_empty() {
        let mut images = Vec::new();
        for img in &doc.images {
            let view = b.view(&img.bytes);
            images.push(json!({"name": img.name, "mimeType": img.mime, "bufferView": view}));
        }
        let textures: Vec<Value> = (0..images.len()).map(|i| json!({"source": i})).collect();
        root.insert("images".into(), Value::Array(images));
        root.insert("textures".into(), Value::Array(textures));
    }
    if let Some(skeleton) = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()) {
        let ibm: Vec<f32> = skeleton.joints.iter().flat_map(|j| j.inverse_bind).collect();
        let acc = b.floats(&ibm, None, skeleton.joints.len(), "MAT4", None);
        let mut skin = json!({"joints": skeleton.joints.iter().map(|j| j.node).collect::<Vec<_>>(), "inverseBindMatrices": acc});
        if let Some(r) = skeleton.joints.iter().find(|j| j.parent.is_none()) {
            skin["skeleton"] = json!(r.node);
        }
        root.insert("skins".into(), json!([skin]));
    }
    let clips = animations(doc, &mut b, &mesh_node, &prim_weights);
    if !clips.is_empty() {
        root.insert("animations".into(), Value::Array(clips));
    }
    if !b.bin.is_empty() {
        while !b.bin.len().is_multiple_of(4) {
            b.bin.push(0);
        }
        let mut buffer = json!({"byteLength": b.bin.len()});
        if let Some(uri) = buffer_uri {
            buffer["uri"] = json!(uri);
        }
        root.insert("buffers".into(), json!([buffer]));
        root.insert("bufferViews".into(), Value::Array(b.views));
        root.insert("accessors".into(), Value::Array(b.accessors));
    }
    Ok((Value::Object(root), b.bin))
}

fn animations(doc: &Document, b: &mut Builder, mesh_node: &[Option<usize>], targets: &[Vec<f32>]) -> Vec<Value> {
    let mut out = Vec::new();
    for clip in &doc.clips {
        let mut samplers: Vec<Value> = Vec::new();
        let mut channels: Vec<Value> = Vec::new();
        let mut weighted: Vec<usize> = Vec::new();
        for track in &clip.morphs {
            let (Some(Some(node)), Some(base)) = (mesh_node.get(track.mesh), targets.get(track.mesh)) else { continue };
            let count = base.len();
            let n = track.times.len().min(track.weights.len());
            if count == 0 || n == 0 || weighted.contains(node) {
                continue;
            }
            let keep: Vec<usize> = (0..n).filter(|i| (*i == 0 || track.times[*i] > track.times[*i - 1]) && track.weights[*i].len() == count).collect();
            if keep.is_empty() {
                continue;
            }
            weighted.push(*node);
            let times: Vec<f32> = keep.iter().map(|i| track.times[*i]).collect();
            let input = b.floats(&times, None, times.len(), "SCALAR", Some((vec![times[0]], vec![times[times.len() - 1]])));
            let values: Vec<f32> = keep.iter().flat_map(|i| track.weights[*i].iter().copied()).collect();
            let output = b.floats(&values, None, values.len(), "SCALAR", None);
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": "weights"}}));
        }
        for track in &clip.tracks {
            let Some(joint) = doc.skeleton.as_ref().and_then(|s| s.joints.iter().find(|j| j.name == track.joint)) else { continue };
            let n = track.times.len().min(track.rotations.len());
            let keep: Vec<usize> = (0..n).filter(|i| *i == 0 || track.times[*i] > track.times[*i - 1]).collect();
            if keep.is_empty() {
                continue;
            }
            let times: Vec<f32> = keep.iter().map(|i| track.times[*i]).collect();
            let bounds = (vec![times[0]], vec![times[times.len() - 1]]);
            let input = b.floats(&times, None, times.len(), "SCALAR", Some(bounds));
            let rot: Vec<f32> = keep
                .iter()
                .flat_map(|i| {
                    let q = track.rotations[*i];
                    let len = q.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if len > 1e-12 {
                        q.map(|x| x / len)
                    } else {
                        [0.0, 0.0, 0.0, 1.0]
                    }
                })
                .collect();
            let output = b.floats(&rot, None, times.len(), "VEC4", None);
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": joint.node, "path": "rotation"}}));
            if track.translations.len() >= n && n > 0 {
                let tr: Vec<f32> = keep.iter().flat_map(|i| track.translations[*i]).collect();
                let output = b.floats(&tr, None, times.len(), "VEC3", None);
                samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": joint.node, "path": "translation"}}));
            }
        }
        for track in &clip.scales {
            let Some(joint) = doc.skeleton.as_ref().and_then(|s| s.joints.iter().find(|j| j.name == track.joint)) else { continue };
            let n = track.times.len().min(track.scales.len());
            let keep: Vec<usize> = (0..n).filter(|i| *i == 0 || track.times[*i] > track.times[*i - 1]).collect();
            if keep.is_empty() {
                continue;
            }
            let times: Vec<f32> = keep.iter().map(|i| track.times[*i]).collect();
            let bounds = (vec![times[0]], vec![times[times.len() - 1]]);
            let input = b.floats(&times, None, times.len(), "SCALAR", Some(bounds));
            let values: Vec<f32> = keep.iter().flat_map(|i| track.scales[*i]).collect();
            let output = b.floats(&values, None, times.len(), "VEC3", None);
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": joint.node, "path": "scale"}}));
        }
        if !channels.is_empty() {
            out.push(json!({"name": clip.name, "samplers": samplers, "channels": channels}));
        }
    }
    out
}

fn pad(buf: &mut Vec<u8>, with: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(with);
    }
}

fn with_springs(doc: &Document, root: &mut Value) {
    let (Some(spring), _) = crate::vrm::springs(doc, &mut Vec::new()) else { return };
    root["extensions"]["VRMC_springBone"] = spring;
    match root["extensionsUsed"].as_array_mut() {
        Some(used) => used.push(json!("VRMC_springBone")),
        None => root["extensionsUsed"] = json!(["VRMC_springBone"]),
    }
}

pub fn to_glb(doc: &Document) -> Result<Vec<u8>, String> {
    let (mut json, bin) = build(doc, None)?;
    with_springs(doc, &mut json);
    pack(&json, bin)
}

pub(crate) fn pack(json: &Value, bin: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut text = serde_json::to_vec(json).map_err(|e| e.to_string())?;
    pad(&mut text, b' ');
    let mut bin = bin;
    pad(&mut bin, 0);
    let mut total = 12 + 8 + text.len();
    if !bin.is_empty() {
        total += 8 + bin.len();
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    Ok(out)
}

pub fn to_gltf(doc: &Document, bin_name: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    let (mut json, bin) = build(doc, Some(bin_name))?;
    with_springs(doc, &mut json);
    let text = serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?;
    Ok((text, bin))
}
