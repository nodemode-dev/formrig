use std::collections::HashMap;

use frg_core::Mesh;

fn pick(count: usize, text: &str) -> Result<Option<usize>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let i: i64 = text.parse().map_err(|_| format!("bad OBJ index {text}"))?;
    let at = if i > 0 { i - 1 } else { count as i64 + i };
    if at < 0 || at as usize >= count {
        return Err(format!("OBJ index {text} is out of range"));
    }
    Ok(Some(at as usize))
}

fn floats<const N: usize>(parts: &[&str]) -> Result<[f32; N], String> {
    let mut out = [0.0f32; N];
    for (k, slot) in out.iter_mut().enumerate() {
        *slot = parts.get(k).ok_or("an OBJ line is missing a number")?.parse().map_err(|_| "an OBJ line has a bad number".to_string())?;
    }
    Ok(out)
}

pub fn read(text: &str, name: &str) -> Result<Mesh, String> {
    let mut v: Vec<[f32; 3]> = Vec::new();
    let mut vt: Vec<[f32; 2]> = Vec::new();
    let mut vn: Vec<[f32; 3]> = Vec::new();
    let mut mesh = Mesh { name: name.to_string(), ..Mesh::default() };
    let mut seen: HashMap<(usize, Option<usize>, Option<usize>), u32> = HashMap::new();
    let (mut any_uv, mut any_normal, mut all_normal) = (false, false, true);
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let parts: Vec<&str> = line.split_whitespace().collect();
        let Some((tag, rest)) = parts.split_first() else { continue };
        match *tag {
            "v" => v.push(floats::<3>(rest)?),
            "vt" => vt.push(floats::<2>(rest)?),
            "vn" => vn.push(floats::<3>(rest)?),
            "f" => {
                let mut corners = Vec::new();
                for item in rest {
                    let mut it = item.split('/');
                    let p = pick(v.len(), it.next().unwrap_or(""))?.ok_or("an OBJ face has no position")?;
                    let t = pick(vt.len(), it.next().unwrap_or(""))?;
                    let n = pick(vn.len(), it.next().unwrap_or(""))?;
                    let index = *seen.entry((p, t, n)).or_insert_with(|| {
                        mesh.positions.push(v[p]);
                        let uv = t.map_or([0.0, 0.0], |t| [vt[t][0], 1.0 - vt[t][1]]);
                        uvs.push(uv);
                        any_uv |= t.is_some();
                        match n {
                            Some(n) => {
                                normals.push(vn[n]);
                                any_normal = true;
                            }
                            None => {
                                normals.push([0.0, 1.0, 0.0]);
                                all_normal = false;
                            }
                        }
                        mesh.positions.len() as u32 - 1
                    });
                    corners.push(index);
                }
                for k in 1..corners.len().saturating_sub(1) {
                    mesh.indices.extend_from_slice(&[corners[0], corners[k], corners[k + 1]]);
                }
            }
            _ => {}
        }
    }
    if mesh.indices.is_empty() {
        return Err("the OBJ file has no faces".into());
    }
    if any_uv {
        mesh.uvs = uvs;
    }
    if any_normal && all_normal {
        mesh.normals = normals;
    } else {
        mesh.compute_normals();
    }
    Ok(mesh)
}
