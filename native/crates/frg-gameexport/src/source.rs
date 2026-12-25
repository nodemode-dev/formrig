use std::collections::HashMap;

use form3d_export::{Character, ClipFrames, Joint, Part, Surface};
use frg_core::{AlphaMode, Document};
use glam::{Mat4, Vec3};

pub struct Source {
    pub character: Character,
    pub scale: f32,
    pub skipped: Vec<String>,
    pub order: Vec<usize>,
}

pub fn metric(m: Mat4, s: f32) -> Mat4 {
    let mut out = m;
    out.w_axis = (m.w_axis.truncate() * s).extend(m.w_axis.w);
    out
}

fn parents_of(doc: &Document) -> Result<Vec<Option<usize>>, String> {
    let sk = doc.skeleton.as_ref().ok_or("the document has no skeleton")?;
    let mut joint_of_node: HashMap<usize, usize> = HashMap::new();
    for (j, joint) in sk.joints.iter().enumerate() {
        joint_of_node.entry(joint.node).or_insert(j);
    }
    let mut out = Vec::with_capacity(sk.joints.len());
    for (j, joint) in sk.joints.iter().enumerate() {
        if joint.node >= doc.nodes.len() {
            return Err(format!("joint {} names node {}, which does not exist", joint.name, joint.node));
        }
        let mut up = doc.nodes[joint.node].parent;
        let mut found = None;
        let mut guard = 0;
        while let Some(u) = up {
            guard += 1;
            if guard > doc.nodes.len() {
                return Err("the node tree has a loop".into());
            }
            match joint_of_node.get(&u) {
                Some(&p) if p != j => {
                    found = Some(p);
                    break;
                }
                _ => up = doc.nodes[u].parent,
            }
        }
        out.push(found);
    }
    Ok(out)
}

fn parents_first(parents: &[Option<usize>]) -> Result<Vec<usize>, String> {
    let n = parents.len();
    let mut placed = vec![false; n];
    let mut order = Vec::with_capacity(n);
    while order.len() < n {
        let before = order.len();
        for j in 0..n {
            if !placed[j] && parents[j].is_none_or(|p| placed[p]) {
                placed[j] = true;
                order.push(j);
            }
        }
        if order.len() == before {
            return Err("the skeleton's joints form a loop".into());
        }
    }
    Ok(order)
}

fn surface_of(doc: &Document, i: usize) -> Surface {
    let m = &doc.materials[i];
    let name = if m.name.trim().is_empty() { format!("material {i}") } else { m.name.clone() };
    let mut s = Surface::plain(&name, [m.base_color[0], m.base_color[1], m.base_color[2]], m.roughness);
    s.base_color[3] = m.base_color[3];
    s.emissive = m.emissive;
    s.metallic = m.metallic;
    s.double_sided = m.double_sided;
    s.blend = m.alpha_mode == AlphaMode::Blend || (m.alpha_mode == AlphaMode::Auto && m.base_color[3] < 0.999);
    s.alpha_cutoff = (m.alpha_mode == AlphaMode::Mask).then_some(m.alpha_cutoff);
    s
}

fn locals_of(world: &[Mat4], parents: &[Option<usize>]) -> Vec<Mat4> {
    world.iter().zip(parents).map(|(w, p)| p.map_or(*w, |p| world[p].inverse() * *w)).collect()
}

pub fn character(doc: &Document, keep_pose: bool) -> Result<Source, String> {
    let sk = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()).ok_or("the document has no skeleton; import a rigged character first")?;
    let scale = if doc.units.metres_per_unit > 0.0 { doc.units.metres_per_unit } else { 1.0 };
    let n = sk.joints.len();
    let parents_old = parents_of(doc)?;
    let order = parents_first(&parents_old)?;
    let mut new_of_old = vec![0usize; n];
    for (new, old) in order.iter().enumerate() {
        new_of_old[*old] = new;
    }
    let parents: Vec<Option<usize>> = order.iter().map(|o| parents_old[*o].map(|p| new_of_old[p])).collect();
    let mut ibm: Vec<Mat4> = Vec::with_capacity(n);
    let mut bind: Vec<Mat4> = Vec::with_capacity(n);
    for o in &order {
        let joint = &sk.joints[*o];
        let m = Mat4::from_cols_array(&joint.inverse_bind);
        if !m.is_finite() || m.determinant().abs() < 1e-18 {
            return Err(format!("joint {} has an inverse bind matrix that cannot be inverted", joint.name));
        }
        let m = metric(m, scale);
        bind.push(m.inverse());
        ibm.push(m);
    }
    let rest = locals_of(&bind, &parents);
    let joints: Vec<Joint> = (0..n)
        .map(|i| {
            let (s, r, t) = rest[i].to_scale_rotation_translation();
            Joint { name: sk.joints[order[i]].name.clone(), parent: parents[i], translation: t, rotation: r.normalize(), scale: s, inverse_bind: ibm[i] }
        })
        .collect();
    let pose = if keep_pose {
        let nodes = doc.world_matrices();
        let world: Vec<Mat4> = order.iter().map(|o| metric(nodes[sk.joints[*o].node], scale)).collect();
        let locals = locals_of(&world, &parents);
        let moved = locals.iter().zip(&rest).any(|(a, b)| a.to_cols_array().iter().zip(b.to_cols_array()).any(|(x, y)| (x - y).abs() > 1e-5));
        moved.then_some(locals)
    } else {
        None
    };
    let surfaces: Vec<Surface> = (0..doc.materials.len()).map(|i| surface_of(doc, i)).collect();
    let mut parts = Vec::new();
    let mut morph_weights = Vec::new();
    let mut skipped = Vec::new();
    for mesh in &doc.meshes {
        if !mesh.skinned() {
            skipped.push(mesh.name.clone());
            continue;
        }
        let mut m = mesh.clone();
        for p in m.positions.iter_mut() {
            *p = (Vec3::from(*p) * scale).to_array();
        }
        for morph in m.morphs.iter_mut() {
            for p in morph.positions.iter_mut() {
                *p = (Vec3::from(*p) * scale).to_array();
            }
        }
        for set in m.skin.iter_mut() {
            for row in set.joints.iter_mut() {
                for j in row.iter_mut() {
                    if (*j as usize) < n {
                        *j = new_of_old[*j as usize] as u16;
                    }
                }
            }
        }
        morph_weights.push((!mesh.morph_weights.is_empty()).then(|| mesh.morph_weights.clone()));
        let surface = mesh.material.filter(|k| *k < surfaces.len());
        parts.push(Part { mesh: m, colors: None, surface, reduced: None });
    }
    if parts.is_empty() {
        return Err("no mesh of the document is skinned to the skeleton".into());
    }
    let character = Character { name: doc.name.clone(), joints, parts, surfaces, pose, morph_weights };
    character.check()?;
    Ok(Source { character, scale, skipped, order })
}

pub fn clips(doc: &Document, source: &Source, wanted: &[usize], fps: f32) -> Result<Vec<ClipFrames>, String> {
    let sk = doc.skeleton.as_ref().ok_or("the document has no skeleton")?;
    let nodes: Vec<usize> = source.order.iter().map(|o| sk.joints[*o].node).collect();
    let parents: Vec<Option<usize>> = source.character.joints.iter().map(|j| j.parent).collect();
    let mut out = Vec::with_capacity(wanted.len());
    for index in wanted {
        let clip = doc.clips.get(*index).ok_or_else(|| format!("the document has no clip {index}"))?;
        let longest = clip.tracks.iter().filter_map(|t| t.times.last().copied()).fold(0.0f32, f32::max);
        let duration = if clip.duration > 0.0 { clip.duration } else { longest };
        let count = ((duration * fps).round() as usize).max(1) + 1;
        if count > 36_000 {
            return Err(format!("clip {} would have {count} frames at {fps} fps; lower fps", clip.name));
        }
        let mut frames = ClipFrames { name: clip.name.clone(), times: Vec::with_capacity(count), locals: Vec::with_capacity(count) };
        for i in 0..count {
            let t = (i as f32 / fps).min(duration);
            let world = frg_anim::world_at(doc, Some(clip), t)?;
            let joint_world: Vec<Mat4> = nodes.iter().map(|n| metric(world[*n], source.scale)).collect();
            frames.times.push(t);
            frames.locals.push(locals_of(&joint_world, &parents));
        }
        out.push(frames);
    }
    Ok(out)
}
