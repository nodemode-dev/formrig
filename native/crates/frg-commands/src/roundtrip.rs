use std::collections::{HashMap, HashSet};

use frg_core::{Document, Mesh, SkinSet};
use glam::{DMat3, DMat4, DVec3};
use serde_json::{json, Value};

const FLOOR: f32 = 1e-6;
const NEW_JOINT: u32 = 1_000_000;
const NICE: [f64; 10] = [1.0, 0.01, 100.0, 0.001, 1000.0, 0.0254, 39.37007874015748, 0.3048, 3.280839895013123, 0.1];
const LISTED: usize = 2000;
const UNLINED: f64 = 0.001;

pub struct Options {
    pub tolerance: f64,
    pub limit: Option<usize>,
    pub position_tolerance: f64,
    pub per_position: bool,
}

#[derive(Default)]
pub struct Extras {
    pub send: Option<u64>,
    pub doc: Option<String>,
    pub engine: Option<String>,
    pub inbetweens: Vec<String>,
    pub jid: Vec<Option<usize>>,
}

#[derive(Default)]
pub struct Record {
    pub id: Option<u64>,
    pub doc: Option<String>,
    pub joint_names: Vec<String>,
    pub rows: Vec<Vec<u32>>,
}

fn fnv32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn fnv64(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for b in *part {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

fn b64_decode(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in text.bytes() {
        let Some(v) = B64.iter().position(|x| *x == c) else { continue };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

pub fn row_hash(mesh: &Mesh, v: usize) -> u32 {
    let mut row: Vec<(u16, u32)> = Vec::new();
    for set in &mesh.skin {
        if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
            for k in 0..4 {
                if w[k] > 0.0 {
                    row.push((j[k], w[k].to_bits()));
                }
            }
        }
    }
    row.sort_unstable();
    let mut bytes = Vec::with_capacity(row.len() * 6);
    for (j, w) in row {
        bytes.extend_from_slice(&j.to_le_bytes());
        bytes.extend_from_slice(&w.to_le_bytes());
    }
    fnv32(&bytes)
}

pub fn fingerprint(doc: &Document) -> String {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for j in doc.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]) {
        parts.push(j.name.as_bytes().to_vec());
    }
    for m in &doc.meshes {
        parts.push(m.name.as_bytes().to_vec());
        parts.push((m.vertex_count() as u64).to_le_bytes().to_vec());
    }
    let refs: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    format!("{:016x}", fnv64(&refs))
}

pub fn stamp(doc: &Document) -> Value {
    let meshes: Vec<Value> = doc
        .meshes
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let rows = if m.skinned() {
                let mut bytes = Vec::with_capacity(m.vertex_count() * 4);
                for v in 0..m.vertex_count() {
                    bytes.extend_from_slice(&row_hash(m, v).to_le_bytes());
                }
                b64_encode(&bytes)
            } else {
                String::new()
            };
            json!({"index": i, "name": m.name, "vertices": m.vertex_count(), "skinned": m.skinned(), "morphs": m.morphs.iter().map(|x| x.name.clone()).collect::<Vec<_>>(), "rows": rows})
        })
        .collect();
    let joints: Vec<String> = doc.skeleton.as_ref().map(|s| s.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
    json!({
        "doc": fingerprint(doc),
        "name": doc.name,
        "joints": joints,
        "meshes": meshes,
        "units": doc.units.name,
        "height": doc.bounds().map_or(0.0, |b| f64::from(b.max[1] - b.min[1])),
    })
}

impl Record {
    pub fn from_json(v: &Value) -> Record {
        let mut out = Record { id: v.get("id").and_then(Value::as_u64), doc: v.get("doc").and_then(Value::as_str).map(str::to_string), ..Record::default() };
        out.joint_names = v.get("joint_names").or_else(|| v.get("joints")).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        if let Some(list) = v.get("meshes").and_then(Value::as_array) {
            for m in list {
                let at = m.get("index").and_then(Value::as_u64).unwrap_or(out.rows.len() as u64) as usize;
                while out.rows.len() <= at {
                    out.rows.push(Vec::new());
                }
                let bytes = b64_decode(m.get("rows").and_then(Value::as_str).unwrap_or(""));
                out.rows[at] = bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            }
        }
        out
    }
}

pub fn read_extras(path: &str) -> Extras {
    let mut out = Extras::default();
    let Ok(bytes) = std::fs::read(path) else { return out };
    let json: &[u8] = if bytes.starts_with(b"glTF") && bytes.len() >= 20 {
        let len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        bytes.get(20..20 + len).unwrap_or(&[])
    } else {
        &bytes
    };
    let Ok(root) = serde_json::from_slice::<Value>(json) else { return out };
    let mark = &root["asset"]["extras"]["formrig"];
    out.send = mark.get("send").and_then(Value::as_u64);
    out.doc = mark.get("doc").and_then(Value::as_str).map(str::to_string);
    out.engine = mark.get("engine").and_then(Value::as_str).map(str::to_string);
    out.inbetweens = mark.get("inbetweens").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    if let Some(joints) = root["skins"][0]["joints"].as_array() {
        out.jid = joints.iter().map(|n| n.as_u64().and_then(|i| root["nodes"][i as usize]["extras"]["formrig"]["jid"].as_u64()).map(|x| x as usize)).collect();
    }
    out
}

struct Cloud {
    pos: Vec<DVec3>,
    nrm: Vec<DVec3>,
    at: Vec<(u32, u32)>,
    meshes: Vec<usize>,
    uv: Vec<[f32; 2]>,
}

fn cloud(doc: &Document) -> Cloud {
    let mut out = Cloud { pos: Vec::new(), nrm: Vec::new(), at: Vec::new(), meshes: Vec::new(), uv: Vec::new() };
    for (mi, m) in doc.meshes.iter().enumerate().filter(|(_, m)| m.skinned()) {
        out.meshes.push(mi);
        for v in 0..m.vertex_count() {
            out.pos.push(DVec3::from_array(m.positions[v].map(f64::from)));
            out.nrm.push(m.normals.get(v).map_or(DVec3::ZERO, |n| DVec3::from_array(n.map(f64::from))));
            out.at.push((mi as u32, v as u32));
            out.uv.push(m.uvs.get(v).copied().unwrap_or([f32::NAN; 2]));
        }
    }
    out
}

fn bbox(points: &[DVec3]) -> (DVec3, DVec3) {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for p in points {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    (lo, hi)
}

#[derive(Clone, Copy)]
struct Fit {
    s: f64,
    d: DMat3,
    t: DVec3,
}

impl Fit {
    fn apply(&self, p: DVec3) -> DVec3 {
        self.s * (self.d * p) + self.t
    }

    fn matrix(&self) -> DMat4 {
        DMat4::from_cols(
            (self.d.x_axis * self.s).extend(0.0),
            (self.d.y_axis * self.s).extend(0.0),
            (self.d.z_axis * self.s).extend(0.0),
            self.t.extend(1.0),
        )
    }

    fn linear(&self) -> DMat4 {
        DMat4::from_cols((self.d.x_axis * self.s).extend(0.0), (self.d.y_axis * self.s).extend(0.0), (self.d.z_axis * self.s).extend(0.0), glam::DVec4::W)
    }

    fn axes(&self) -> [String; 3] {
        let name = |c: DVec3| {
            let (i, v) = [c.x, c.y, c.z].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).map(|(i, v)| (i, *v)).unwrap_or((0, 1.0));
            format!("{}{}", if v < 0.0 { "-" } else { "+" }, ["x", "y", "z"][i])
        };
        [name(self.d.x_axis), name(self.d.y_axis), name(self.d.z_axis)]
    }

    fn mirrored(&self) -> bool {
        self.d.determinant() < 0.0
    }

    fn label(&self) -> &'static str {
        let a = self.axes();
        match (a[0].as_str(), a[1].as_str(), a[2].as_str()) {
            ("+x", "+y", "+z") => "identity",
            ("-x", "+y", "+z") => "x_mirror",
            ("+x", "+y", "-z") => "z_mirror",
            ("-x", "+y", "-z") => "y_turn",
            ("+x", "+z", "-y") | ("+x", "-z", "+y") => "z_up_to_y_up",
            _ if self.mirrored() => "mirrored",
            _ => "rotated",
        }
    }
}

fn signed_permutations() -> Vec<DMat3> {
    let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut out = Vec::new();
    for perm in perms {
        for signs in 0..8u32 {
            let col = |i: usize| {
                let mut v = [0.0f64; 3];
                v[perm[i]] = if signs >> i & 1 == 1 { -1.0 } else { 1.0 };
                DVec3::from_array(v)
            };
            out.push(DMat3::from_cols(col(0), col(1), col(2)));
        }
    }
    out
}

fn snap_scale(s: f64) -> f64 {
    NICE.iter().copied().find(|n| (s - n).abs() <= 1e-5 * n).unwrap_or(s)
}

struct Grid {
    cell: f64,
    map: HashMap<(i64, i64, i64), Vec<u32>>,
}

impl Grid {
    fn key(&self, p: DVec3) -> (i64, i64, i64) {
        ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64, (p.z / self.cell).floor() as i64)
    }

    fn new(points: &[DVec3], cell: f64) -> Grid {
        let mut g = Grid { cell: cell.max(1e-12), map: HashMap::new() };
        for (i, p) in points.iter().enumerate() {
            g.map.entry(g.key(*p)).or_default().push(i as u32);
        }
        g
    }

    fn near(&self, p: DVec3, out: &mut Vec<u32>) {
        out.clear();
        let (x, y, z) = self.key(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = self.map.get(&(x + dx, y + dy, z + dz)) {
                        out.extend_from_slice(list);
                    }
                }
            }
        }
    }
}

fn stride_sample(n: usize, most: usize) -> Vec<usize> {
    let step = n.div_ceil(most.max(1)).max(1);
    (0..n).step_by(step).collect()
}

fn same_layout(a: &Cloud, b: &Cloud, orig: &Document, ret: &Document) -> bool {
    a.meshes.len() == b.meshes.len() && a.meshes.iter().zip(&b.meshes).all(|(x, y)| orig.meshes[*x].vertex_count() == ret.meshes[*y].vertex_count())
}

fn best_fit(orig: &Cloud, ret: &Cloud, by_index: bool, joints: &[(DVec3, DVec3)], diag: f64) -> Option<Fit> {
    let (olo, ohi) = bbox(&orig.pos);
    let (rlo, rhi) = bbox(&ret.pos);
    let (eo, er) = (ohi - olo, rhi - rlo);
    let sum_r = er.x + er.y + er.z;
    if sum_r <= 0.0 || !sum_r.is_finite() {
        return None;
    }
    let s = (eo.x + eo.y + eo.z) / sum_r;
    let (co, cr) = ((olo + ohi) * 0.5, (rlo + rhi) * 0.5);
    let samples = stride_sample(ret.pos.len(), 300);
    let subset = stride_sample(orig.pos.len(), 2000);
    let mut best: Option<(f64, Fit)> = None;
    for d in signed_permutations() {
        let fit = Fit { s, d, t: co - s * (d * cr) };
        let mut score = if by_index {
            let idx = stride_sample(ret.pos.len(), 1500);
            (idx.iter().map(|i| (fit.apply(ret.pos[*i]) - orig.pos[*i]).length_squared()).sum::<f64>() / idx.len() as f64).sqrt() / diag
        } else {
            samples
                .iter()
                .map(|i| {
                    let p = fit.apply(ret.pos[*i]);
                    subset.iter().map(|j| (orig.pos[*j] - p).length_squared()).fold(f64::INFINITY, f64::min).sqrt()
                })
                .sum::<f64>()
                / samples.len() as f64
                / diag
        };
        if joints.len() >= 3 {
            score += 2.0 * (joints.iter().map(|(o, r)| (fit.apply(*r) - *o).length_squared()).sum::<f64>() / joints.len() as f64).sqrt() / diag;
        }
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, fit));
        }
    }
    best.map(|(_, f)| f)
}

fn refine(orig: &Cloud, ret: &Cloud, vmap: &[Option<u32>], base: Fit) -> Fit {
    let pairs: Vec<(DVec3, DVec3)> = vmap.iter().enumerate().filter_map(|(i, o)| o.map(|o| (orig.pos[o as usize], ret.pos[i]))).collect();
    if pairs.len() < 4 {
        return base;
    }
    let n = pairs.len() as f64;
    let ca = pairs.iter().fold(DVec3::ZERO, |a, p| a + p.0) / n;
    let cb = pairs.iter().fold(DVec3::ZERO, |a, p| a + p.1) / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in &pairs {
        let q = base.d * (*b - cb);
        num += (*a - ca).dot(q);
        den += q.length_squared();
    }
    if den <= 0.0 {
        return base;
    }
    let s = snap_scale(num / den);
    let mut t = ca - s * (base.d * cb);
    for k in 0..3 {
        if t[k].abs() < 1e-6 {
            t[k] = 0.0;
        }
    }
    Fit { s, d: base.d, t }
}

fn uv_error(a: [f32; 2], b: [f32; 2], flip: bool) -> f64 {
    let bv = if flip { 1.0 - b[1] } else { b[1] };
    f64::from((a[0] - b[0]).abs().max((a[1] - bv).abs()))
}

fn uv_flip(orig: &Cloud, ret: &Cloud, vmap: &[Option<u32>]) -> Option<bool> {
    let (mut plain, mut flipped, mut seen) = (0usize, 0usize, 0usize);
    for (i, m) in vmap.iter().enumerate().step_by(7) {
        let Some(o) = m else { continue };
        let (a, b) = (ret.uv[i], orig.uv[*o as usize]);
        if a[0].is_nan() || b[0].is_nan() {
            continue;
        }
        seen += 1;
        plain += usize::from(uv_error(a, b, false) < 1e-4);
        flipped += usize::from(uv_error(a, b, true) < 1e-4);
    }
    (seen > 0 && plain.max(flipped) * 2 > seen).then_some(flipped > plain)
}

fn lineup(orig: &Cloud, ret: &Cloud, fit: &Fit, tol: f64, grid: &Grid, by_index: bool, flip: Option<bool>) -> Vec<Option<u32>> {
    let mut near = Vec::new();
    let mut out = Vec::with_capacity(ret.pos.len());
    for i in 0..ret.pos.len() {
        let p = fit.apply(ret.pos[i]);
        if by_index {
            out.push(((p - orig.pos[i]).length() <= tol).then_some(i as u32));
            continue;
        }
        grid.near(p, &mut near);
        let n = (fit.d * ret.nrm[i]).normalize_or_zero();
        let mut pick: Option<(f64, f64, f64, u32)> = None;
        for c in &near {
            let dist = (orig.pos[*c as usize] - p).length();
            if dist > tol {
                continue;
            }
            let dot = n.dot(orig.nrm[*c as usize]);
            let uv = match flip {
                Some(f) if !ret.uv[i][0].is_nan() && !orig.uv[*c as usize][0].is_nan() => {
                    let e = uv_error(ret.uv[i], orig.uv[*c as usize], f);
                    if e < 1e-4 {
                        0.0
                    } else {
                        e
                    }
                }
                _ => 0.0,
            };
            let gap = (f64::from(*c) - i as f64).abs();
            let better = pick.is_none_or(|(pu, pd, pgap, _)| uv < pu - 1e-12 || ((uv - pu).abs() <= 1e-12 && (dot > pd + 1e-9 || ((dot - pd).abs() <= 1e-9 && gap < pgap))));
            if better {
                pick = Some((uv, dot, gap, *c));
            }
        }
        out.push(pick.map(|(_, _, _, c)| c));
    }
    out
}

fn rest_position(ibm: &[f32; 16]) -> DVec3 {
    let m = DMat4::from_cols_array(&ibm.map(f64::from));
    m.inverse().w_axis.truncate()
}

fn squash(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let trimmed = lower.strip_prefix("mixamorig").unwrap_or(&lower);
    trimmed.chars().filter(char::is_ascii_alphanumeric).collect()
}

struct Joints {
    to_orig: Vec<Option<usize>>,
    by: Vec<&'static str>,
}

fn match_names(orig: &Document, ret: &Document, extras: &Extras) -> Joints {
    let oj = orig.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let rj = ret.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let mut out = Joints { to_orig: vec![None; rj.len()], by: vec![""; rj.len()] };
    let mut taken = vec![false; oj.len()];
    if extras.jid.len() == rj.len() {
        let ids: HashSet<usize> = extras.jid.iter().flatten().copied().collect();
        if ids.len() == extras.jid.iter().flatten().count() {
            for (k, id) in extras.jid.iter().enumerate() {
                if let Some(id) = id.filter(|i| *i < oj.len() && !taken[*i]) {
                    out.to_orig[k] = Some(id);
                    out.by[k] = "extras";
                    taken[id] = true;
                }
            }
        }
    }
    let unique = |names: Vec<String>| -> HashMap<String, Option<usize>> {
        let mut seen: HashMap<String, Option<usize>> = HashMap::new();
        for (i, n) in names.into_iter().enumerate() {
            seen.entry(n).and_modify(|e| *e = None).or_insert(Some(i));
        }
        seen
    };
    for (stage, tag) in [(false, "name"), (true, "name")] {
        let key = |n: &str| if stage { squash(n) } else { n.to_string() };
        let o_map = unique(oj.iter().map(|j| key(&j.name)).collect());
        let r_map = unique(rj.iter().map(|j| key(&j.name)).collect());
        for (k, j) in rj.iter().enumerate() {
            if out.to_orig[k].is_some() {
                continue;
            }
            let name = key(&j.name);
            if let (Some(Some(o)), Some(Some(_))) = (o_map.get(&name), r_map.get(&name)) {
                if !taken[*o] {
                    out.to_orig[k] = Some(*o);
                    out.by[k] = tag;
                    taken[*o] = true;
                }
            }
        }
    }
    out
}

fn match_positions(orig: &Document, ret: &Document, fit: &Fit, joints: &mut Joints, reach: f64) {
    let oj = orig.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let rj = ret.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let mut taken = vec![false; oj.len()];
    for o in joints.to_orig.iter().flatten() {
        taken[*o] = true;
    }
    let opos: Vec<DVec3> = oj.iter().map(|j| rest_position(&j.inverse_bind)).collect();
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (k, j) in rj.iter().enumerate().filter(|(k, _)| joints.to_orig[*k].is_none()) {
        let p = fit.apply(rest_position(&j.inverse_bind));
        for (o, q) in opos.iter().enumerate().filter(|(o, _)| !taken[*o]) {
            let dist = (p - *q).length();
            if dist <= reach {
                pairs.push((dist, k, o));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, k, o) in pairs {
        if joints.to_orig[k].is_none() && !taken[o] {
            joints.to_orig[k] = Some(o);
            joints.by[k] = "position";
            taken[o] = true;
        }
    }
}

fn row(mesh: &Mesh, v: usize, key: &dyn Fn(u16) -> u32) -> Vec<(u32, f32)> {
    let mut row: Vec<(u32, f32)> = Vec::with_capacity(8);
    for set in &mesh.skin {
        if let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) {
            for k in 0..4 {
                if w[k] > FLOOR {
                    let id = key(j[k]);
                    match row.iter_mut().find(|e| e.0 == id) {
                        Some(e) => e.1 += w[k],
                        None => row.push((id, w[k])),
                    }
                }
            }
        }
    }
    let total: f32 = row.iter().map(|e| e.1).sum();
    if total > 0.0 {
        row.iter_mut().for_each(|e| e.1 /= total);
    }
    row.sort_unstable_by_key(|e| e.0);
    row
}

fn distance(a: &[(u32, f32)], b: &[(u32, f32)]) -> f32 {
    let (mut i, mut j, mut d) = (0, 0, 0.0f32);
    while i < a.len() || j < b.len() {
        let (ka, kb) = (a.get(i).map_or(u32::MAX, |e| e.0), b.get(j).map_or(u32::MAX, |e| e.0));
        let step = if ka == kb {
            let x = (a[i].1 - b[j].1).abs();
            i += 1;
            j += 1;
            x
        } else if ka < kb {
            i += 1;
            a[i - 1].1
        } else {
            j += 1;
            b[j - 1].1
        };
        d = d.max(step);
    }
    d
}

pub struct Edit {
    pub om: usize,
    pub ov: usize,
    pub rm: usize,
    pub rv: usize,
    pub change: f32,
    pub follower: bool,
}

pub struct ShapeEdit {
    pub om: usize,
    pub morph: usize,
    pub deltas: Vec<(usize, [f32; 3])>,
}

pub struct Analysis {
    pub report: Value,
    pub lined_up: bool,
    pub edits: Vec<Edit>,
    pub shapes: Vec<ShapeEdit>,
    fit: Fit,
    joints: Vec<Option<usize>>,
}

pub fn analyse(orig: &Document, ret: &Document, extras: &Extras, record: Option<&Record>, o: &Options) -> Result<Analysis, String> {
    let co = cloud(orig);
    let cr = cloud(ret);
    if co.pos.is_empty() {
        return Err("not_skinned:the open document has no skinned mesh".into());
    }
    if cr.pos.is_empty() {
        return Err("not_skinned:the returned file has no skinned mesh".into());
    }
    let (olo, ohi) = bbox(&co.pos);
    let diag = (ohi - olo).length().max(1e-9);
    let tol = o.position_tolerance * diag;
    let oj = orig.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let rj = ret.skeleton.as_ref().map_or(&[][..], |s| &s.joints[..]);
    let mut warnings: Vec<String> = Vec::new();

    let mut joints = match_names(orig, ret, extras);
    let by_index = same_layout(&co, &cr, orig, ret);
    let pairs: Vec<(DVec3, DVec3)> = joints.to_orig.iter().enumerate().filter_map(|(k, m)| m.map(|i| (rest_position(&oj[i].inverse_bind), rest_position(&rj[k].inverse_bind)))).collect();
    let fit0 = best_fit(&co, &cr, by_index, &pairs, diag).ok_or("bad_file:the returned mesh has no extent")?;
    let grid = Grid::new(&co.pos, (diag / 128.0).max(tol * 4.0));
    let mut index_path = by_index;
    let mut vmap = lineup(&co, &cr, &fit0, tol.max(diag * 1e-6), &grid, index_path, None);
    let mut fit = refine(&co, &cr, &vmap, fit0);
    vmap = lineup(&co, &cr, &fit, tol, &grid, index_path, None);
    let misses = vmap.iter().filter(|m| m.is_none()).count();
    if index_path && misses as f64 > UNLINED * cr.pos.len() as f64 {
        index_path = false;
        vmap = lineup(&co, &cr, &fit0, tol.max(diag * 1e-6), &grid, false, None);
        fit = refine(&co, &cr, &vmap, fit0);
        vmap = lineup(&co, &cr, &fit, tol, &grid, false, None);
    }
    fit = refine(&co, &cr, &vmap, fit);
    let flip = uv_flip(&co, &cr, &vmap);
    vmap = lineup(&co, &cr, &fit, tol, &grid, index_path, flip);
    let matched = vmap.iter().flatten().count();
    let unmatched = cr.pos.len() - matched;
    let lined_up = unmatched as f64 <= UNLINED * cr.pos.len() as f64;
    let reason = if lined_up { None } else { Some(format!("the returned mesh does not line up with the open one vertex for vertex ({matched} of {} returned vertices matched)", cr.pos.len())) };

    match_positions(orig, ret, &fit, &mut joints, diag * 2e-3);
    let key = |j: u16| joints.to_orig.get(j as usize).copied().flatten().map_or(NEW_JOINT + u32::from(j), |x| x as u32);
    let mut renamed = Vec::new();
    let mut by_count = [0usize; 3];
    for (k, m) in joints.to_orig.iter().enumerate() {
        let Some(i) = m else { continue };
        match joints.by[k] {
            "extras" => by_count[0] += 1,
            "name" => by_count[1] += 1,
            _ => by_count[2] += 1,
        }
        if oj[*i].name != rj[k].name {
            renamed.push(json!({"from": oj[*i].name, "to": rj[k].name, "by": joints.by[k]}));
        }
    }
    let added: Vec<String> = joints.to_orig.iter().enumerate().filter(|(_, m)| m.is_none()).map(|(k, _)| rj[k].name.clone()).collect();
    let used: HashSet<usize> = joints.to_orig.iter().flatten().copied().collect();
    let removed: Vec<String> = (0..oj.len()).filter(|i| !used.contains(i)).map(|i| oj[i].name.clone()).collect();

    let t = fit.matrix();
    let t_inv = t.inverse();
    let f = fit.linear();
    let mut bind_max = 0.0f64;
    let mut bind_rel = 0.0f64;
    let mut worst = String::new();
    for (k, m) in joints.to_orig.iter().enumerate() {
        let Some(i) = m else { continue };
        let expect = f * DMat4::from_cols_array(&rj[k].inverse_bind.map(f64::from)) * t_inv;
        let have = DMat4::from_cols_array(&oj[*i].inverse_bind.map(f64::from));
        let err = expect.to_cols_array().iter().zip(have.to_cols_array()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        bind_rel = bind_rel.max(err / have.to_cols_array().iter().fold(1.0f64, |a, b| a.max(b.abs())));
        if err > bind_max {
            bind_max = err;
            worst = oj[*i].name.clone();
        }
    }

    let own = |j: u16| u32::from(j);
    let mut best: Vec<Option<(f32, u32)>> = vec![None; co.pos.len()];
    let mut over_limit: HashSet<u32> = HashSet::new();
    let mut compared: HashSet<u32> = HashSet::new();
    for (i, m) in vmap.iter().enumerate() {
        let Some(oi) = m else { continue };
        let (rm, rv) = (cr.at[i].0 as usize, cr.at[i].1 as usize);
        let (om, ov) = (co.at[*oi as usize].0 as usize, co.at[*oi as usize].1 as usize);
        let orow = row(&orig.meshes[om], ov, &own);
        if let Some(limit) = o.limit {
            if orow.len() > limit {
                over_limit.insert(*oi);
                continue;
            }
        }
        compared.insert(*oi);
        let rrow = row(&ret.meshes[rm], rv, &key);
        let d = distance(&orow, &rrow);
        if best[*oi as usize].is_none_or(|(b, _)| d > b) {
            best[*oi as usize] = Some((d, i as u32));
        }
    }
    let tolerance = o.tolerance as f32;
    let mut follows: Vec<bool> = vec![false; co.pos.len()];
    if o.per_position {
        let mut groups: HashMap<(u32, [u64; 3]), Vec<usize>> = HashMap::new();
        for (i, p) in co.pos.iter().enumerate() {
            groups.entry((co.at[i].0, p.to_array().map(f64::to_bits))).or_default().push(i);
        }
        let seen_of = |members: &Vec<usize>| -> Vec<usize> { members.iter().copied().filter(|m| best[*m].is_some()).collect() };
        let keyed = groups.values().filter(|g| g.len() > 1).all(|members| {
            let rows: Vec<Vec<(u32, f32)>> = seen_of(members)
                .iter()
                .filter_map(|m| best[*m])
                .map(|(_, ri)| row(&ret.meshes[cr.at[ri as usize].0 as usize], cr.at[ri as usize].1 as usize, &key))
                .collect();
            rows.windows(2).all(|p| distance(&p[0], &p[1]) <= tolerance)
        });
        for members in groups.values().filter(|g| keyed && g.len() > 1) {
            let seen: Vec<usize> = members.iter().copied().filter(|m| best[*m].is_some()).collect();
            if seen.len() < 2 {
                continue;
            }
            if seen.iter().all(|m| best[*m].is_some_and(|(d, _)| d > tolerance)) {
                let first = seen.iter().copied().min().unwrap_or(seen[0]);
                for m in seen.iter().filter(|m| **m != first) {
                    follows[*m] = true;
                }
            } else {
                for m in &seen {
                    best[*m] = None;
                }
            }
        }
    }
    let mut edits = Vec::new();
    let mut hist = [0usize; 4];
    let mut touched: HashMap<String, usize> = HashMap::new();
    let (mut influence_changed, mut new_joint_rows, mut also_here) = (0usize, 0usize, 0usize);
    let name_of = |k: u32| -> String {
        if k >= NEW_JOINT {
            rj.get((k - NEW_JOINT) as usize).map_or(String::new(), |j| j.name.clone())
        } else {
            oj.get(k as usize).map_or(String::new(), |j| j.name.clone())
        }
    };
    for (oi, b) in best.iter().enumerate() {
        let Some((d, ri)) = b else { continue };
        if *d <= tolerance {
            continue;
        }
        let (rm, rv) = (cr.at[*ri as usize].0 as usize, cr.at[*ri as usize].1 as usize);
        let (om, ov) = (co.at[oi].0 as usize, co.at[oi].1 as usize);
        if follows[oi] {
            edits.push(Edit { om, ov, rm, rv, change: *d, follower: true });
            continue;
        }
        let orow = row(&orig.meshes[om], ov, &own);
        let rrow = row(&ret.meshes[rm], rv, &key);
        hist[if *d < 1e-3 { 0 } else if *d < 1e-2 { 1 } else if *d < 1e-1 { 2 } else { 3 }] += 1;
        if orow.len() != rrow.len() {
            influence_changed += 1;
        }
        if rrow.iter().any(|e| e.0 >= NEW_JOINT) {
            new_joint_rows += 1;
        }
        let mut seen: HashSet<u32> = HashSet::new();
        for e in orow.iter().chain(rrow.iter()) {
            if seen.insert(e.0) {
                let wa = orow.iter().find(|x| x.0 == e.0).map_or(0.0, |x| x.1);
                let wb = rrow.iter().find(|x| x.0 == e.0).map_or(0.0, |x| x.1);
                if (wa - wb).abs() > tolerance {
                    *touched.entry(name_of(e.0)).or_default() += 1;
                }
            }
        }
        if let Some(rec) = record {
            if let Some(hashes) = rec.rows.get(om).filter(|h| !h.is_empty()) {
                if hashes.get(ov).is_some_and(|h| *h != row_hash(&orig.meshes[om], ov)) {
                    also_here += 1;
                }
            }
        }
        edits.push(Edit { om, ov, rm, rv, change: *d, follower: false });
    }
    let twins = edits.iter().filter(|e| e.follower).count();
    let edited = edits.len() - twins;
    let mut here = 0usize;
    if let Some(rec) = record {
        for (mi, m) in orig.meshes.iter().enumerate().filter(|(_, m)| m.skinned()) {
            if let Some(hashes) = rec.rows.get(mi).filter(|h| h.len() == m.vertex_count()) {
                here += (0..m.vertex_count()).filter(|v| hashes[*v] != row_hash(m, *v)).count();
            }
        }
    }

    let (shape_report, shapes) = compare_shapes(orig, ret, &co, &cr, &vmap, &fit, extras, &mut warnings);

    let mut joints_touched: Vec<(String, usize)> = touched.into_iter().collect();
    joints_touched.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let by_label = if extras.send.is_some() && extras.send == record.and_then(|r| r.id) {
        "send_id"
    } else if extras.send.is_some() || extras.doc.is_some() {
        "extras"
    } else if added.is_empty() && removed.is_empty() && by_count[2] == 0 {
        "names"
    } else {
        "position"
    };
    let same_document = record.and_then(|r| r.doc.as_ref()).map(|d| *d == fingerprint(orig));
    if same_document == Some(false) {
        warnings.push("the open document is not the one that was sent: its joints, meshes or vertex counts differ from the send record".into());
    }
    if !over_limit.is_empty() {
        warnings.push(format!("{} rows have more influences than the engine keeps, so they changed on import and were left out of the comparison", over_limit.len()));
    }
    if !added.is_empty() {
        warnings.push(format!("{} joints in the returned file are not in the open document; rows that use them cannot be applied", added.len()));
    }
    if twins > 0 {
        warnings.push(format!("{twins} vertices share a position with an edited vertex (a hard edge) and take its weights, because an FBX file holds one row per position"));
    }
    let shown: Vec<Value> = edits.iter().filter(|e| !e.follower).take(LISTED).map(|e| json!({"mesh": e.om, "vertex": e.ov, "change": e.change})).collect();
    let report = json!({
        "lined_up": lined_up,
        "reason": reason,
        "identity": {"by": by_label, "send": extras.send, "same_document": same_document, "weights_changed_here": here},
        "similarity": {"scale": fit.s, "axes": fit.axes(), "mirrored": fit.mirrored(), "name": fit.label(), "translation": [fit.t.x, fit.t.y, fit.t.z], "residual": residual(&co, &cr, &vmap, &fit)},
        "joints": {"original": oj.len(), "returned": rj.len(), "matched": joints.to_orig.iter().flatten().count(), "by_extras": by_count[0], "by_name": by_count[1], "by_position": by_count[2], "renamed": renamed, "added": added, "removed": removed, "bind_max_error": bind_max, "bind_relative_error": bind_rel, "worst": worst},
        "vertices": {"original": co.pos.len(), "returned": cr.pos.len(), "matched": matched, "unmatched": unmatched, "by": if index_path { "index" } else { "position" }, "split": cr.pos.len().saturating_sub(co.pos.len()), "uv": match flip { Some(true) => "flipped", Some(false) => "same", None => "unused" }},
        "rows": {
            "compared": compared.len(), "edited": edited, "twins_following": twins, "unchanged": compared.len().saturating_sub(edits.len()), "influence_changed": influence_changed,
            "over_limit_skipped": over_limit.len(), "new_joint_rows": new_joint_rows, "also_edited_here": also_here,
            "histogram": {"1e-4..1e-3": hist[0], "1e-3..1e-2": hist[1], "1e-2..1e-1": hist[2], "1e-1..1": hist[3]},
            "edited_vertices": shown, "edited_total": edited,
        },
        "joints_touched": joints_touched.iter().take(60).map(|(n, c)| json!({"joint": n, "rows": c})).collect::<Vec<_>>(),
        "shapes": shape_report,
        "warnings": warnings,
    });
    Ok(Analysis { report, lined_up, edits, shapes, fit, joints: joints.to_orig })
}

fn residual(co: &Cloud, cr: &Cloud, vmap: &[Option<u32>], fit: &Fit) -> f64 {
    let mut worst = 0.0f64;
    for (i, m) in vmap.iter().enumerate() {
        if let Some(o) = m {
            worst = worst.max((fit.apply(cr.pos[i]) - co.pos[*o as usize]).length());
        }
    }
    worst
}

#[allow(clippy::too_many_arguments)]
fn compare_shapes(orig: &Document, ret: &Document, co: &Cloud, cr: &Cloud, vmap: &[Option<u32>], fit: &Fit, extras: &Extras, warnings: &mut Vec<String>) -> (Value, Vec<ShapeEdit>) {
    let mut votes: HashMap<(usize, usize), usize> = HashMap::new();
    for (i, m) in vmap.iter().enumerate() {
        if let Some(o) = m {
            *votes.entry((cr.at[i].0 as usize, co.at[*o as usize].0 as usize)).or_default() += 1;
        }
    }
    let mut pair_of: HashMap<usize, usize> = HashMap::new();
    for ((rm, om), n) in &votes {
        if pair_of.get(rm).is_none_or(|cur| votes[&(*rm, *cur)] < *n) {
            pair_of.insert(*rm, *om);
        }
    }
    let mpu = f64::from(orig.units.metres_per_unit).max(1e-9);
    let diag = {
        let (lo, hi) = bbox(&co.pos);
        (hi - lo).length()
    };
    let tol = (1e-5 / mpu).max(4e-6 * diag);
    let (mut matched, mut added, mut removed, mut changed) = (0usize, Vec::<String>::new(), Vec::<String>::new(), Vec::<Value>::new());
    let mut edits = Vec::new();
    let mut claimed: HashSet<(usize, usize)> = HashSet::new();
    let mut rms: Vec<(&usize, &usize)> = pair_of.iter().collect();
    rms.sort();
    for (rm, om) in rms {
        let (rmesh, omesh) = (&ret.meshes[*rm], &orig.meshes[*om]);
        for rmorph in &rmesh.morphs {
            let found = omesh.morphs.iter().position(|m| m.name == rmorph.name).or_else(|| omesh.morphs.iter().position(|m| squash(&m.name) == squash(&rmorph.name)));
            let Some(mi) = found else {
                added.push(rmorph.name.clone());
                continue;
            };
            matched += 1;
            claimed.insert((*om, mi));
            let omorph = &omesh.morphs[mi];
            let mut deltas: Vec<(usize, [f32; 3])> = Vec::new();
            let mut worst = 0.0f64;
            for (i, m) in vmap.iter().enumerate() {
                let Some(o) = m else { continue };
                if cr.at[i].0 as usize != *rm || co.at[*o as usize].0 as usize != *om {
                    continue;
                }
                let (rv, ov) = (cr.at[i].1 as usize, co.at[*o as usize].1 as usize);
                let (Some(rd), Some(od)) = (rmorph.positions.get(rv), omorph.positions.get(ov)) else { continue };
                let mapped = fit.s * (fit.d * DVec3::from_array(rd.map(f64::from)));
                let diff = (mapped - DVec3::from_array(od.map(f64::from))).abs().max_element();
                if diff > tol {
                    worst = worst.max(diff);
                    deltas.push((ov, mapped.to_array().map(|x| x as f32)));
                }
            }
            if !deltas.is_empty() {
                changed.push(json!({"name": rmorph.name, "mesh": om, "vertices": deltas.len(), "max_delta": worst}));
                edits.push(ShapeEdit { om: *om, morph: mi, deltas });
            }
        }
        for (mi, m) in omesh.morphs.iter().enumerate() {
            if !claimed.contains(&(*om, mi)) {
                removed.push(m.name.clone());
            }
        }
    }
    if !extras.inbetweens.is_empty() {
        warnings.push(format!("{} shapes had in-between frames that were collapsed to the last frame on export", extras.inbetweens.len()));
    }
    (json!({"matched": matched, "added": added, "removed": removed, "changed": changed, "inbetweens": extras.inbetweens}), edits)
}

#[derive(Default)]
pub struct Applied {
    pub rows: usize,
    pub twins: usize,
    pub skipped_new_joint: usize,
    pub clamped: usize,
    pub shapes: usize,
    pub shape_vertices: usize,
}

pub fn apply(doc: &mut Document, ret: &Document, a: &Analysis, shapes: bool, original: &Document) -> Applied {
    let mut out = Applied::default();
    let key = |j: u16| a.joints.get(j as usize).copied().flatten().map_or(NEW_JOINT + u32::from(j), |x| x as u32);
    for e in &a.edits {
        let mut new_row = row(&ret.meshes[e.rm], e.rv, &key);
        if new_row.iter().any(|x| x.0 >= NEW_JOINT) {
            out.skipped_new_joint += 1;
            continue;
        }
        new_row.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        let mesh = &mut doc.meshes[e.om];
        let n = mesh.vertex_count();
        let wanted = new_row.len().div_ceil(4).max(1);
        while mesh.skin.len() < wanted.min(2) {
            mesh.skin.push(SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] });
        }
        let cap = mesh.skin.len() * 4;
        if new_row.len() > cap {
            new_row.truncate(cap);
            let total: f32 = new_row.iter().map(|x| x.1).sum();
            new_row.iter_mut().for_each(|x| x.1 /= total);
            out.clamped += 1;
        }
        for (si, set) in mesh.skin.iter_mut().enumerate() {
            let mut joints = [0u16; 4];
            let mut weights = [0.0f32; 4];
            for k in 0..4 {
                if let Some((j, w)) = new_row.get(si * 4 + k) {
                    joints[k] = *j as u16;
                    weights[k] = *w;
                }
            }
            set.joints[e.ov] = joints;
            set.weights[e.ov] = weights;
        }
        if e.follower {
            out.twins += 1;
        } else {
            out.rows += 1;
        }
    }
    if shapes {
        for s in &a.shapes {
            let target = &mut doc.meshes[s.om].morphs[s.morph].positions;
            for (v, d) in &s.deltas {
                if let Some(slot) = target.get_mut(*v) {
                    *slot = *d;
                }
            }
            out.shapes += 1;
            out.shape_vertices += s.deltas.len();
        }
    }
    let _ = original;
    out
}

pub fn into_original_frame(ret: &mut Document, a: &Analysis) {
    let t_inv = a.fit.matrix().inverse();
    let f = a.fit.linear();
    for m in &mut ret.meshes {
        for p in &mut m.positions {
            *p = a.fit.apply(DVec3::from_array(p.map(f64::from))).to_array().map(|x| x as f32);
        }
        for n in &mut m.normals {
            let q = (a.fit.d * DVec3::from_array(n.map(f64::from))).normalize_or_zero();
            *n = q.to_array().map(|x| x as f32);
        }
    }
    if let Some(skel) = ret.skeleton.as_mut() {
        for j in &mut skel.joints {
            let m = f * DMat4::from_cols_array(&j.inverse_bind.map(f64::from)) * t_inv;
            j.inverse_bind = m.to_cols_array().map(|x| x as f32);
        }
    }
}

pub fn pick_source(orig: &Document, ret: &Document, target: usize) -> Option<usize> {
    let name = orig.meshes[target].name.to_ascii_lowercase();
    ret.meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.skinned())
        .max_by_key(|(_, m)| (m.name.to_ascii_lowercase() == name, m.vertex_count()))
        .map(|(i, _)| i)
}
