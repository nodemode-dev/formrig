use form3d_export::glb::split;
use serde_json::{json, Value};

fn read(root: &Value, bin: &[u8], index: usize) -> Result<(Vec<f64>, usize), String> {
    let a = root.pointer(&format!("/accessors/{index}")).ok_or_else(|| format!("accessor {index} does not exist"))?;
    let count = a["count"].as_u64().unwrap_or(0) as usize;
    let comps = match a["type"].as_str().unwrap_or("") {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        other => return Err(format!("accessor {index} has type {other}")),
    };
    let size = match a["componentType"].as_u64().unwrap_or(0) {
        5121 => 1,
        5123 => 2,
        5125 | 5126 => 4,
        other => return Err(format!("accessor {index} has component type {other}")),
    };
    let ty = a["componentType"].as_u64().unwrap_or(0);
    let Some(view) = a["bufferView"].as_u64() else { return Ok((vec![0.0; count * comps], comps)) };
    let v = root.pointer(&format!("/bufferViews/{view}")).ok_or_else(|| format!("buffer view {view} does not exist"))?;
    let base = v["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    let stride = v["byteStride"].as_u64().map_or(size * comps, |s| s as usize);
    let mut out = Vec::with_capacity(count * comps);
    for e in 0..count {
        for c in 0..comps {
            let at = base + e * stride + c * size;
            let b = bin.get(at..at + size).ok_or_else(|| format!("accessor {index} runs past the binary chunk"))?;
            out.push(match ty {
                5121 => b[0] as f64,
                5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            });
        }
    }
    Ok((out, comps))
}

pub struct Facts {
    pub joints: usize,
    pub joint_names: Vec<String>,
    pub parts: Vec<Value>,
    pub animations: Vec<Value>,
    pub materials: usize,
    pub images: usize,
}

pub fn facts(glb: &[u8]) -> Result<Facts, String> {
    let (root, bin) = split(glb)?;
    let nodes = root["nodes"].as_array().cloned().unwrap_or_default();
    let skin_joints: Vec<usize> = root.pointer("/skins/0/joints").and_then(Value::as_array).map(|l| l.iter().filter_map(|j| j.as_u64().map(|j| j as usize)).collect()).unwrap_or_default();
    let joint_names: Vec<String> = skin_joints.iter().map(|j| nodes.get(*j).and_then(|n| n["name"].as_str()).unwrap_or("").to_string()).collect();
    let mut parts = Vec::new();
    for mesh in root["meshes"].as_array().cloned().unwrap_or_default() {
        let Some(prim) = mesh["primitives"].get(0) else { continue };
        let attr = |name: &str| prim["attributes"][name].as_u64().map(|a| a as usize);
        let vertices = attr("POSITION").and_then(|a| root.pointer(&format!("/accessors/{a}/count")).and_then(Value::as_u64)).unwrap_or(0) as usize;
        let (mut most, mut sum_error, mut out_of_range, mut sets) = (0usize, 0.0f64, 0usize, 0usize);
        while attr(&format!("JOINTS_{sets}")).is_some() {
            sets += 1;
        }
        if let (Some(j), Some(w)) = (attr("JOINTS_0"), attr("WEIGHTS_0")) {
            let (jv, _) = read(&root, bin, j)?;
            let (wv, _) = read(&root, bin, w)?;
            for v in 0..vertices {
                let mut total = 0.0;
                let mut used = 0;
                for c in 0..4 {
                    let weight = wv[v * 4 + c];
                    total += weight;
                    if weight > 0.0 {
                        used += 1;
                        if jv[v * 4 + c] as usize >= skin_joints.len() {
                            out_of_range += 1;
                        }
                    }
                }
                most = most.max(used);
                sum_error = sum_error.max((total - 1.0).abs());
            }
        }
        let targets = prim["targets"].as_array().cloned().unwrap_or_default();
        let (mut stored, mut dense) = (0usize, 0usize);
        for t in &targets {
            let a = t["POSITION"].as_u64().map(|a| a as usize);
            let accessor = a.and_then(|a| root.pointer(&format!("/accessors/{a}")));
            dense += vertices;
            stored += accessor.and_then(|a| a.pointer("/sparse/count")).and_then(Value::as_u64).unwrap_or(0) as usize;
        }
        parts.push(json!({
            "name": mesh["name"],
            "vertices": vertices,
            "influences_after": most,
            "joint_sets": sets,
            "weight_sum_error": sum_error,
            "joints_out_of_range": out_of_range,
            "morph_targets": targets.len(),
            "morph_deltas_stored": stored,
            "morph_deltas_dense": dense,
        }));
    }
    let animations = root["animations"].as_array().cloned().unwrap_or_default().iter().map(|a| json!({"name": a["name"], "channels": a["channels"].as_array().map_or(0, Vec::len)})).collect();
    Ok(Facts {
        joints: skin_joints.len(),
        joint_names,
        parts,
        animations,
        materials: root["materials"].as_array().map_or(0, Vec::len),
        images: root["images"].as_array().map_or(0, Vec::len),
    })
}
