mod b64;
mod fbx;
mod gltf_in;
mod gltf_out;
mod obj;
mod ply;
mod project;
mod stl;

use std::path::Path;

use frg_core::{Document, Mesh, Node};

pub use gltf_out::{to_glb, to_gltf};
pub use project::{open as open_project, save as save_project, EXTENSION, MIME};

pub const IMPORT_EXTENSIONS: [&str; 7] = ["glb", "gltf", "vrm", "fbx", "obj", "stl", "ply"];
const MAX_FILE: u64 = 1024 * 1024 * 1024;

fn single(name: &str, mut mesh: Mesh) -> Document {
    if mesh.normals.len() != mesh.positions.len() {
        mesh.compute_normals();
    }
    let node = Node { name: name.to_string(), meshes: vec![0], ..Node::default() };
    Document { name: name.to_string(), meshes: vec![mesh], nodes: vec![node], ..Document::default() }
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
    doc.source_format = Some(ext);
    Ok(doc)
}
