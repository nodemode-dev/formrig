mod about;
mod acclaim_in;
mod b64;
mod bvh_out;
mod fbx;
mod fbx_anim;
mod fbx_out;
mod gltf_in;
mod gltf_out;
mod obj;
mod ply;
mod project;
mod stl;
mod vrm;

use std::path::Path;

use frg_core::{Document, Mesh, Node};

pub use about::{engine_version, APP_VERSION, ENGINE_PACK};
pub use fbx_out::{to_fbx, to_fbx_with, write_fbx_textures, FbxAxis, FbxOptions, FbxTextures, FbxUnit};
pub use gltf_out::{to_glb, to_gltf};
pub use project::{open as open_project, save as save_project, EXTENSION, MIME};
pub use bvh_out::to_bvh;
pub use vrm::{meta_set as vrm_meta_set, meta_value as vrm_meta, state as vrm_state, to_vrm, to_vrm0};

pub const IMPORT_EXTENSIONS: [&str; 7] = ["glb", "gltf", "vrm", "fbx", "obj", "stl", "ply"];
const MAX_FILE: u64 = 1024 * 1024 * 1024;

fn single(name: &str, mut mesh: Mesh) -> Document {
    if mesh.normals.len() != mesh.positions.len() {
        mesh.compute_normals();
    }
    let node = Node { name: name.to_string(), meshes: vec![0], ..Node::default() };
    Document { name: name.to_string(), meshes: vec![mesh], nodes: vec![node], ..Document::default() }
}

pub const MOTION_EXTENSIONS: [&str; 4] = ["fbx", "bvh", "asf", "amc"];
const MAX_MOTION: u64 = 256 * 1024 * 1024;

pub fn import_motions(path: &str) -> Result<Vec<frg_anim::Motion>, String> {
    import_motions_with(path, None, None)
}

pub fn import_motions_with(path: &str, companion: Option<&str>, fps: Option<f32>) -> Result<Vec<frg_anim::Motion>, String> {
    let location = Path::new(path);
    let ext = location.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let stem = location.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string();
    let meta = std::fs::metadata(location).map_err(|e| format!("could not read {path}: {e}"))?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(format!("{path} is not a regular file under 1 GB"));
    }
    match ext.as_str() {
        "fbx" => fbx_anim::read(path, &stem),
        "bvh" => {
            if meta.len() > MAX_MOTION {
                return Err(format!("{path} is larger than 256 MB"));
            }
            let text = std::fs::read(location).map_err(|e| format!("could not read {path}: {e}"))?;
            let file = location.file_name().and_then(|f| f.to_str()).unwrap_or(&stem);
            Ok(vec![frg_anim::parse_bvh(&String::from_utf8_lossy(&text), &stem, file)?])
        }
        "asf" | "amc" => acclaim_in::read(path, companion, fps),
        other => Err(format!("cannot import .{other} motion files; supported: fbx, bvh, asf with amc")),
    }
}

pub fn import_file(path: &str) -> Result<Document, String> {
    let location = Path::new(path);
    let ext = location.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let stem = location.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
    let meta = std::fs::metadata(location).map_err(|e| format!("could not read {path}: {e}"))?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err(format!("{path} is not a regular file under 1 GB"));
    }
    let read = || std::fs::read(location).map_err(|e| format!("could not read {path}: {e}"));
    let mut doc = match ext.as_str() {
        "glb" | "gltf" | "vrm" => gltf_in::read(&read()?, location.parent())?,
        "fbx" => fbx::read(path)?,
        "obj" => single(&stem, obj::read(&String::from_utf8_lossy(&read()?), &stem)?),
        "stl" => single(&stem, stl::read(&read()?, &stem)?),
        "ply" => single(&stem, ply::read(&read()?, &stem)?),
        other => return Err(format!("cannot import .{other} files; supported: glb, gltf, vrm, fbx, obj, stl, ply")),
    };
    doc.validate()?;
    doc.name = stem;
    if ext == "fbx" || ext == "vrm" {
        doc.units = frg_core::Units::named("m", "declared").unwrap_or_default();
    } else {
        doc.detect_units();
    }
    doc.source_format = Some(ext);
    Ok(doc)
}
