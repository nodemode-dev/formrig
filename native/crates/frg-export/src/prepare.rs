use std::collections::{HashMap, HashSet};

use frg_core::{Document, Joint, Mesh, Node, SkinSet, IDENTITY};

use crate::profile::{visemes, Profile, Resolved};

pub struct Prepared {
    pub doc: Document,
    pub fixed: Vec<String>,
}

pub fn prepare(doc: &Document, p: &Profile, o: &Resolved) -> Prepared {
    let mut d = doc.clone();
    let mut fixed = Vec::new();
    let changed = bake_influences(&mut d, o.influences);
    if changed > 0 {
        fixed.push(format!("limited skin weights to {} influences per vertex and renormalised ({changed} vertices changed)", o.influences));
    }
    let turned = normalise_rotations(&mut d);
    if turned > 0 {
        fixed.push(format!("normalised {turned} node rotations"));
    }
    let reset = reset_skinned_nodes(&mut d);
    if reset > 0 {
        fixed.push(format!("reset the local transform of {reset} skinned mesh nodes to identity"));
    }
    if o.t_pose.unwrap_or(p.pose.as_deref() == Some("t")) {
        if let Some(note) = crate::tpose::bake(&mut d) {
            fixed.push(note);
        }
    }
    if let Some(name) = &p.root_joint {
        if let Some(note) = add_root(&mut d, name) {
            fixed.push(note);
        }
    }
    if p.viseme.is_some() {
        let renamed = rename_visemes(&mut d);
        if renamed > 0 {
            fixed.push(format!("renamed {renamed} viseme shapes to the VRChat codes"));
        }
    }
    Prepared { doc: d, fixed }
}

fn bake_influences(doc: &mut Document, cap: usize) -> usize {
    let mut changed = 0;
    for mesh in doc.meshes.iter_mut().filter(|m| m.skinned()) {
        changed += bake_mesh(mesh, cap);
    }
    changed
}

fn bake_mesh(mesh: &mut Mesh, cap: usize) -> usize {
    let n = mesh.positions.len();
    let mut rows: Vec<Vec<(u16, f32)>> = Vec::with_capacity(n);
    let mut changed = 0;
    for v in 0..n {
        let mut raw: Vec<(u16, f32)> = Vec::new();
        let mut total = 0.0f64;
        for set in &mesh.skin {
            if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
                for k in 0..4 {
                    total += w[k] as f64;
                    if w[k] > 0.0 {
                        raw.push((j[k], w[k]));
                    }
                }
            }
        }
        let mut merged: HashMap<u16, f32> = HashMap::new();
        for (j, w) in &raw {
            *merged.entry(*j).or_default() += *w;
        }
        let dirty = raw.len() > cap || merged.len() != raw.len() || (total - 1.0).abs() > 1e-6;
        let mut row: Vec<(u16, f32)> = merged.into_iter().collect();
        row.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if dirty {
            changed += 1;
            row.truncate(cap);
            let sum: f64 = row.iter().map(|r| r.1 as f64).sum();
            if sum > 0.0 {
                for r in row.iter_mut() {
                    r.1 = (r.1 as f64 / sum) as f32;
                }
            }
        }
        rows.push(row);
    }
    let sets = rows.iter().map(|r| r.len().div_ceil(4)).max().unwrap_or(0).max(1);
    let mut skin: Vec<SkinSet> = (0..sets).map(|_| SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] }).collect();
    for (v, row) in rows.iter().enumerate() {
        for (k, (j, w)) in row.iter().enumerate() {
            skin[k / 4].joints[v][k % 4] = *j;
            skin[k / 4].weights[v][k % 4] = *w;
        }
    }
    mesh.skin = skin;
    changed
}

fn normalise_rotations(doc: &mut Document) -> usize {
    let mut turned = 0;
    for node in doc.nodes.iter_mut() {
        if node.rotation.iter().any(|x| !x.is_finite()) {
            continue;
        }
        let len = node.rotation.iter().map(|x| x * x).sum::<f32>().sqrt();
        if (len - 1.0).abs() > 1e-6 {
            node.rotation = if len > 1e-12 { node.rotation.map(|x| x / len) } else { [0.0, 0.0, 0.0, 1.0] };
            turned += 1;
        }
    }
    turned
}

fn reset_skinned_nodes(doc: &mut Document) -> usize {
    let targets: Vec<usize> = (0..doc.nodes.len()).filter(|i| crate::check::skinned_node(doc, &doc.nodes[*i]) && crate::check::has_local_transform(&doc.nodes[*i])).collect();
    for i in &targets {
        let node = &mut doc.nodes[*i];
        node.translation = [0.0; 3];
        node.rotation = [0.0, 0.0, 0.0, 1.0];
        node.scale = [1.0; 3];
    }
    targets.len()
}

fn add_root(doc: &mut Document, name: &str) -> Option<String> {
    let sk = doc.skeleton.as_ref()?;
    let roots: Vec<usize> = (0..sk.joints.len()).filter(|i| sk.joints[*i].parent.is_none()).collect();
    if roots.is_empty() || sk.joints.iter().any(|j| j.name == name) {
        return None;
    }
    let root_nodes: Vec<usize> = roots.iter().map(|r| sk.joints[*r].node).collect();
    let anchor = if roots.len() == 1 { doc.nodes[root_nodes[0]].parent } else { None };
    let new_node = doc.nodes.len();
    for r in &root_nodes {
        if let Some(old) = doc.nodes[*r].parent {
            doc.nodes[old].children.retain(|c| c != r);
        }
        doc.nodes[*r].parent = Some(new_node);
    }
    doc.nodes.push(Node { name: name.to_string(), parent: anchor, children: root_nodes.clone(), ..Node::default() });
    if let Some(a) = anchor {
        doc.nodes[a].children.push(new_node);
    }
    let world = doc.world_matrices();
    let inverse_bind = if world[new_node].determinant().abs() > 1e-12 { world[new_node].inverse().to_cols_array() } else { IDENTITY };
    let sk = doc.skeleton.as_mut()?;
    let index = sk.joints.len();
    sk.joints.push(Joint { name: name.to_string(), node: new_node, parent: None, inverse_bind });
    for r in &roots {
        sk.joints[*r].parent = Some(index);
    }
    Some(format!("added a root joint {name} at the origin above {} root joint(s)", roots.len()))
}

fn rename_visemes(doc: &mut Document) -> usize {
    let spec = visemes();
    let mut renamed = 0;
    for mesh in doc.meshes.iter_mut() {
        let taken: HashSet<String> = mesh.morphs.iter().map(|m| m.name.clone()).collect();
        let mut used = taken.clone();
        for m in mesh.morphs.iter_mut() {
            let lower = m.name.to_ascii_lowercase();
            let Some(code) = lower.strip_prefix(spec.source_prefix.as_str()) else { continue };
            if spec.slots.iter().any(|s| s == code) && !used.contains(code) {
                used.remove(&m.name);
                used.insert(code.to_string());
                m.name = code.to_string();
                renamed += 1;
            }
        }
    }
    renamed
}
