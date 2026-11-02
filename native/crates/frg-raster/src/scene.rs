use frg_core::Document;
use frg_face::{components, head_region};
use glam::{Mat4, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Skin,
    Eye,
    Mouth,
    Brow,
}

#[derive(Debug, Clone, Copy)]
pub struct Tri {
    pub p: [Vec3; 3],
    pub n: [Vec3; 3],
    pub role: Role,
    pub tag: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct Eye {
    pub centre: Vec3,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub tris: Vec<Tri>,
    pub eyes: Vec<Eye>,
    pub forward: Vec3,
    pub center: Vec3,
    pub height: f32,
    pub parts: Vec<String>,
}

fn node_matrix(doc: &Document, mi: usize) -> Mat4 {
    let mesh = &doc.meshes[mi];
    if mesh.skinned() {
        return Mat4::IDENTITY;
    }
    let world = doc.world_matrices();
    doc.nodes.iter().position(|n| n.meshes.contains(&mi)).map_or(Mat4::IDENTITY, |ni| world[ni])
}

fn smooth_normals(pos: &[Vec3], idx: &[u32]) -> Vec<Vec3> {
    let mut acc = vec![Vec3::ZERO; pos.len()];
    for t in idx.as_chunks::<3>().0 {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        if a >= pos.len() || b >= pos.len() || c >= pos.len() {
            continue;
        }
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]);
        acc[a] += n;
        acc[b] += n;
        acc[c] += n;
    }
    acc.into_iter().map(|n| n.normalize_or_zero()).collect()
}

fn role_of(role: &str) -> Option<Role> {
    match role {
        "skin" => Some(Role::Skin),
        "eyeball_l" | "eyeball_r" => Some(Role::Eye),
        "teeth_upper" | "teeth_lower" | "tongue" => Some(Role::Mouth),
        "brows" => Some(Role::Brow),
        _ => None,
    }
}

pub fn build(doc: &Document, forward: Vec3) -> Result<Scene, String> {
    let mut state = frg_face::state(doc);
    let mut owned;
    let mut work = doc;
    if state.parts.is_empty() {
        owned = doc.clone();
        frg_face::classify_parts(&mut owned)?;
        state = frg_face::state(&owned);
        work = &owned;
    }
    let region = head_region(work).ok_or("no face skin part was found; run face.parts and set the skin part by hand")?;
    let mut claimed: Vec<Vec<bool>> = work.meshes.iter().map(|m| vec![false; m.indices.len() / 3]).collect();
    let mut tris: Vec<Tri> = Vec::new();
    let mut eyes: Vec<Eye> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut skin_masks: Vec<(usize, Vec<bool>)> = Vec::new();
    for (k, mi) in region.meshes.iter().enumerate() {
        skin_masks.push((*mi, region.masks[k].clone()));
    }
    let order = [Role::Eye, Role::Mouth, Role::Brow, Role::Skin];
    for want in order {
        for part in state.parts.iter().filter(|p| role_of(&p.role) == Some(want)) {
            let Some(mesh) = work.meshes.get(part.mesh) else { continue };
            let n = mesh.positions.len();
            let mask: Vec<bool> = if want == Role::Skin {
                match skin_masks.iter().find(|(m, _)| *m == part.mesh) {
                    Some((_, m)) => m.clone(),
                    None => continue,
                }
            } else {
                match part.component {
                    Some(k) => components(mesh).iter().map(|c| *c as usize == k).collect(),
                    None => vec![true; n],
                }
            };
            let m = node_matrix(work, part.mesh);
            let pos: Vec<Vec3> = mesh.positions.iter().map(|p| m.transform_point3(Vec3::from(*p))).collect();
            let nor = smooth_normals(&pos, &mesh.indices);
            let mut tag = 0u16;
            if want == Role::Eye {
                let sel: Vec<Vec3> = (0..n).filter(|v| mask[*v]).map(|v| pos[v]).collect();
                if sel.is_empty() {
                    continue;
                }
                let centre = sel.iter().copied().sum::<Vec3>() / sel.len() as f32;
                let radius = sel.iter().map(|p| (*p - centre).length()).sum::<f32>() / sel.len() as f32;
                tag = eyes.len() as u16;
                eyes.push(Eye { centre, radius });
            }
            let mut used = 0usize;
            for (ti, t) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
                let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
                if a >= n || b >= n || c >= n || claimed[part.mesh][ti] || !(mask[a] && mask[b] && mask[c]) {
                    continue;
                }
                claimed[part.mesh][ti] = true;
                used += 1;
                tris.push(Tri { p: [pos[a], pos[b], pos[c]], n: [nor[a], nor[b], nor[c]], role: want, tag });
            }
            if used > 0 {
                names.push(format!("{}:{}", part.mesh, part.role));
            }
        }
    }
    let skin: Vec<&Tri> = tris.iter().filter(|t| t.role == Role::Skin).collect();
    if skin.is_empty() {
        return Err("the face skin part has no triangles inside the head region".into());
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for t in &skin {
        for p in t.p {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if hi.y - lo.y > 0.6 {
        let cut = hi.y - (hi.y - lo.y) * 0.145;
        tris.retain(|t| t.p.iter().all(|p| p.y >= cut - 0.02));
        lo.y = cut;
    }
    let height = hi.y - lo.y;
    if height.is_nan() || height <= 1e-4 {
        return Err("the head region is degenerate".into());
    }
    Ok(Scene { tris, eyes, forward: forward.normalize_or_zero(), center: (lo + hi) * 0.5, height, parts: names })
}
