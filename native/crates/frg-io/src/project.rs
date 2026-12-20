use std::io::{Cursor, Read, Write};

use frg_core::Document;
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;

pub const EXTENSION: &str = "frig";
pub const MIME: &str = "application/x-formrig";
const FORMAT: &str = "formrig-project";
const MANIFEST: &str = "manifest.json";
const SCENE: &str = "scene.glb";
const VERSION: u64 = 1;
const MAX_ENTRIES: usize = 64;
const MAX_JSON: u64 = 16 * 1024 * 1024;
const MAX_SCENE: u64 = 1024 * 1024 * 1024;

pub fn save(doc: &Document, app_version: &str) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut manifest = json!({"format": FORMAT, "version": VERSION, "app_version": app_version, "engine": {"name": crate::ENGINE_PACK, "version": crate::engine_version()}, "name": doc.name});
    if doc.rig != frg_core::Rig::default() {
        manifest["rig"] = doc.rig.state();
    }
    if !doc.clips.is_empty() {
        manifest["clips"] = Value::Array(doc.clips.iter().map(|c| json!({"name": c.name, "source": c.source, "fps": c.fps})).collect());
    }
    if !doc.skin_locks.is_empty() {
        manifest["skin_locks"] = json!(doc.skin_locks);
    }
    manifest["units"] = doc.units.state();
    if !doc.ext.is_empty() {
        manifest["ext"] = json!(doc.ext);
    }
    let manifest = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    let scene = crate::gltf_out::to_glb(doc)?;
    zip.start_file(MANIFEST, options).map_err(|e| e.to_string())?;
    zip.write_all(&manifest).map_err(|e| e.to_string())?;
    zip.start_file(SCENE, options).map_err(|e| e.to_string())?;
    zip.write_all(&scene).map_err(|e| e.to_string())?;
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

fn read_entry(zip: &mut zip::ZipArchive<Cursor<Vec<u8>>>, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut entry = zip.by_name(name).map_err(|_| format!("the project is missing {name}"))?;
    if entry.size() > limit {
        return Err(format!("{name} is larger than {} MiB uncompressed", limit / 1024 / 1024));
    }
    let mut data = Vec::new();
    entry.by_ref().take(limit + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err(format!("{name} is larger than {} MiB uncompressed", limit / 1024 / 1024));
    }
    Ok(data)
}

pub fn open(bytes: Vec<u8>) -> Result<Document, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a formrig project (not a zip): {e}"))?;
    if zip.len() > MAX_ENTRIES {
        return Err(format!("the project holds {} entries; the limit is {MAX_ENTRIES}", zip.len()));
    }
    let manifest: Value = serde_json::from_slice(&read_entry(&mut zip, MANIFEST, MAX_JSON)?).map_err(|e| format!("{MANIFEST} is not JSON: {e}"))?;
    if manifest.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err("not a formrig project".into());
    }
    let version = manifest.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version == 0 || version > VERSION {
        return Err(format!("project version {version} is not supported (this engine reads version {VERSION})"));
    }
    let scene = read_entry(&mut zip, SCENE, MAX_SCENE)?;
    let mut doc = crate::gltf_in::read(&scene, None)?;
    doc.name = manifest.get("name").and_then(Value::as_str).unwrap_or("Untitled").to_string();
    doc.source_format = Some(EXTENSION.to_string());
    if let Some(rig) = manifest.get("rig") {
        doc.rig = frg_core::Rig::from_state(rig);
    }
    if let Some(meta) = manifest.get("clips").and_then(Value::as_array) {
        let mut used = vec![false; meta.len()];
        for clip in &mut doc.clips {
            let hit = meta.iter().enumerate().find(|(i, m)| !used[*i] && m.get("name").and_then(Value::as_str) == Some(clip.name.as_str()));
            if let Some((i, m)) = hit {
                used[i] = true;
                clip.source = m.get("source").and_then(Value::as_str).unwrap_or("").to_string();
                if let Some(fps) = m.get("fps").and_then(Value::as_f64).filter(|f| *f > 0.0) {
                    clip.fps = fps as f32;
                }
            }
        }
    }
    if let Some(locks) = manifest.get("skin_locks").and_then(Value::as_array) {
        let count = doc.skeleton.as_ref().map_or(0, |s| s.joints.len());
        doc.skin_locks = locks.iter().filter_map(Value::as_u64).map(|v| v as usize).filter(|v| *v < count).collect();
    }
    match manifest.get("units").and_then(frg_core::Units::from_state) {
        Some(u) => doc.units = u,
        None => doc.detect_units(),
    }
    if let Some(ext) = manifest.get("ext").and_then(Value::as_object) {
        doc.ext =ext.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    }
    Ok(doc)
}
