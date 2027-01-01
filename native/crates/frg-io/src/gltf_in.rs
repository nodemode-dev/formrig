use std::collections::HashMap;
use std::path::Path;

use frg_core::{AlphaMode, Clip, Document, Joint, Material, Mesh, Morph, Node, Skeleton, SkinSet, Track};

#[path = "vrm_in.rs"]
mod vrm_in;

type Channel<T> = (Vec<f32>, Vec<T>);
type Keys = (Channel<[f32; 4]>, Channel<[f32; 3]>);

pub(crate) const NODE_EXTRAS: &str = "node_extras";
const HOLD: f32 = 1e-4;
const MAX_DATA_URI: usize = 256 << 20;
const MAX_BUFFER: u64 = 512 << 20;
const MAX_TOTAL: u64 = 1 << 30;

fn unescaped(uri: &str) -> String {
    let raw = uri.as_bytes();
    let digit = |at: usize| raw.get(at).and_then(|b| char::from(*b).to_digit(16)).map(|d| d as u8);
    let mut out = Vec::with_capacity(raw.len());
    let mut at = 0;
    while at < raw.len() {
        match (raw[at], digit(at + 1), digit(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push(high * 16 + low);
                at += 3;
            }
            (other, _, _) => {
                out.push(other);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| uri.to_string())
}

fn stays_inside(name: &str) -> bool {
    let plain = !(name.is_empty() || name.contains(':') || name.contains('\\') || name.contains('\0') || name.starts_with('/'));
    plain && Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir))
}

fn external(dir: &Path, uri: &str) -> Result<Vec<u8>, String> {
    let mut name = unescaped(uri);
    let refuse = || format!("the glTF buffer URI {uri} is not a plain relative path inside the model folder");
    if !stays_inside(&name) {
        return Err(refuse());
    }
    if name != uri && stays_inside(uri) && !dir.join(&name).exists() && dir.join(uri).is_file() {
        name = uri.to_string();
    }
    let root = dir.canonicalize().map_err(|e| format!("could not resolve the model folder: {e}"))?;
    let full = root.join(&name).canonicalize().map_err(|e| format!("could not read buffer {name}: {e}"))?;
    if !full.starts_with(&root) {
        return Err(refuse());
    }
    let meta = std::fs::metadata(&full).map_err(|e| format!("could not read buffer {name}: {e}"))?;
    if !meta.is_file() || meta.len() > MAX_BUFFER {
        return Err(format!("the glTF buffer {name} is not a regular file under 512 MB"));
    }
    std::fs::read(&full).map_err(|e| format!("could not read buffer {name}: {e}"))
}

fn load_buffers(g: &gltf::Gltf, dir: Option<&Path>) -> Result<Vec<Vec<u8>>, String> {
    let mut out = Vec::new();
    let mut total = 0u64;
    for b in g.document.buffers() {
        let data = match b.source() {
            gltf::buffer::Source::Bin => g.blob.clone().ok_or("the GLB has no binary chunk")?,
            gltf::buffer::Source::Uri(uri) => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    let (_, payload) = rest.split_once(',').ok_or("bad data URI")?;
                    if payload.len() > MAX_DATA_URI {
                        return Err("a glTF data URI is larger than 256 MB".into());
                    }
                    crate::b64::decode(payload)?
                } else {
                    external(dir.ok_or("a .gltf with external buffers needs a file path")?, uri)?
                }
            }
        };
        total += data.len() as u64;
        if total > MAX_TOTAL {
            return Err("the glTF buffers are larger than the import limit".into());
        }
        out.push(data);
    }
    Ok(out)
}

pub(crate) fn sniff_image(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

fn read_image(image: &gltf::Image, buffers: &[Vec<u8>], dir: Option<&Path>) -> Result<frg_core::Image, String> {
    let (bytes, hint) = match image.source() {
        gltf::image::Source::View { view, mime_type } => {
            let buf = buffers.get(view.buffer().index()).ok_or("it points at a missing buffer")?;
            let end = view.offset().checked_add(view.length()).filter(|e| *e <= buf.len()).ok_or("it lies outside its buffer")?;
            (buf[view.offset()..end].to_vec(), mime_type.to_string())
        }
        gltf::image::Source::Uri { uri, mime_type } => {
            let bytes = if let Some(rest) = uri.strip_prefix("data:") {
                let (_, payload) = rest.split_once(',').ok_or("bad data URI")?;
                crate::b64::decode(payload)?
            } else {
                external(dir.ok_or("an external image needs a file path")?, uri)?
            };
            (bytes, mime_type.unwrap_or("").to_string())
        }
    };
    let mime = sniff_image(&bytes).map(str::to_string).unwrap_or(hint);
    let name = image.name().map_or_else(|| format!("texture_{}", image.index()), str::to_string);
    Ok(frg_core::Image { name, mime, bytes: std::sync::Arc::new(bytes) })
}

fn flat(m: [[f32; 4]; 4]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for (c, col) in m.iter().enumerate() {
        out[c * 4..c * 4 + 4].copy_from_slice(col);
    }
    out
}

fn raw_materials(bytes: &[u8]) -> Vec<serde_json::Value> {
    let json: Vec<u8> = match gltf::Glb::from_slice(bytes) {
        Ok(g) => g.json.to_vec(),
        Err(_) => bytes.to_vec(),
    };
    let Ok(mut root) = serde_json::from_slice::<serde_json::Value>(&json) else { return Vec::new() };
    root.get_mut("materials").and_then(serde_json::Value::as_array_mut).map(std::mem::take).unwrap_or_default()
}

fn metal_and_roughness(pbr: &gltf::material::PbrMetallicRoughness, raw: Option<&serde_json::Value>, texture: Option<usize>) -> (f32, f32) {
    let other_shading = raw.is_some_and(|m| m["pbrMetallicRoughness"]["metallicFactor"].is_null() && ["KHR_materials_unlit", "KHR_materials_pbrSpecularGlossiness"].iter().any(|k| m["extensions"].get(k).is_some()));
    let texture_lost = pbr.metallic_roughness_texture().is_some() && texture.is_none();
    if other_shading || texture_lost {
        let plain = Material::default();
        return (plain.metallic, plain.roughness);
    }
    (pbr.metallic_factor().clamp(0.0, 1.0), pbr.roughness_factor().clamp(0.0, 1.0))
}

fn stepped<T: Clone + PartialEq>(step: bool, (times, values): Channel<T>) -> Channel<T> {
    if !step {
        return (times, values);
    }
    let mut out: Channel<T> = (Vec::with_capacity(times.len() * 2), Vec::with_capacity(times.len() * 2));
    for (i, value) in values.iter().enumerate() {
        out.0.push(times[i]);
        out.1.push(value.clone());
        if values.get(i + 1).is_some_and(|next| next != value) && times[i + 1] - HOLD > times[i] {
            out.0.push(times[i + 1] - HOLD);
            out.1.push(value.clone());
        }
    }
    out
}

fn joined((turned, moved): Keys, rest: [f32; 4]) -> (Vec<f32>, Vec<[f32; 4]>, Vec<[f32; 3]>) {
    if turned.0.is_empty() {
        let rotations = vec![rest; moved.0.len()];
        return (moved.0, rotations, moved.1);
    }
    if moved.0.is_empty() || moved.0 == turned.0 {
        return (turned.0, turned.1, moved.1);
    }
    let mut times: Vec<f32> = turned.0.iter().chain(&moved.0).copied().collect();
    times.sort_by(f32::total_cmp);
    times.dedup_by(|b, a| *b - *a < 1e-6);
    let still = vec![rest; moved.0.len()];
    let turned = Track { times: turned.0, rotations: turned.1, ..Track::default() };
    let moved = Track { times: moved.0, rotations: still, translations: moved.1, ..Track::default() };
    let rotations = times.iter().map(|t| frg_anim::sample(&turned, *t).map_or(rest, |k| k.0.to_array())).collect();
    let translations = times.iter().filter_map(|t| frg_anim::sample(&moved, *t)?.1).map(|p| p.to_array()).collect();
    (times, rotations, translations)
}

fn read_node_extras(doc: &mut Document, src: &gltf::Document) {
    let mut times: HashMap<&str, usize> = HashMap::new();
    for node in &doc.nodes {
        *times.entry(node.name.as_str()).or_default() += 1;
    }
    let mut kept = Vec::new();
    let mut lost = 0usize;
    for (raw, node) in src.as_json().nodes.iter().zip(&doc.nodes) {
        let Some(extras) = raw.extras.as_ref().and_then(|e| serde_json::from_str::<serde_json::Value>(e.get()).ok()).filter(|e| !e.is_null()) else { continue };
        if times[node.name.as_str()] == 1 {
            kept.push(serde_json::json!({"joint": node.name, "extras": extras}));
        } else {
            lost += 1;
        }
    }
    doc.ext.remove(NODE_EXTRAS);
    if !kept.is_empty() {
        doc.ext.insert(NODE_EXTRAS.into(), serde_json::Value::Array(kept));
    }
    if lost > 0 {
        doc.warnings.push(format!("the custom properties of {lost} node(s) were not kept: another node has the same name"));
    }
}

pub fn read(bytes: &[u8], dir: Option<&Path>) -> Result<Document, String> {
    let g = gltf::Gltf::from_slice(bytes).map_err(|e| format!("not a valid glTF file: {e}"))?;
    let buffers = load_buffers(&g, dir)?;
    let data = |b: gltf::Buffer| buffers.get(b.index()).map(|v| v.as_slice());
    let src = &g.document;
    let mut doc = Document::default();

    let mut image_slot: HashMap<usize, Option<usize>> = HashMap::new();
    let mut pick = |doc: &mut Document, texture: Option<gltf::Texture>| -> Option<usize> {
        let image = texture?.source();
        let key = image.index();
        if let Some(found) = image_slot.get(&key) {
            return *found;
        }
        let slot = match read_image(&image, &buffers, dir) {
            Ok(img) => {
                doc.images.push(img);
                Some(doc.images.len() - 1)
            }
            Err(e) => {
                doc.warnings.push(format!("texture {} was skipped: {e}", image.name().unwrap_or("without a name")));
                None
            }
        };
        image_slot.insert(key, slot);
        slot
    };
    let raw = raw_materials(bytes);
    for m in src.materials() {
        let raw = m.index().and_then(|i| raw.get(i));
        let pbr = m.pbr_metallic_roughness();
        let base_tex = pick(&mut doc, pbr.base_color_texture().map(|t| t.texture()));
        let metal_rough_tex = pick(&mut doc, pbr.metallic_roughness_texture().map(|t| t.texture()));
        let normal_tex = pick(&mut doc, m.normal_texture().map(|t| t.texture()));
        let emissive_tex = pick(&mut doc, m.emissive_texture().map(|t| t.texture()));
        let occlusion_tex = pick(&mut doc, m.occlusion_texture().map(|t| t.texture()));
        let specular_color_tex = raw.and_then(|r| r["extensions"]["KHR_materials_specular"]["specularColorTexture"]["index"].as_u64()).and_then(|t| pick(&mut doc, src.textures().nth(t as usize)));
        let (metallic, roughness) = metal_and_roughness(&pbr, raw, metal_rough_tex);
        doc.materials.push(Material {
            name: m.name().unwrap_or("").to_string(),
            base_color: pbr.base_color_factor(),
            emissive: m.emissive_factor(),
            base_tex,
            normal_tex,
            emissive_tex,
            occlusion_tex,
            metal_rough_tex,
            specular_color_tex,
            metallic,
            roughness,
            normal_scale: m.normal_texture().map_or(1.0, |t| t.scale()),
            occlusion_strength: m.occlusion_texture().map_or(1.0, |t| t.strength().clamp(0.0, 1.0)),
            alpha_mode: match m.alpha_mode() {
                gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
                gltf::material::AlphaMode::Mask => AlphaMode::Mask,
                gltf::material::AlphaMode::Blend => AlphaMode::Blend,
            },
            alpha_cutoff: m.alpha_cutoff().unwrap_or(0.5).max(0.0),
            double_sided: m.double_sided(),
        });
    }
    for image in src.images() {
        if !image_slot.contains_key(&image.index()) {
            if let Ok(img) = read_image(&image, &buffers, dir) {
                doc.images.push(img);
            }
        }
    }
    for n in src.nodes() {
        let (t, r, s) = n.transform().decomposed();
        let name = n.name().map_or_else(|| format!("node_{}", n.index()), str::to_string);
        doc.nodes.push(Node { name, children: n.children().map(|c| c.index()).collect(), translation: t, rotation: r, scale: s, ..Node::default() });
    }
    for i in 0..doc.nodes.len() {
        for c in doc.nodes[i].children.clone() {
            if doc.nodes[c].parent.is_some() {
                return Err("the glTF node graph is not a tree".into());
            }
            doc.nodes[c].parent = Some(i);
        }
    }
    let world = doc.world_matrices();

    let first_skin = src.skins().next();
    let mut joint_of: HashMap<usize, usize> = HashMap::new();
    if let Some(skin) = &first_skin {
        let nodes: Vec<usize> = skin.joints().map(|n| n.index()).collect();
        for (k, n) in nodes.iter().enumerate() {
            joint_of.insert(*n, k);
        }
        let ibm: Option<Vec<[f32; 16]>> = skin.reader(data).read_inverse_bind_matrices().map(|it| it.map(flat).collect());
        let mut joints = Vec::new();
        for (k, n) in nodes.iter().enumerate() {
            let inverse_bind = match ibm.as_ref().and_then(|v| v.get(k)) {
                Some(m) => *m,
                None => world[*n].inverse().to_cols_array(),
            };
            let mut parent = None;
            let mut up = doc.nodes[*n].parent;
            while let Some(p) = up {
                if let Some(j) = joint_of.get(&p) {
                    parent = Some(*j);
                    break;
                }
                up = doc.nodes[p].parent;
            }
            joints.push(Joint { name: doc.nodes[*n].name.clone(), node: *n, parent, inverse_bind });
        }
        doc.skeleton = Some(Skeleton { joints });
    }
    if src.skins().len() > 1 {
        doc.warnings.push(format!("the file has {} skins; only the first is kept", src.skins().len()));
    }
    let joint_count = joint_of.len();

    let mut built: HashMap<(usize, bool), Vec<usize>> = HashMap::new();
    for node in src.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let skinned = first_skin.is_some() && node.skin().map(|s| s.index()) == first_skin.as_ref().map(|s| s.index());
        if node.skin().is_some() && !skinned {
            doc.warnings.push(format!("node {} uses a skin other than the first; its weights are dropped", doc.nodes[node.index()].name));
        }
        let key = (mesh.index(), skinned);
        if let std::collections::hash_map::Entry::Vacant(slot) = built.entry(key) {
            let mut made = Vec::new();
            let kept_names: Vec<String> = mesh.extras().as_ref().and_then(|raw| serde_json::from_str::<serde_json::Value>(raw.get()).ok()).and_then(|v| v.get("primitiveNames").cloned()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            for (pi, prim) in mesh.primitives().enumerate() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    doc.warnings.push(format!("mesh {} primitive {pi} is not a triangle list and was skipped", mesh.index()));
                    continue;
                }
                let reader = prim.reader(data);
                let Some(pos) = reader.read_positions() else { continue };
                let positions: Vec<[f32; 3]> = pos.collect();
                let n = positions.len();
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(ix) => ix.into_u32().collect(),
                    None => (0..n as u32).collect(),
                };
                let mut out = Mesh {
                    name: match (kept_names.get(pi).filter(|_| kept_names.len() == mesh.primitives().len()), mesh.name(), mesh.primitives().len()) {
                        (Some(kept), _, _) => kept.clone(),
                        (None, Some(name), 1) => name.to_string(),
                        (None, Some(name), _) => format!("{name}_{pi}"),
                        (None, None, _) => format!("mesh_{}_{pi}", mesh.index()),
                    },
                    positions,
                    indices: indices.as_chunks::<3>().0.iter().flatten().copied().collect(),
                    material: prim.material().index(),
                    ..Mesh::default()
                };
                out.normals = reader.read_normals().map(|it| it.collect()).unwrap_or_default();
                out.uvs = reader.read_tex_coords(0).map(|it| it.into_f32().collect()).unwrap_or_default();
                if out.normals.len() != n {
                    out.compute_normals();
                }
                if out.uvs.len() != n {
                    out.uvs.clear();
                }
                if skinned {
                    for set in 0..2u32 {
                        let (Some(j), Some(w)) = (reader.read_joints(set), reader.read_weights(set)) else { break };
                        let joints: Vec<[u16; 4]> = j.into_u16().collect();
                        let weights: Vec<[f32; 4]> = w.into_f32().collect();
                        if joints.len() != n || weights.len() != n || joints.iter().any(|v| v.iter().any(|x| *x as usize >= joint_count)) {
                            doc.warnings.push(format!("mesh {} has a malformed skin set and its weights were dropped", out.name));
                            out.skin.clear();
                            break;
                        }
                        out.skin.push(SkinSet { joints, weights });
                    }
                    out.normalize_weights();
                }
                let target_names: Vec<String> = mesh.extras().as_ref().and_then(|raw| serde_json::from_str::<serde_json::Value>(raw.get()).ok()).and_then(|v| v.get("targetNames").cloned()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
                for (ti, (dp, dn, _)) in reader.read_morph_targets().enumerate() {
                    let positions: Vec<[f32; 3]> = dp.map(|it| it.collect()).unwrap_or_else(|| vec![[0.0; 3]; n]);
                    let normals: Vec<[f32; 3]> = dn.map(|it| it.collect()).unwrap_or_default();
                    if positions.len() != n || (!normals.is_empty() && normals.len() != n) {
                        doc.warnings.push(format!("mesh {} has a malformed morph target {ti} and it was dropped", out.name));
                        continue;
                    }
                    out.morphs.push(Morph { name: target_names.get(ti).cloned().unwrap_or_else(|| format!("target_{ti}")), positions, normals });
                }
                let weights = mesh.weights().map(<[f32]>::to_vec).unwrap_or_default();
                out.morph_weights = (0..out.morphs.len()).map(|i| weights.get(i).copied().unwrap_or(0.0)).collect();
                doc.meshes.push(out);
                made.push(doc.meshes.len() - 1);
            }
            slot.insert(made);
        }
        let made = built[&key].clone();
        doc.nodes[node.index()].skinned = made.iter().any(|m| doc.meshes[*m].skinned());
        doc.nodes[node.index()].meshes = made;
    }
    {
        for (ai, anim) in src.animations().enumerate() {
            let mut found: std::collections::BTreeMap<usize, Keys> = std::collections::BTreeMap::new();
            let mut weighted: Vec<(usize, Vec<f32>, Vec<f32>)> = Vec::new();
            let mut scaled: std::collections::BTreeMap<usize, (Vec<f32>, Vec<[f32; 3]>)> = std::collections::BTreeMap::new();
            for channel in anim.channels() {
                let node = channel.target().node().index();
                let step = channel.sampler().interpolation() == gltf::animation::Interpolation::Step;
                if channel.target().property() == gltf::animation::Property::MorphTargetWeights {
                    let cubic = channel.sampler().interpolation() == gltf::animation::Interpolation::CubicSpline;
                    let reader = channel.reader(data);
                    if let (Some(times), Some(gltf::animation::util::ReadOutputs::MorphTargetWeights(w))) = (reader.read_inputs().map(|it| it.collect::<Vec<f32>>()), reader.read_outputs()) {
                        let all: Vec<f32> = w.into_f32().collect();
                        let per = if cubic { 3 } else { 1 };
                        if !times.is_empty() && all.len().is_multiple_of(times.len() * per) {
                            let count = all.len() / (times.len() * per);
                            let values: Vec<f32> = if cubic { (0..times.len()).flat_map(|k| all[(k * 3 + 1) * count..(k * 3 + 2) * count].to_vec()).collect() } else { all };
                            let (times, values) = stepped(step && count > 0, (times, values.chunks(count.max(1)).map(<[f32]>::to_vec).collect()));
                            weighted.push((node, times, values.concat()));
                        }
                    }
                    continue;
                }
                if !joint_of.contains_key(&node) {
                    continue;
                }
                let cubic = channel.sampler().interpolation() == gltf::animation::Interpolation::CubicSpline;
                let reader = channel.reader(data);
                let Some(times) = reader.read_inputs().map(|it| it.collect::<Vec<f32>>()) else { continue };
                let slot = found.entry(node).or_default();
                match reader.read_outputs() {
                    Some(gltf::animation::util::ReadOutputs::Rotations(r)) if channel.target().property() == gltf::animation::Property::Rotation => {
                        let all: Vec<[f32; 4]> = r.into_f32().collect();
                        let values: Vec<[f32; 4]> = if cubic { all.iter().skip(1).step_by(3).copied().collect() } else { all };
                        if values.len() == times.len() {
                            slot.0 = stepped(step, (times, values));
                        }
                    }
                    Some(gltf::animation::util::ReadOutputs::Translations(t)) if channel.target().property() == gltf::animation::Property::Translation => {
                        let all: Vec<[f32; 3]> = t.collect();
                        let values: Vec<[f32; 3]> = if cubic { all.iter().skip(1).step_by(3).copied().collect() } else { all };
                        if values.len() == times.len() {
                            slot.1 = stepped(step, (times, values));
                        }
                    }
                    Some(gltf::animation::util::ReadOutputs::Scales(sc)) if channel.target().property() == gltf::animation::Property::Scale => {
                        let all: Vec<[f32; 3]> = sc.collect();
                        let values: Vec<[f32; 3]> = if cubic { all.iter().skip(1).step_by(3).copied().collect() } else { all };
                        if values.len() == times.len() {
                            scaled.insert(node, stepped(step, (times, values)));
                        }
                    }
                    _ => {}
                }
            }
            let mut clip = Clip { name: anim.name().map_or_else(|| format!("Clip {}", ai + 1), str::to_string), source: "glTF".into(), fps: 30.0, ..Clip::default() };
            for (node, keys) in found {
                let (times, rotations, translations) = joined(keys, doc.nodes[node].rotation);
                if times.is_empty() {
                    continue;
                }
                clip.duration = clip.duration.max(times[times.len() - 1]);
                clip.tracks.push(Track { joint: doc.nodes[node].name.clone(), times, rotations, translations });
            }
            for (node, (times, scales)) in scaled {
                if times.is_empty() {
                    continue;
                }
                clip.duration = clip.duration.max(times[times.len() - 1]);
                clip.scales.push(frg_core::ScaleTrack { joint: doc.nodes[node].name.clone(), times, scales });
            }
            for (node, times, values) in weighted {
                let count = values.len() / times.len();
                for mi in doc.nodes[node].meshes.clone() {
                    if count == 0 || doc.meshes[mi].morphs.len() != count {
                        continue;
                    }
                    clip.duration = clip.duration.max(times[times.len() - 1]);
                    clip.morphs.push(frg_core::MorphTrack { mesh: mi, times: times.clone(), weights: values.chunks(count).map(<[f32]>::to_vec).collect() });
                }
            }
            if !clip.tracks.is_empty() || !clip.morphs.is_empty() || !clip.scales.is_empty() {
                doc.clips.push(clip);
            }
        }
    }
    if let Some(raw) = src.as_json().extras.as_ref() {
        if let Some(map) = serde_json::from_str::<serde_json::Value>(raw.get()).ok().and_then(|v| v.get("formrig").and_then(|f| f.as_object().cloned())) {
            doc.ext.extend(map);
        }
    }
    read_node_extras(&mut doc, src);
    vrm_in::read(&mut doc, bytes);
    if doc.meshes.is_empty() && doc.nodes.is_empty() {
        return Err("the glTF file has no meshes".into());
    }
    Ok(doc)
}
