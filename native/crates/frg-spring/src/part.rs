use std::cmp::Reverse;
use std::collections::{BinaryHeap, BTreeMap, HashMap};

use frg_core::{Document, Mesh, SkinSet};
use glam::{Mat3, Mat4, Quat, Vec3};
use serde_json::{json, Value};

use crate::chain::Overrides;
use crate::model::{self, JointDef, Spring, BUILD_KEY};
use crate::skelops;

const FACE_WORDS: [&str; 9] = ["eye", "jaw", "tongue", "teeth", "tooth", "lid", "brow", "lip", "cheek"];

pub struct Part {
    pub mesh: usize,
    pub component: usize,
    pub vertices: Vec<u32>,
    pub wid: Vec<u32>,
    pub first: Vec<u32>,
    pub nodes: Vec<u32>,
    pub edges: Vec<(u32, u32)>,
    pub pos: Vec<Vec3>,
}

pub(crate) fn world_positions(doc: &Document) -> Vec<Vec<Vec3>> {
    let world = doc.world_matrices();
    let mut out: Vec<Option<Vec<Vec3>>> = vec![None; doc.meshes.len()];
    for (ni, node) in doc.nodes.iter().enumerate() {
        for &mi in &node.meshes {
            let Some(mesh) = doc.meshes.get(mi) else { continue };
            if out[mi].is_some() {
                continue;
            }
            let m = if mesh.skinned() { Mat4::IDENTITY } else { world[ni] };
            out[mi] = Some(mesh.positions.iter().map(|p| m.transform_point3(Vec3::from(*p))).collect());
        }
    }
    doc.meshes.iter().zip(out).map(|(m, p)| p.unwrap_or_else(|| m.positions.iter().map(|p| Vec3::from(*p)).collect())).collect()
}

fn find_root(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        parent[x as usize] = parent[parent[x as usize] as usize];
        x = parent[x as usize];
    }
    x
}

struct Welded {
    wid: Vec<u32>,
    first: Vec<u32>,
    group: Vec<u32>,
    groups: usize,
    orphans: bool,
    tris: Vec<[u32; 3]>,
}

fn weld(mesh: &Mesh, pos: &[Vec3], eps: f32) -> Welded {
    let n = pos.len();
    let mut seen: HashMap<[i64; 3], u32> = HashMap::with_capacity(n);
    let mut wid: Vec<u32> = Vec::with_capacity(n);
    let mut first: Vec<u32> = Vec::new();
    for (i, q) in pos.iter().enumerate() {
        let key = [(q.x / eps).round() as i64, (q.y / eps).round() as i64, (q.z / eps).round() as i64];
        let next = seen.len() as u32;
        let id = *seen.entry(key).or_insert(next);
        if id == next {
            first.push(i as u32);
        }
        wid.push(id);
    }
    let wn = first.len();
    let mut parent: Vec<u32> = (0..wn as u32).collect();
    let mut used = vec![false; wn];
    let mut tris: Vec<[u32; 3]> = Vec::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        if t.iter().any(|i| *i as usize >= n) {
            continue;
        }
        let (a, b, c) = (wid[t[0] as usize], wid[t[1] as usize], wid[t[2] as usize]);
        if a == b || b == c || a == c {
            continue;
        }
        tris.push([a, b, c]);
        for x in [a, b, c] {
            used[x as usize] = true;
        }
        let (ra, rb) = (find_root(&mut parent, a), find_root(&mut parent, b));
        parent[rb as usize] = ra;
        let (ra, rc) = (find_root(&mut parent, a), find_root(&mut parent, c));
        parent[rc as usize] = ra;
    }
    let mut order: HashMap<u32, u32> = HashMap::new();
    let mut group = vec![u32::MAX; wn];
    for w in 0..wn as u32 {
        if !used[w as usize] {
            continue;
        }
        let r = find_root(&mut parent, w);
        let next = order.len() as u32;
        group[w as usize] = *order.entry(r).or_insert(next);
    }
    let orphans = wid.iter().any(|w| group[*w as usize] == u32::MAX);
    Welded { wid, first, group, groups: order.len(), orphans, tris }
}

pub fn find_part(doc: &Document, mesh: usize, component: Option<usize>) -> Result<Part, String> {
    if mesh >= doc.meshes.len() {
        return Err(format!("there is no mesh {mesh}"));
    }
    let world = world_positions(doc);
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in world.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let diag = if lo.x <= hi.x { (hi - lo).length() } else { 1.0 };
    let eps = (1e-5 * diag).max(1e-9);
    let mut base = 0usize;
    for (mi, m) in doc.meshes.iter().enumerate().take(mesh + 1) {
        let w = weld(m, &world[mi], eps);
        let count = w.groups + usize::from(w.orphans);
        if mi < mesh {
            base += count;
            continue;
        }
        let local = match component {
            Some(c) if c < base => return Err(format!("component {c} belongs to an earlier mesh, mesh {mesh} starts at component {base}")),
            Some(c) => c - base,
            None if w.groups == 1 => 0,
            None => return Err(format!("mesh {mesh} has {count} components, pass component (skin.parts lists them)")),
        };
        if local >= w.groups {
            return Err(if local == w.groups && w.orphans { format!("component {} holds loose vertices without triangles", base + local) } else { format!("mesh {mesh} has components {base} to {}", base + count - 1) });
        }
        let g = local as u32;
        let vertices: Vec<u32> = (0..w.wid.len() as u32).filter(|v| w.group[w.wid[*v as usize] as usize] == g).collect();
        let nodes: Vec<u32> = (0..w.first.len() as u32).filter(|x| w.group[*x as usize] == g).collect();
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for t in w.tris.iter().filter(|t| w.group[t[0] as usize] == g) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                edges.push(if a < b { (a, b) } else { (b, a) });
            }
        }
        edges.sort_unstable();
        edges.dedup();
        return Ok(Part { mesh, component: base + local, vertices, wid: w.wid, first: w.first, nodes, edges, pos: world[mi].clone() });
    }
    Err("mesh not found".into())
}

fn principal_axis(pts: &[Vec3], mean: Vec3) -> Vec3 {
    let mut cov = Mat3::ZERO;
    let mut far = Vec3::X;
    let mut far_d = 0.0f32;
    for p in pts {
        let d = *p - mean;
        cov += Mat3::from_cols(d * d.x, d * d.y, d * d.z);
        if d.length_squared() > far_d {
            far_d = d.length_squared();
            far = d;
        }
    }
    let mut v = far.normalize_or_zero();
    for _ in 0..64 {
        let n = (cov * v).normalize_or_zero();
        if n == Vec3::ZERO {
            break;
        }
        v = n;
    }
    v
}

fn geodesic(n: usize, edges: &[(usize, usize)], pos: &[Vec3], sources: &[usize]) -> Vec<f32> {
    let mut adj: Vec<Vec<(usize, f32)>> = vec![Vec::new(); n];
    for &(a, b) in edges {
        let d = (pos[a] - pos[b]).length();
        adj[a].push((b, d));
        adj[b].push((a, d));
    }
    let mut dist = vec![f32::INFINITY; n];
    let mut heap = BinaryHeap::new();
    for &s in sources {
        dist[s] = 0.0;
        heap.push(Reverse((0u32, s)));
    }
    while let Some(Reverse((bits, u))) = heap.pop() {
        let d = f32::from_bits(bits);
        if d > dist[u] {
            continue;
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if nd < dist[v] {
                dist[v] = nd;
                heap.push(Reverse((nd.to_bits(), v)));
            }
        }
    }
    dist
}

pub(crate) fn read(mesh: &Mesh, v: usize) -> Vec<(u16, f32)> {
    let mut out: Vec<(u16, f32)> = Vec::new();
    for set in &mesh.skin {
        for (j, w) in set.joints[v].iter().zip(set.weights[v].iter()) {
            if *w > 0.0 {
                match out.iter_mut().find(|e| e.0 == *j) {
                    Some(e) => e.1 += *w,
                    None => out.push((*j, *w)),
                }
            }
        }
    }
    out
}

pub(crate) fn write(mesh: &mut Mesh, v: usize, mut list: Vec<(u16, f32)>, fallback: u16) {
    list.retain(|e| e.1 > 0.0 && e.1.is_finite());
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    list.truncate(mesh.skin.len() * 4);
    let total: f64 = list.iter().map(|e| e.1 as f64).sum();
    if list.is_empty() || total <= 0.0 {
        list = vec![(fallback, 1.0)];
    } else {
        for e in list.iter_mut() {
            e.1 = (e.1 as f64 / total) as f32;
        }
        let sum: f64 = list.iter().map(|e| e.1 as f64).sum();
        list[0].1 += (1.0 - sum) as f32;
    }
    for set in mesh.skin.iter_mut() {
        set.joints[v] = [0; 4];
        set.weights[v] = [0.0; 4];
    }
    for (k, (j, w)) in list.into_iter().enumerate() {
        mesh.skin[k / 4].joints[v][k % 4] = j;
        mesh.skin[k / 4].weights[v][k % 4] = w;
    }
}

pub struct Opts<'a> {
    pub mesh: usize,
    pub component: Option<usize>,
    pub joints: usize,
    pub name: Option<&'a str>,
    pub parent: Option<&'a str>,
    pub tune: Overrides,
}

pub fn from_part(doc: &mut Document, opts: &Opts) -> Result<Value, String> {
    let n = opts.joints;
    if !(2..=48).contains(&n) {
        return Err("joints must be between 2 and 48".into());
    }
    if doc.skeleton.as_ref().is_none_or(|s| s.joints.is_empty()) {
        return Err("build or import a skeleton first".into());
    }
    if opts.mesh >= doc.meshes.len() {
        return Err(format!("there is no mesh {}", opts.mesh));
    }
    if !doc.meshes[opts.mesh].skinned() {
        frg_skin::flatten(doc);
    }
    let part = find_part(doc, opts.mesh, opts.component)?;
    if part.edges.is_empty() {
        return Err("the part has no triangles".into());
    }
    let names = model::joint_names(doc);
    let binds = skelops::binds(doc);
    let mut cfg = model::load(doc);
    let in_spring = |name: &str| cfg.springs.iter().any(|s| s.joints.iter().any(|j| j.joint == name));
    let local_of: HashMap<u32, usize> = part.nodes.iter().enumerate().map(|(i, w)| (*w, i)).collect();
    let pts: Vec<Vec3> = part.nodes.iter().map(|w| part.pos[part.first[*w as usize] as usize]).collect();
    let mean = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    let mut axis = principal_axis(&pts, mean);
    if axis == Vec3::ZERO {
        return Err("the part has no extent".into());
    }
    let mesh = &doc.meshes[opts.mesh];
    let attach = match opts.parent {
        Some(p) => names.iter().position(|x| x == p).ok_or_else(|| format!("parent joint {p} is not in the skeleton"))?,
        None => {
            let eligible = |j: usize| {
                let low = names[j].to_lowercase();
                !FACE_WORDS.iter().any(|w| low.contains(w)) && !in_spring(&names[j])
            };
            let mut total = vec![0.0f32; names.len()];
            if mesh.skinned() {
                for v in &part.vertices {
                    for (j, w) in read(mesh, *v as usize) {
                        if (j as usize) < total.len() {
                            total[j as usize] += w;
                        }
                    }
                }
            }
            let best = (0..names.len()).filter(|j| eligible(*j)).max_by(|a, b| total[*a].total_cmp(&total[*b]).then(b.cmp(a)));
            match best {
                Some(j) if total[j] > 0.0 => j,
                _ => {
                    let is_head = |j: usize| names[j].rsplit(':').next().is_some_and(|n| n.eq_ignore_ascii_case("head"));
                    let along: Vec<f32> = pts.iter().map(|p| (*p - mean).dot(axis)).collect();
                    let (lo, hi) = along.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, t| (a.0.min(*t), a.1.max(*t)));
                    let reach = 0.05 * (hi - lo).max(1e-9);
                    let end = |low: bool| -> Vec3 {
                        let sel: Vec<Vec3> = pts.iter().zip(&along).filter(|(_, t)| if low { **t <= lo + reach } else { **t >= hi - reach }).map(|(p, _)| *p).collect();
                        sel.iter().copied().sum::<Vec3>() / sel.len().max(1) as f32
                    };
                    let mut pick: Option<(f32, usize)> = None;
                    for e in [end(true), end(false)] {
                        let dist = |j: usize| (binds[j].w_axis.truncate() - e).length();
                        let nearest = (0..names.len()).filter(|j| eligible(*j)).map(dist).fold(f32::INFINITY, f32::min);
                        let near: Vec<usize> = (0..names.len()).filter(|j| eligible(*j) && dist(*j) <= 1.3 * nearest + 0.02).collect();
                        let chosen = near.iter().copied().find(|j| is_head(*j)).or_else(|| near.iter().copied().min_by(|a, b| dist(*a).total_cmp(&dist(*b))));
                        if let Some(j) = chosen {
                            if pick.is_none_or(|p| nearest < p.0) {
                                pick = Some((nearest, j));
                            }
                        }
                    }
                    pick.ok_or("no joint can hold the chain")?.1
                }
            }
        }
    };
    let attach_pos = binds[attach].w_axis.truncate();
    let proj: Vec<f32> = pts.iter().map(|p| (*p - mean).dot(axis)).collect();
    let (tmin, tmax) = proj.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, t| (a.0.min(*t), a.1.max(*t)));
    let span = (tmax - tmin).max(1e-9);
    let cap_centroid = |low: bool| -> Vec3 {
        let sel: Vec<Vec3> = pts.iter().zip(&proj).filter(|(_, t)| if low { **t <= tmin + 0.05 * span } else { **t >= tmax - 0.05 * span }).map(|(p, _)| *p).collect();
        sel.iter().copied().sum::<Vec3>() / sel.len().max(1) as f32
    };
    let flip = (cap_centroid(false) - attach_pos).length() < (cap_centroid(true) - attach_pos).length();
    if flip {
        axis = -axis;
    }
    let proj: Vec<f32> = pts.iter().map(|p| (*p - mean).dot(axis)).collect();
    let tmin = proj.iter().copied().fold(f32::INFINITY, f32::min);
    let sources: Vec<usize> = (0..pts.len()).filter(|i| proj[*i] <= tmin + 0.03 * span).collect();
    let edges: Vec<(usize, usize)> = part.edges.iter().filter_map(|(a, b)| Some((*local_of.get(a)?, *local_of.get(b)?))).collect();
    let mut s = geodesic(pts.len(), &edges, &pts, &sources);
    for (i, d) in s.iter_mut().enumerate() {
        if !d.is_finite() {
            *d = proj[i] - tmin;
        }
    }
    let total_len = s.iter().copied().fold(0.0f32, f32::max);
    if total_len < 1e-6 {
        return Err("the part has no length".into());
    }
    let h = total_len / (n - 1) as f32;
    let half = h * 0.5;
    let mut stations: Vec<Vec3> = Vec::with_capacity(n);
    let mut windows: Vec<Vec<usize>> = Vec::with_capacity(n);
    for i in 0..n {
        let at = h * i as f32;
        let mut win: Vec<usize> = (0..pts.len()).filter(|k| s[*k] >= at - half && s[*k] <= at + half).collect();
        if win.is_empty() {
            let nearest = (0..pts.len()).min_by(|a, b| (s[*a] - at).abs().total_cmp(&(s[*b] - at).abs())).unwrap_or(0);
            win.push(nearest);
        }
        stations.push(win.iter().map(|k| pts[*k]).sum::<Vec3>() / win.len() as f32);
        windows.push(win);
    }
    for pair in stations.windows(2) {
        if (pair[1] - pair[0]).length() < 1e-6 {
            return Err("two joints would sit at the same place, use fewer joints".into());
        }
    }
    let dirs: Vec<Vec3> = (0..n).map(|i| (stations[(i + 1).min(n - 1)] - stations[i.min(n - 2)]).normalize_or_zero()).collect();
    let radii: Vec<f32> = (0..n)
        .map(|i| {
            let d = dirs[i];
            let r: f32 = windows[i].iter().map(|k| {
                let v = pts[*k] - stations[i];
                (v - d * v.dot(d)).length()
            }).sum::<f32>() / windows[i].len() as f32;
            r
        })
        .collect();
    let base = match opts.name {
        Some(x) if !x.is_empty() => x.to_string(),
        _ => format!("spring_{}", cfg.springs.len() + 1),
    };
    if cfg.springs.iter().any(|c| c.name == base) {
        return Err(format!("a spring named {base} already exists"));
    }
    let joint_names: Vec<String> = (0..n).map(|i| format!("{base}_{:02}", i + 1)).collect();
    if let Some(taken) = joint_names.iter().find(|j| names.contains(j)) {
        return Err(format!("a joint named {taken} already exists"));
    }
    let mut frames: Vec<Mat4> = Vec::with_capacity(n);
    let mut q = Quat::from_rotation_arc(Vec3::Y, dirs[0]);
    for i in 0..n {
        if i > 0 {
            q = (Quat::from_rotation_arc(dirs[i - 1], dirs[i]) * q).normalize();
        }
        frames.push(Mat4::from_rotation_translation(q, stations[i]));
    }
    let mut created: Vec<usize> = Vec::with_capacity(n);
    for i in 0..n {
        let (parent, bind_parent) = if i == 0 { (attach, binds[attach]) } else { (created[i - 1], frames[i - 1]) };
        created.push(skelops::insert_joint(doc, &joint_names[i], parent, &frames[i], &bind_parent)?);
    }
    if !doc.meshes[opts.mesh].skinned() {
        let count = doc.meshes[opts.mesh].positions.len();
        doc.meshes[opts.mesh].skin = vec![SkinSet { joints: vec![[attach as u16, 0, 0, 0]; count], weights: vec![[1.0, 0.0, 0.0, 0.0]; count] }];
        for node in doc.nodes.iter_mut().filter(|nd| nd.meshes.contains(&opts.mesh)) {
            node.skinned = true;
        }
    }
    let mesh = &mut doc.meshes[opts.mesh];
    let mut widest = 0usize;
    for v in &part.vertices {
        let v = *v as usize;
        let su = s[local_of[&part.wid[v]]] / h;
        let a = (1.0 - su / 0.5).clamp(0.0, 1.0);
        let mut mix: BTreeMap<u16, f32> = BTreeMap::new();
        for (j, w) in read(mesh, v) {
            *mix.entry(j).or_insert(0.0) += w * a;
        }
        let mut put = |k: usize, w: f32| {
            *mix.entry(created[k] as u16).or_insert(0.0) += w * (1.0 - a);
        };
        if su >= (n - 1) as f32 {
            put(n - 1, 1.0);
        } else {
            let k = (su.floor() as usize).min(n - 2);
            let t = (su - k as f32).clamp(0.0, 1.0);
            put(k, 1.0 - t);
            put(k + 1, t);
        }
        let list: Vec<(u16, f32)> = mix.into_iter().collect();
        widest = widest.max(list.iter().filter(|e| e.1 > 0.0).count());
        write(mesh, v, list, attach as u16);
    }
    let mut def: Vec<JointDef> = joint_names.iter().map(|j| JointDef::new(j)).collect();
    for (i, d) in def.iter_mut().enumerate() {
        d.stiffness = 0.6;
        d.drag_force = 0.35;
        d.gravity_power = 0.25;
        d.hit_radius = (radii[i] as f64 * 0.8).clamp(0.004, 0.06);
        opts.tune.apply(d);
    }
    cfg.springs.push(Spring { name: base.clone(), center: None, collider_groups: cfg.collider_groups.iter().map(|g| g.name.clone()).collect(), joints: def });
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    let mut record = doc.ext.get(BUILD_KEY).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    record.insert(base.clone(), json!({"mesh": opts.mesh, "component": part.component, "attach": names[attach], "created": joint_names}));
    doc.ext.insert(BUILD_KEY.into(), Value::Object(record));
    let listed: Vec<Value> = (0..n).map(|i| json!({"name": format!("{base}_{:02}", i + 1), "position": stations[i].to_array(), "radius": radii[i]})).collect();
    Ok(json!({"chain": base, "mesh": opts.mesh, "component": part.component, "attach": names[attach], "length": total_len, "vertices": part.vertices.len(), "max_influences": widest, "root_end_flipped": flip, "joints": listed}))
}
