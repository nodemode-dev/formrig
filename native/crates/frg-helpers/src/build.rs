use frg_core::{Document, Joint, Node};
use glam::{Mat4, Vec3};

pub fn binds(doc: &Document) -> Vec<Mat4> {
    doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| Mat4::from_cols_array(&j.inverse_bind).inverse()).collect()).unwrap_or_default()
}

pub fn ibm(m: &Mat4) -> [f32; 16] {
    let mut a = m.inverse().to_cols_array();
    a[3] = 0.0;
    a[7] = 0.0;
    a[11] = 0.0;
    a[15] = 1.0;
    a
}

pub fn insert_joint(doc: &mut Document, name: &str, parent: usize, frame_of: &Mat4, bind_parent: &Mat4, at: Vec3) -> Result<usize, String> {
    let sk = doc.skeleton.as_mut().ok_or("the model has no skeleton")?;
    if sk.joints.iter().any(|j| j.name == name) {
        return Err(format!("a joint named {name} already exists"));
    }
    let mut h = *frame_of;
    h.w_axis = at.extend(1.0);
    let pnode = sk.joints[parent].node;
    let index = sk.joints.len();
    let node_index = doc.nodes.len();
    let mut node = Node { name: name.to_string(), parent: Some(pnode), ..Node::default() };
    node.set_matrix(bind_parent.inverse() * h);
    doc.nodes.push(node);
    doc.nodes[pnode].children.push(node_index);
    let sk = doc.skeleton.as_mut().ok_or("the model has no skeleton")?;
    sk.joints.push(Joint { name: name.to_string(), node: node_index, parent: Some(parent), inverse_bind: ibm(&h) });
    Ok(index)
}

pub fn drop_joints(doc: &mut Document, gone: &[bool]) {
    let Some(sk) = doc.skeleton.as_mut() else { return };
    let n = sk.joints.len();
    let mut map = vec![usize::MAX; n];
    let mut k = 0;
    for i in 0..n {
        if !gone[i] {
            map[i] = k;
            k += 1;
        }
    }
    let up = |sk: &frg_core::Skeleton, mut p: Option<usize>| -> Option<usize> {
        while let Some(q) = p {
            if q < n && !gone[q] {
                return Some(q);
            }
            p = sk.joints.get(q).and_then(|j| j.parent);
        }
        None
    };
    let parents: Vec<Option<usize>> = (0..n).map(|i| up(sk, sk.joints[i].parent)).collect();
    let dead_nodes: Vec<usize> = (0..n).filter(|i| gone[*i]).map(|i| sk.joints[i].node).collect();
    let old: Vec<Joint> = std::mem::take(&mut sk.joints);
    for (i, mut j) in old.into_iter().enumerate() {
        if gone[i] {
            continue;
        }
        j.parent = parents[i].map(|p| map[p]);
        sk.joints.push(j);
    }
    for mesh in doc.meshes.iter_mut() {
        for set in mesh.skin.iter_mut() {
            for (js, ws) in set.joints.iter_mut().zip(set.weights.iter_mut()) {
                for (jk, wk) in js.iter_mut().zip(ws.iter_mut()) {
                    let j = *jk as usize;
                    if j < n {
                        if gone[j] {
                            *jk = 0;
                            *wk = 0.0;
                        } else {
                            *jk = map[j] as u16;
                        }
                    }
                }
            }
        }
    }
    doc.skin_locks = doc.skin_locks.iter().filter(|j| **j < n && !gone[**j]).map(|j| map[*j]).collect();
    let mut kill = vec![false; doc.nodes.len()];
    for nd in dead_nodes {
        if nd < kill.len() {
            kill[nd] = true;
        }
    }
    let mut nmap = vec![usize::MAX; doc.nodes.len()];
    let mut c = 0;
    for i in 0..doc.nodes.len() {
        if !kill[i] {
            nmap[i] = c;
            c += 1;
        }
    }
    let world = doc.world_matrices();
    let anc = |i: usize, nodes: &[Node]| -> Option<usize> {
        let mut p = nodes[i].parent;
        while let Some(q) = p {
            if !kill[q] {
                return Some(q);
            }
            p = nodes[q].parent;
        }
        None
    };
    let ancs: Vec<Option<usize>> = (0..doc.nodes.len()).map(|i| anc(i, &doc.nodes)).collect();
    let mut next: Vec<Node> = Vec::with_capacity(c);
    for i in 0..doc.nodes.len() {
        if kill[i] {
            continue;
        }
        let mut node = doc.nodes[i].clone();
        if ancs[i] != doc.nodes[i].parent {
            let pw = ancs[i].map_or(Mat4::IDENTITY, |p| world[p]);
            node.set_matrix(pw.inverse() * world[i]);
        }
        node.parent = ancs[i].map(|p| nmap[p]);
        node.children.clear();
        next.push(node);
    }
    for i in 0..next.len() {
        if let Some(p) = next[i].parent {
            next[p].children.push(i);
        }
    }
    doc.nodes = next;
    if let Some(sk) = doc.skeleton.as_mut() {
        for j in sk.joints.iter_mut() {
            j.node = nmap[j.node];
        }
    }
}
