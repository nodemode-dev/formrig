use frg_core::Mesh;
use glam::Vec3;

fn push_triangle(mesh: &mut Mesh, stored: [f32; 3], tri: [[f32; 3]; 3]) {
    let computed = (Vec3::from(tri[1]) - Vec3::from(tri[0])).cross(Vec3::from(tri[2]) - Vec3::from(tri[0]));
    let normal = computed.try_normalize().unwrap_or_else(|| Vec3::from(stored).try_normalize().unwrap_or(Vec3::Y));
    let base = mesh.positions.len() as u32;
    for p in tri {
        mesh.positions.push(p);
        mesh.normals.push(normal.to_array());
    }
    mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
}

fn binary(bytes: &[u8], mesh: &mut Mesh) -> Result<(), String> {
    let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
    let f = |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    for t in 0..count {
        let at = 84 + t * 50;
        let v = |k: usize| [f(at + k * 12), f(at + k * 12 + 4), f(at + k * 12 + 8)];
        push_triangle(mesh, v(0), [v(1), v(2), v(3)]);
    }
    Ok(())
}

fn ascii(text: &str, mesh: &mut Mesh) -> Result<(), String> {
    let mut stored = [0.0f32; 3];
    let mut tri: Vec<[f32; 3]> = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let num = |from: usize| -> Result<[f32; 3], String> {
            let mut out = [0.0f32; 3];
            for (k, slot) in out.iter_mut().enumerate() {
                *slot = parts.get(from + k).ok_or("an STL line is missing a number")?.parse().map_err(|_| "an STL line has a bad number".to_string())?;
            }
            Ok(out)
        };
        match parts.as_slice() {
            ["facet", "normal", ..] => stored = num(2)?,
            ["vertex", ..] => {
                tri.push(num(1)?);
                if tri.len() == 3 {
                    push_triangle(mesh, stored, [tri[0], tri[1], tri[2]]);
                    tri.clear();
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn read(bytes: &[u8], name: &str) -> Result<Mesh, String> {
    let mut mesh = Mesh { name: name.to_string(), ..Mesh::default() };
    let is_binary = bytes.len() >= 84 && 84 + 50 * u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize == bytes.len();
    if is_binary {
        binary(bytes, &mut mesh)?;
    } else {
        ascii(&String::from_utf8_lossy(bytes), &mut mesh)?;
    }
    if mesh.indices.is_empty() {
        return Err("the STL file has no triangles".into());
    }
    Ok(mesh)
}
