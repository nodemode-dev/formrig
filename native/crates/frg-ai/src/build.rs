use std::collections::HashMap;
use std::time::Instant;

use frg_core::{Document, Joint, Node, Skeleton, SkinSet, Stage};
use glam::{Mat4, Quat, Vec3};
use serde_json::{json, Value};

use crate::input::{parents_first, Input, JointIn, WeightsIn};
use crate::store;

const PRUNE: f32 = 0.01;

#[derive(Debug, Clone)]
pub struct Applied {
    pub bound: &'static str,
    pub joints: usize,
    pub mapped: usize,
    pub convention: Option<String>,
    pub rows_used: usize,
    pub rows_unknown: usize,
    pub vertices_from_rows: usize,
    pub vertices_from_voxel: usize,
    pub seconds: f64,
    pub warnings: Vec<String>,
}

impl Applied {
    pub fn json(&self) -> Value {
        json!({
            "bound": self.bound,
            "joints": self.joints,
            "mapped": self.mapped,
            "convention": self.convention,
            "rows_used": self.rows_used,
            "rows_unknown": self.rows_unknown,
            "vertices_from_rows": self.vertices_from_rows,
            "vertices_from_voxel": self.vertices_from_voxel,
            "seconds": (self.seconds * 1000.0).round() / 1000.0,
            "warnings": self.warnings,
        })
    }
}

pub(crate) fn ibm(m: &Mat4) -> [f32; 16] {
    let mut a = m.inverse().to_cols_array();
    a[3] = 0.0;
    a[7] = 0.0;
    a[11] = 0.0;
    a[15] = 1.0;
    a
}

fn orientations(pos: &[Vec3], parent: &[Option<usize>]) -> Vec<Quat> {
    let n = pos.len();
    let mut size = vec![1usize; n];
    for i in (0..n).rev() {
        if let Some(p) = parent[i] {
            size[p] += size[i];
        }
    }
    let mut main: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        if let Some(p) = parent[i] {
            if main[p].is_none_or(|c| size[i] > size[c]) {
                main[p] = Some(i);
            }
        }
    }
    let mut dir = vec![Vec3::Y; n];
    for i in 0..n {
        let own = main[i].and_then(|c| (pos[c] - pos[i]).try_normalize());
        dir[i] = own.or_else(|| parent[i].map(|p| dir[p])).unwrap_or(Vec3::Y);
    }
    dir.into_iter().map(|d| Quat::from_rotation_arc(Vec3::Y, d)).collect()
}

fn remove_nodes(doc: &mut Document, gone: &[bool]) {
    let world = doc.world_matrices();
    let n = doc.nodes.len();
    let mut map = vec![usize::MAX; n];
    let mut k = 0;
    for i in 0..n {
        if !gone[i] {
            map[i] = k;
            k += 1;
        }
    }
    let ancestor = |i: usize| -> Option<usize> {
        let mut p = doc.nodes[i].parent;
        while let Some(q) = p {
            if !gone[q] {
                return Some(q);
            }
            p = doc.nodes[q].parent;
        }
        None
    };
    let ancs: Vec<Option<usize>> = (0..n).map(ancestor).collect();
    let mut next: Vec<Node> = Vec::with_capacity(k);
    for i in 0..n {
        if gone[i] {
            continue;
        }
        let mut node = doc.nodes[i].clone();
        if ancs[i] != doc.nodes[i].parent {
            let pw = ancs[i].map_or(Mat4::IDENTITY, |p| world[p]);
            node.set_matrix(pw.inverse() * world[i]);
        }
        node.parent = ancs[i].map(|p| map[p]);
        node.children.clear();
        next.push(node);
    }
    for i in 0..next.len() {
        if let Some(p) = next[i].parent {
            next[p].children.push(i);
        }
    }
    doc.nodes = next;
}

pub(crate) fn attach(doc: &mut Document, joints: &[JointIn], order: &[usize]) {
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(r, i)| (joints[*i].name.as_str(), r)).collect();
    let sorted: Vec<&JointIn> = order.iter().map(|i| &joints[*i]).collect();
    let parent: Vec<Option<usize>> = sorted.iter().map(|j| j.parent.as_deref().map(|p| rank[p])).collect();
    let pos: Vec<Vec3> = sorted.iter().map(|j| Vec3::from(j.position)).collect();
    let rot = orientations(&pos, &parent);
    let base = doc.nodes.len();
    let mut world: Vec<Mat4> = Vec::with_capacity(sorted.len());
    let mut skeleton = Skeleton::default();
    for (i, j) in sorted.iter().enumerate() {
        let w = Mat4::from_rotation_translation(rot[i], pos[i]);
        let up = parent[i].map_or(Mat4::IDENTITY, |p| world[p]);
        let mut node = Node { name: j.name.clone(), parent: parent[i].map(|p| base + p), ..Node::default() };
        node.set_matrix(up.inverse() * w);
        doc.nodes.push(node);
        if let Some(p) = parent[i] {
            doc.nodes[base + p].children.push(base + i);
        }
        skeleton.joints.push(Joint { name: j.name.clone(), node: base + i, parent: parent[i], inverse_bind: ibm(&w) });
        world.push(w);
    }
    doc.skeleton = Some(skeleton);
}

pub fn canonical_of(joints: &[JointIn]) -> Result<std::collections::BTreeMap<String, String>, String> {
    let order = parents_first(joints)?;
    let mut scratch = Document::default();
    attach(&mut scratch, joints, &order);
    Ok(frg_convert::canonical_map(&scratch))
}

type Sparse = Vec<(u16, f32)>;

fn finish(s: &mut Sparse, cap: usize) {
    s.sort_by_key(|e| e.0);
    let mut merged: Sparse = Vec::with_capacity(s.len());
    for e in s.drain(..) {
        match merged.last_mut() {
            Some(last) if last.0 == e.0 => last.1 += e.1,
            _ => merged.push(e),
        }
    }
    *s = merged;
    s.retain(|e| e.1.is_finite() && e.1 > 0.0);
    let total: f32 = s.iter().map(|e| e.1).sum();
    if s.is_empty() || total <= 0.0 {
        return;
    }
    s.iter_mut().for_each(|e| e.1 /= total);
    s.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    let keep: Sparse = s.iter().copied().filter(|e| e.1 >= PRUNE).collect();
    *s = if keep.is_empty() { vec![s[0]] } else { keep };
    s.truncate(cap.max(1));
    let total: f64 = s.iter().map(|e| e.1 as f64).sum();
    for e in s.iter_mut() {
        e.1 = (e.1 as f64 / total) as f32;
    }
    let sum: f64 = s.iter().map(|e| e.1 as f64).sum();
    s[0].1 += (1.0 - sum) as f32;
    let sum: f64 = s.iter().map(|e| e.1 as f64).sum();
    if (sum - 1.0).abs() > 1e-7 {
        s[0].1 += (1.0 - sum) as f32;
    }
}

pub(crate) fn sparse_rows(weights: &WeightsIn, names: &HashMap<&str, u16>, vertices: usize, cap: usize) -> Result<(Vec<Sparse>, usize, usize), String> {
    let mut per: Vec<Sparse> = vec![Vec::new(); vertices];
    let (mut used, mut unknown) = (0usize, 0usize);
    for (v, name, w) in &weights.rows {
        let v = *v as usize;
        if v >= vertices {
            return Err(format!("a weight row names vertex {v} but mesh {} has {vertices} vertices", weights.mesh));
        }
        match names.get(name.as_str()) {
            Some(j) => {
                per[v].push((*j, *w));
                used += 1;
            }
            None => unknown += 1,
        }
    }
    if used == 0 {
        return Err("none of the weight rows names a joint of the skeleton".into());
    }
    per.iter_mut().for_each(|s| finish(s, cap));
    Ok((per, used, unknown))
}

pub fn apply(doc: &mut Document, input: &Input, order: &[usize]) -> Result<Applied, String> {
    let started = Instant::now();
    if doc.meshes.is_empty() {
        return Err("import a mesh first".into());
    }
    let sorted_names: Vec<&str> = order.iter().map(|i| input.joints[*i].name.as_str()).collect();
    let names: HashMap<&str, u16> = sorted_names.iter().enumerate().map(|(i, n)| (*n, i as u16)).collect();
    type Prepared = (usize, (Vec<Sparse>, usize, usize));
    let mut prepared: Vec<Prepared> = Vec::new();
    for w in input.weights.iter().chain(input.extra.iter()) {
        let count = doc.meshes.get(w.mesh).ok_or_else(|| format!("weights name mesh {} but the document has {}", w.mesh, doc.meshes.len()))?.vertex_count();
        prepared.push((w.mesh, sparse_rows(w, &names, count, input.max_influences)?));
    }
    frg_skin::flatten(doc);
    for ni in 0..doc.nodes.len() {
        if doc.nodes[ni].meshes.iter().any(|m| doc.meshes.get(*m).is_some_and(|m| m.skinned())) {
            let node = &mut doc.nodes[ni];
            node.translation = [0.0; 3];
            node.rotation = [0.0, 0.0, 0.0, 1.0];
            node.scale = [1.0; 3];
            if let Some(p) = node.parent.take() {
                doc.nodes[p].children.retain(|c| *c != ni);
            }
        }
    }
    if let Some(old) = doc.skeleton.take() {
        let mut gone = vec![false; doc.nodes.len()];
        for j in &old.joints {
            if let Some(g) = gone.get_mut(j.node) {
                *g = true;
            }
        }
        remove_nodes(doc, &gone);
    }
    for mesh in doc.meshes.iter_mut() {
        mesh.skin.clear();
    }
    for node in doc.nodes.iter_mut() {
        node.skinned = false;
    }
    attach(doc, &input.joints, order);
    doc.skin_locks.clear();
    doc.ext.remove("paint_layers");
    doc.rig.stage = Stage::Skeleton;
    doc.rig.provisional_skin = false;
    let mut warnings = Vec::new();
    let (mut used, mut unknown, mut from_rows, mut from_voxel) = (0, 0, 0, 0);
    let mut bound = "voxel";
    let options = frg_skin::Options { max_influences: input.max_influences, ..frg_skin::Options::default() };
    match prepared.is_empty() {
        false => {
            bound = "weights";
            for (_, (_, u, k)) in &prepared {
                used += u;
                unknown += k;
            }
            let missing: usize = prepared.iter().map(|(_, (rows, _, _))| rows.iter().filter(|s| s.is_empty()).count()).sum();
            let uncovered = doc.meshes.len() - prepared.len();
            if missing > 0 || uncovered > 0 {
                frg_skin::bind(doc, &options)?;
                if uncovered > 0 {
                    warnings.push(format!("the other {uncovered} {} bound by the default voxel bind", if uncovered == 1 { "mesh was" } else { "meshes were" }));
                }
                if missing > 0 {
                    warnings.push(format!("{missing} {} no weight rows and kept the default voxel bind", if missing == 1 { "vertex had" } else { "vertices had" }));
                }
            }
            let sets = if input.max_influences > 4 { 2 } else { 1 };
            for (mi, mesh) in doc.meshes.iter_mut().enumerate() {
                let n = mesh.positions.len();
                if mesh.skin.len() != sets {
                    mesh.skin = (0..sets).map(|_| SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] }).collect();
                }
                if let Some((_, (rows, _, _))) = prepared.iter().find(|(m, _)| *m == mi) {
                    for (v, s) in rows.iter().enumerate() {
                        if s.is_empty() {
                            continue;
                        }
                        for slot in 0..sets * 4 {
                            let (j, x) = s.get(slot).copied().unwrap_or((0, 0.0));
                            mesh.skin[slot / 4].joints[v][slot % 4] = j;
                            mesh.skin[slot / 4].weights[v][slot % 4] = x;
                        }
                        from_rows += 1;
                    }
                    from_voxel += n - rows.iter().filter(|s| !s.is_empty()).count();
                } else {
                    from_voxel += n;
                }
            }
            for node in doc.nodes.iter_mut() {
                node.skinned = !node.meshes.is_empty();
            }
            doc.rig.stage = Stage::Bound;
        }
        true => {
            frg_skin::bind(doc, &options)?;
            from_voxel = doc.meshes.iter().map(|m| m.vertex_count()).sum();
        }
    }
    let mut mapped = 0;
    let mut convention = None;
    if !frg_convert::canonical_map(doc).is_empty() {
        let report = frg_convert::preserve(doc)?;
        mapped = report.get("mapped").and_then(Value::as_u64).unwrap_or(0) as usize;
        convention = report.get("convention").and_then(Value::as_str).map(str::to_string);
    }
    doc.dirty = true;
    store::note_applied(doc, &input.source, input.joints.len(), bound);
    Ok(Applied { bound, joints: input.joints.len(), mapped, convention, rows_used: used, rows_unknown: unknown, vertices_from_rows: from_rows, vertices_from_voxel: from_voxel, seconds: started.elapsed().as_secs_f64(), warnings })
}
