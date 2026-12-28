use std::collections::HashMap;

use form3d_export::glb::split;
use frg_core::Document;
use serde_json::{json, Value};

const MAGIC: u32 = 0x4654_6C67;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

pub struct Carried {
    pub bytes: Vec<u8>,
    pub images: usize,
    pub skipped: Vec<String>,
}

fn take(root: &mut Value, key: &str) -> Vec<Value> {
    match root.get_mut(key).map(Value::take) {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

struct Pack<'a> {
    doc: &'a Document,
    bin: Vec<u8>,
    views: Vec<Value>,
    images: Vec<Value>,
    textures: Vec<Value>,
    texture_of: HashMap<usize, usize>,
    skipped: Vec<String>,
}

impl Pack<'_> {
    fn texture(&mut self, image: usize) -> Option<usize> {
        if let Some(t) = self.texture_of.get(&image) {
            return Some(*t);
        }
        let source = self.doc.images.get(image)?;
        let mime = source.mime.to_ascii_lowercase();
        let mime = if mime == "image/jpg" { "image/jpeg".to_string() } else { mime };
        if mime != "image/png" && mime != "image/jpeg" {
            self.skipped.push(format!("{}: {} is not PNG or JPEG", source.name, source.mime));
            return None;
        }
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": source.bytes.len() }));
        self.bin.extend_from_slice(&source.bytes);
        self.images.push(json!({ "bufferView": self.views.len() - 1, "mimeType": mime, "name": source.name }));
        self.textures.push(json!({ "sampler": 0, "source": self.images.len() - 1 }));
        self.texture_of.insert(image, self.textures.len() - 1);
        Some(self.textures.len() - 1)
    }
}

pub fn attach(glb: &[u8], doc: &Document) -> Result<Carried, String> {
    let (mut root, bin) = split(glb)?;
    let bin = bin.to_vec();
    let mut materials = take(&mut root, "materials");
    let mut samplers = take(&mut root, "samplers");
    let mut pack = Pack { doc, bin, views: take(&mut root, "bufferViews"), images: take(&mut root, "images"), textures: take(&mut root, "textures"), texture_of: HashMap::new(), skipped: Vec::new() };
    samplers.insert(0, json!({ "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497 }));
    for t in pack.textures.iter_mut() {
        if let Some(s) = t.get("sampler").and_then(Value::as_u64) {
            t["sampler"] = json!(s + 1);
        }
    }
    for (i, source) in doc.materials.iter().enumerate() {
        let Some(m) = materials.get_mut(i) else { break };
        if let Some(t) = source.base_tex.and_then(|k| pack.texture(k)) {
            m["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": t });
        }
        if let Some(t) = source.metal_rough_tex.and_then(|k| pack.texture(k)) {
            m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({ "index": t });
        }
        if let Some(t) = source.normal_tex.and_then(|k| pack.texture(k)) {
            m["normalTexture"] = json!({ "index": t, "scale": source.normal_scale });
        }
        if let Some(t) = source.occlusion_tex.and_then(|k| pack.texture(k)) {
            m["occlusionTexture"] = json!({ "index": t, "strength": source.occlusion_strength });
        }
        if let Some(t) = source.emissive_tex.and_then(|k| pack.texture(k)) {
            m["emissiveTexture"] = json!({ "index": t });
            if m.get("emissiveFactor").is_none() {
                m["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
            }
        }
    }
    let images = pack.images.len();
    let mut bin = pack.bin;
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    root["materials"] = Value::Array(materials);
    root["samplers"] = Value::Array(samplers);
    if !pack.images.is_empty() {
        root["images"] = Value::Array(pack.images);
        root["textures"] = Value::Array(pack.textures);
    }
    root["bufferViews"] = Value::Array(pack.views);
    root["buffers"] = json!([{ "byteLength": bin.len() }]);
    let mut text = serde_json::to_vec(&root).map_err(|e| e.to_string())?;
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&JSON_CHUNK.to_le_bytes());
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&BIN_CHUNK.to_le_bytes());
    out.extend_from_slice(&bin);
    Ok(Carried { bytes: out, images, skipped: pack.skipped })
}
