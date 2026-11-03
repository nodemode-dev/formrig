use frg_core::{Document, Mesh, SkinSet};
use frg_drive::dqmask;
use serde_json::{json, Map, Value};

use crate::infl::{read, sort_desc, trim, write, Infl, MAX};
use crate::ops::{bad, fail, Fail};
use crate::topo::Topo;

const KEY: &str = "paint_layers";

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub enabled: bool,
    pub opacity: f32,
    pub mode: String,
    pub locked: Vec<u16>,
    pub mask: Option<Vec<f32>>,
    pub blend: Option<Vec<f32>>,
    pub rows: Vec<Infl>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stack {
    pub vertices: usize,
    pub active: i64,
    pub base: Vec<Infl>,
    pub blend_base: Option<Vec<f32>>,
    pub layers: Vec<Layer>,
    pub hash: u64,
}

fn enc_rows(rows: &[Infl]) -> String {
    let total: usize = rows.iter().map(Vec::len).sum();
    let mut bytes: Vec<u8> = Vec::with_capacity(4 + 4 * (rows.len() + 1) + 6 * total + 4);
    bytes.extend((rows.len() as u32).to_le_bytes());
    let mut at = 0u32;
    bytes.extend(at.to_le_bytes());
    for r in rows {
        at += r.len() as u32;
        bytes.extend(at.to_le_bytes());
    }
    for r in rows {
        for e in r {
            bytes.extend(e.0.to_le_bytes());
        }
    }
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    for r in rows {
        for e in r {
            bytes.extend(e.1.to_le_bytes());
        }
    }
    dqmask::encode(&bytes)
}

fn dec_rows(text: &str) -> Option<Vec<Infl>> {
    let bytes = dqmask::decode(text)?;
    let word = |i: usize| bytes.get(i * 4..i * 4 + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    let n = word(0)?;
    let mut offsets = Vec::with_capacity(n + 1);
    for i in 0..=n {
        offsets.push(word(1 + i)?);
    }
    let total = *offsets.last()?;
    let ids_at = 4 * (n + 2);
    let ids_len = (2 * total).div_ceil(4) * 4;
    let vals_at = ids_at + ids_len;
    if bytes.len() < vals_at + 4 * total || offsets.windows(2).any(|w| w[0] > w[1]) {
        return None;
    }
    let mut rows = Vec::with_capacity(n);
    for v in 0..n {
        let mut row: Infl = Vec::with_capacity(offsets[v + 1] - offsets[v]);
        for k in offsets[v]..offsets[v + 1] {
            let id = u16::from_le_bytes([bytes[ids_at + 2 * k], bytes[ids_at + 2 * k + 1]]);
            let o = vals_at + 4 * k;
            row.push((id, f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])));
        }
        rows.push(row);
    }
    Some(rows)
}

fn opt_f32(text: &Value, n: usize) -> Option<Vec<f32>> {
    text.as_str().and_then(dqmask::decode_f32).filter(|v| v.len() == n)
}

fn enc_opt(v: &Option<Vec<f32>>) -> Value {
    v.as_ref().map_or(Value::Null, |x| Value::String(dqmask::encode_f32(x)))
}

pub fn hash_skin(mesh: &Mesh) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |x: u32| {
        for b in x.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    eat(mesh.skin.len() as u32);
    for s in &mesh.skin {
        for (j, w) in s.joints.iter().zip(&s.weights) {
            for k in 0..4 {
                eat(u32::from(j[k]));
                eat(w[k].to_bits());
            }
        }
    }
    h
}

pub fn load(doc: &Document, mi: usize) -> Option<Stack> {
    let n = doc.meshes.get(mi)?.positions.len();
    let e = doc.ext.get(KEY)?.get("meshes")?.get(mi.to_string())?;
    let layers_json = e.get("layers")?.as_array()?;
    let mut layers = Vec::new();
    for l in layers_json {
        let rows = dec_rows(l.get("rows")?.as_str()?).filter(|r| r.len() == n)?;
        layers.push(Layer {
            name: l.get("name")?.as_str()?.to_string(),
            enabled: l.get("enabled")?.as_bool()?,
            opacity: l.get("opacity")?.as_f64()? as f32,
            mode: l.get("mode")?.as_str()?.to_string(),
            locked: l.get("locked")?.as_array()?.iter().filter_map(|x| x.as_u64().map(|v| v as u16)).collect(),
            mask: l.get("mask").and_then(|m| opt_f32(m, n)),
            blend: l.get("blend").and_then(|m| opt_f32(m, n)),
            rows,
        });
    }
    let base = match e.get("base").and_then(Value::as_str) {
        Some(t) => dec_rows(t).filter(|r| r.len() == n)?,
        None => Vec::new(),
    };
    if !layers.is_empty() && base.is_empty() {
        return None;
    }
    Some(Stack {
        vertices: n,
        active: e.get("active").and_then(Value::as_i64).unwrap_or(-1).clamp(-1, layers.len() as i64 - 1),
        base,
        blend_base: e.get("blend_base").and_then(|m| opt_f32(m, n)),
        layers,
        hash: e.get("hash").and_then(Value::as_str).and_then(|h| u64::from_str_radix(h, 16).ok()).unwrap_or(0),
    })
}

pub fn save(doc: &mut Document, mi: usize, st: &Stack) {
    let mut root: Map<String, Value> = doc.ext.get(KEY).and_then(Value::as_object).cloned().unwrap_or_default();
    let mut meshes: Map<String, Value> = root.get("meshes").and_then(Value::as_object).cloned().unwrap_or_default();
    if st.layers.is_empty() && st.blend_base.is_none() {
        meshes.remove(&mi.to_string());
    } else {
        let layers: Vec<Value> = st
            .layers
            .iter()
            .map(|l| json!({"name": l.name, "enabled": l.enabled, "opacity": l.opacity, "mode": l.mode, "locked": l.locked, "mask": enc_opt(&l.mask), "blend": enc_opt(&l.blend), "rows": enc_rows(&l.rows)}))
            .collect();
        meshes.insert(
            mi.to_string(),
            json!({
                "active": st.active,
                "hash": format!("{:x}", st.hash),
                "base": if st.layers.is_empty() { Value::Null } else { Value::String(enc_rows(&st.base)) },
                "blend_base": enc_opt(&st.blend_base),
                "layers": layers,
            }),
        );
    }
    if meshes.is_empty() {
        doc.ext.remove(KEY);
        return;
    }
    root.insert("version".into(), json!(1));
    root.insert("meshes".into(), Value::Object(meshes));
    doc.ext.insert(KEY.into(), Value::Object(root));
}

fn rows_of(mesh: &Mesh) -> Vec<Infl> {
    (0..mesh.positions.len()).map(|v| read(mesh, v)).collect()
}

fn diff_write(mesh: &mut Mesh, rows: &[Infl]) {
    if mesh.skin.is_empty() {
        let n = mesh.positions.len();
        mesh.skin.push(SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] });
    }
    for (v, row) in rows.iter().enumerate() {
        if read(mesh, v) != *row {
            write(mesh, v, row);
        }
    }
    trim(mesh);
}

fn put_rows(mesh: &mut Mesh, rows: &[Infl]) {
    let n = mesh.positions.len();
    let sets = if rows.iter().any(|r| r.len() > 4) { 2 } else { 1 };
    mesh.skin = vec![SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] }; sets];
    for (v, row) in rows.iter().enumerate() {
        write(mesh, v, row);
    }
}

fn q_of(l: &Layer, v: usize) -> f32 {
    if !l.enabled {
        return 0.0;
    }
    (l.mask.as_ref().map_or(1.0, |m| m[v]) * l.opacity).clamp(0.0, 1.0)
}

fn settle(row: Infl, fallback: &Infl) -> Infl {
    let mut r: Infl = row.into_iter().filter(|e| e.1.is_finite() && e.1 > 1e-9).collect();
    sort_desc(&mut r);
    r.truncate(MAX);
    let sum: f64 = r.iter().map(|e| e.1 as f64).sum();
    if sum <= 1e-8 {
        return fallback.clone();
    }
    r.iter_mut().for_each(|e| e.1 = (e.1 as f64 / sum) as f32);
    let rest: f64 = r[1..].iter().map(|e| e.1 as f64).sum();
    r[0].1 = (1.0 - rest) as f32;
    r
}

fn over(below: &Infl, a: &Infl, q: f32) -> Infl {
    let s: f32 = a.iter().map(|e| e.1).sum();
    let k = if s > 1.0 { 1.0 / s } else { 1.0 };
    let c = (q * s * k).min(1.0);
    let mut out: Infl = a.iter().map(|e| (e.0, e.1 * q * k)).collect();
    for e in below {
        match out.iter_mut().find(|x| x.0 == e.0) {
            Some(x) => x.1 += e.1 * (1.0 - c),
            None => out.push((e.0, e.1 * (1.0 - c))),
        }
    }
    out
}

pub fn compose(base: &[Infl], layers: &[Layer]) -> Vec<Infl> {
    let mut out = Vec::with_capacity(base.len());
    for (v, b) in base.iter().enumerate() {
        let mut r = b.clone();
        let mut touched = false;
        for l in layers {
            let q = q_of(l, v);
            if q <= 0.0 || l.rows[v].is_empty() {
                continue;
            }
            r = over(&r, &l.rows[v], q);
            touched = true;
        }
        out.push(if touched { settle(r, b) } else { r });
    }
    out
}

pub fn compose_blend(base: &Option<Vec<f32>>, layers: &[Layer], n: usize) -> Option<Vec<f32>> {
    if base.is_none() && layers.iter().all(|l| l.blend.is_none()) {
        return None;
    }
    let mut d = base.clone().unwrap_or_else(|| vec![0.0; n]);
    for l in layers {
        let Some(b) = &l.blend else { continue };
        for v in 0..n {
            let q = q_of(l, v);
            if q > 0.0 && b[v].is_finite() {
                d[v] = (1.0 - q) * d[v] + q * b[v];
            }
        }
    }
    Some(d)
}

pub(crate) fn commit(doc: &mut Document, mi: usize, mut st: Stack) {
    if st.blend_base.as_ref().is_some_and(|b| b.iter().all(|x| *x == 0.0)) {
        st.blend_base = None;
    }
    let rows = if st.layers.is_empty() { if st.base.is_empty() { None } else { Some(std::mem::take(&mut st.base)) } } else { Some(compose(&st.base, &st.layers)) };
    if let Some(rows) = rows {
        diff_write(&mut doc.meshes[mi], &rows);
    }
    let n = st.vertices;
    let blend = compose_blend(&st.blend_base, &st.layers, n);
    dqmask::store(doc, mi, blend.as_deref());
    if st.layers.is_empty() {
        st.active = -1;
        st.base.clear();
    }
    st.hash = hash_skin(&doc.meshes[mi]);
    save(doc, mi, &st);
}

fn open(doc: &Document, mi: usize, warnings: &mut Vec<String>) -> Result<Stack, Fail> {
    let mesh = doc.meshes.get(mi).ok_or_else(|| bad(format!("there is no mesh {mi}")))?;
    if !mesh.skinned() {
        return Err(fail("no_skin", format!("mesh {mi} carries no skin weights; bind first")));
    }
    let n = mesh.positions.len();
    let Some(mut st) = load(doc, mi) else {
        return Ok(Stack { vertices: n, active: -1, ..Stack::default() });
    };
    if !st.layers.is_empty() && st.hash != hash_skin(mesh) {
        st.base = rows_of(mesh);
        warnings.push(format!("the skin weights of mesh {mi} were changed outside the layers; the new weights are now the base and the layers sit on top"));
    }
    Ok(st)
}

pub fn has_stack(doc: &Document) -> bool {
    doc.ext.contains_key(KEY)
}

pub struct Held {
    items: Vec<(usize, Stack, Vec<SkinSet>, Vec<Infl>)>,
    locks: Vec<usize>,
}

pub fn enter(doc: &mut Document) -> Held {
    let locks = doc.skin_locks.clone();
    let mut items = Vec::new();
    if has_stack(doc) {
        for mi in 0..doc.meshes.len() {
            let mut sink = Vec::new();
            let Ok(st) = open(doc, mi, &mut sink) else { continue };
            if st.layers.is_empty() {
                continue;
            }
            let rows = if st.active < 0 { st.base.clone() } else { st.layers[st.active as usize].rows.clone() };
            if st.active >= 0 {
                for j in &st.layers[st.active as usize].locked {
                    if !doc.skin_locks.contains(&(*j as usize)) {
                        doc.skin_locks.push(*j as usize);
                    }
                }
            }
            let stash = std::mem::take(&mut doc.meshes[mi].skin);
            put_rows(&mut doc.meshes[mi], &rows);
            items.push((mi, st, stash, rows));
        }
    }
    Held { items, locks }
}

pub fn leave(doc: &mut Document, held: Held, commit_edits: bool) {
    doc.skin_locks = held.locks;
    for (mi, mut st, stash, given) in held.items {
        let edited = rows_of(&doc.meshes[mi]);
        doc.meshes[mi].skin = stash;
        if !commit_edits || edited == given {
            continue;
        }
        if st.active < 0 {
            st.base = edited;
        } else {
            st.layers[st.active as usize].rows = edited;
        }
        commit(doc, mi, st);
    }
}

pub fn with_active<T>(doc: &mut Document, f: impl FnOnce(&mut Document) -> Result<T, Fail>) -> Result<T, Fail> {
    let held = enter(doc);
    let out = f(doc);
    let ok = out.is_ok();
    leave(doc, held, ok);
    out
}

fn layer_at(st: &Stack, layer: i64) -> Result<usize, Fail> {
    if layer < 0 || layer as usize >= st.layers.len() {
        return Err(bad(format!("there is no layer {layer}; the mesh has {} layers", st.layers.len())));
    }
    Ok(layer as usize)
}

pub(crate) fn stacked(doc: &mut Document, mi: usize, warnings: &mut Vec<String>) -> Result<Stack, Fail> {
    open(doc, mi, warnings)
}

fn check_mode(mode: &str) -> Result<(), Fail> {
    if mode == "over" {
        Ok(())
    } else {
        Err(bad(format!("the layer mode {mode} is not available yet; only over is")))
    }
}

pub struct Created {
    pub index: usize,
    pub warnings: Vec<String>,
}

pub fn create(doc: &mut Document, mi: usize, name: Option<&str>, mode: &str, opacity: f32, above: Option<i64>, select: bool) -> Result<Created, Fail> {
    check_mode(mode)?;
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    if st.layers.is_empty() {
        st.base = rows_of(&doc.meshes[mi]);
    }
    if st.layers.len() >= 64 {
        return Err(bad("a mesh holds at most 64 layers"));
    }
    let at = match above {
        None => st.layers.len(),
        Some(a) if a >= -1 && a < st.layers.len() as i64 => (a + 1) as usize,
        Some(a) => return Err(bad(format!("above {a} is not a layer of this mesh"))),
    };
    let label = match name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s.chars().take(60).collect::<String>(),
        None => (1..).map(|i| format!("Layer {i}")).find(|n| !st.layers.iter().any(|l| l.name == *n)).unwrap_or_default(),
    };
    st.layers.insert(at, Layer { name: label, enabled: true, opacity, mode: mode.into(), locked: Vec::new(), mask: None, blend: None, rows: vec![Vec::new(); st.vertices] });
    if select {
        st.active = at as i64;
    } else if st.active >= at as i64 && st.active >= 0 {
        st.active += 1;
    }
    commit(doc, mi, st);
    Ok(Created { index: at, warnings })
}

pub struct Edit<'a> {
    pub name: Option<&'a str>,
    pub enabled: Option<bool>,
    pub opacity: Option<f32>,
    pub mode: Option<&'a str>,
    pub locked: Option<Vec<u16>>,
}

pub fn set(doc: &mut Document, mi: usize, layer: i64, e: Edit) -> Result<Vec<String>, Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    if let Some(m) = e.mode {
        check_mode(m)?;
    }
    let joints = doc.skeleton.as_ref().map_or(0, |s| s.joints.len());
    if let Some(l) = e.locked.as_ref().and_then(|l| l.iter().find(|j| **j as usize >= joints)) {
        return Err(bad(format!("joint {l} does not exist")));
    }
    let l = &mut st.layers[k];
    if let Some(n) = e.name.map(str::trim).filter(|s| !s.is_empty()) {
        l.name = n.chars().take(60).collect();
    }
    if let Some(x) = e.enabled {
        l.enabled = x;
    }
    if let Some(x) = e.opacity {
        l.opacity = x;
    }
    if let Some(x) = e.locked {
        l.locked = x;
    }
    commit(doc, mi, st);
    Ok(warnings)
}

pub fn select(doc: &mut Document, mi: usize, layer: i64) -> Result<(), Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    if layer != -1 {
        layer_at(&st, layer)?;
    }
    st.active = layer;
    commit(doc, mi, st);
    Ok(())
}

pub fn reorder(doc: &mut Document, mi: usize, layer: i64, to: i64) -> Result<(), Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    let t = layer_at(&st, to)?;
    let was = st.active;
    let item = st.layers.remove(k);
    st.layers.insert(t, item);
    st.active = if was == k as i64 {
        t as i64
    } else if was >= 0 {
        let mut a = was as usize;
        if a > k {
            a -= 1;
        }
        if a >= t {
            a += 1;
        }
        a as i64
    } else {
        was
    };
    commit(doc, mi, st);
    Ok(())
}

pub fn duplicate(doc: &mut Document, mi: usize, layer: i64) -> Result<usize, Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    if st.layers.len() >= 64 {
        return Err(bad("a mesh holds at most 64 layers"));
    }
    let mut copy = st.layers[k].clone();
    copy.name = format!("{} copy", copy.name).chars().take(60).collect();
    st.layers.insert(k + 1, copy);
    st.active = (k + 1) as i64;
    commit(doc, mi, st);
    Ok(k + 1)
}

pub fn delete(doc: &mut Document, mi: usize, layer: i64) -> Result<(), Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    st.layers.remove(k);
    if st.active == k as i64 {
        st.active = if k == 0 { -1 } else { k as i64 - 1 };
    } else if st.active > k as i64 {
        st.active -= 1;
    }
    commit(doc, mi, st);
    Ok(())
}

fn target_mask(st: &mut Stack, k: usize) -> &mut Vec<f32> {
    let n = st.vertices;
    st.layers[k].mask.get_or_insert_with(|| vec![1.0; n])
}

pub enum MaskOp {
    Paint { value: f32, indices: Vec<u32>, falloff: Vec<f32> },
    Flood(f32),
    Invert,
    Clear,
    FromSelection { value: f32, indices: Vec<u32> },
}

pub fn mask(doc: &mut Document, mi: usize, layer: i64, op: MaskOp) -> Result<usize, Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    let n = st.vertices;
    let topo = Topo::build(&doc.meshes[mi]);
    let mut changed = 0usize;
    match op {
        MaskOp::Paint { value, indices, falloff } => {
            if let Some(i) = indices.iter().find(|i| **i as usize >= n) {
                return Err(bad(format!("vertex {i} is outside mesh {mi}")));
            }
            let m = target_mask(&mut st, k);
            for (a, i) in indices.iter().enumerate() {
                let f = falloff.get(a).copied().unwrap_or(1.0).clamp(0.0, 1.0);
                for v in topo.members(*i) {
                    let old = m[v as usize];
                    let new = (old + (value - old) * f).clamp(0.0, 1.0);
                    if new != old {
                        m[v as usize] = new;
                        changed += 1;
                    }
                }
            }
        }
        MaskOp::Flood(value) => {
            let m = target_mask(&mut st, k);
            changed = m.iter().filter(|x| **x != value).count();
            m.iter_mut().for_each(|x| *x = value);
        }
        MaskOp::Invert => {
            let m = target_mask(&mut st, k);
            m.iter_mut().for_each(|x| *x = 1.0 - *x);
            changed = n;
        }
        MaskOp::Clear => {
            changed = usize::from(st.layers[k].mask.take().is_some());
        }
        MaskOp::FromSelection { value, indices } => {
            if let Some(i) = indices.iter().find(|i| **i as usize >= n) {
                return Err(bad(format!("vertex {i} is outside mesh {mi}")));
            }
            let m = target_mask(&mut st, k);
            m.iter_mut().for_each(|x| *x = 0.0);
            for i in &indices {
                for v in topo.members(*i) {
                    m[v as usize] = value;
                }
            }
            changed = indices.len();
        }
    }
    commit(doc, mi, st);
    Ok(changed)
}

pub fn convert_mask(doc: &mut Document, mi: usize, layer: i64) -> Result<(), Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    let Some(m) = st.layers[k].mask.clone() else { return Err(bad("this layer has no mask")) };
    if st.layers[k].blend.as_ref().is_some_and(|b| b.iter().zip(&m).any(|(d, x)| d.is_finite() && *x > 0.0 && *x < 1.0)) {
        return Err(bad("this layer also paints the blend mask, which the layer mask scales; clear its blend channel first"));
    }
    for (v, row) in st.layers[k].rows.iter_mut().enumerate() {
        row.iter_mut().for_each(|e| e.1 *= m[v]);
        row.retain(|e| e.1 > 0.0);
    }
    if let Some(b) = st.layers[k].blend.as_mut() {
        for (v, d) in b.iter_mut().enumerate() {
            if m[v] <= 0.0 {
                *d = f32::NAN;
            }
        }
    }
    st.layers[k].mask = None;
    commit(doc, mi, st);
    Ok(())
}

fn scaled(row: &Infl, q: f32) -> Infl {
    let s: f32 = row.iter().map(|e| e.1).sum();
    let k = if s > 1.0 { 1.0 / s } else { 1.0 };
    row.iter().map(|e| (e.0, e.1 * q * k)).collect()
}

pub fn merge_down(doc: &mut Document, mi: usize, layer: i64) -> Result<(), Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    let k = layer_at(&st, layer)?;
    if k == 0 {
        let upper = st.layers.remove(0);
        let rows = compose(&st.base, std::slice::from_ref(&upper));
        let blend = compose_blend(&st.blend_base, std::slice::from_ref(&upper), st.vertices);
        st.base = rows;
        st.blend_base = blend;
        st.active = -1;
        commit(doc, mi, st);
        return Ok(());
    }
    let n = st.vertices;
    let (lo, up) = (st.layers[k - 1].clone(), st.layers[k].clone());
    let has_blend = lo.blend.is_some() || up.blend.is_some();
    let mut rows: Vec<Infl> = Vec::with_capacity(n);
    let mut mask = vec![1.0f32; n];
    let mut blend = vec![f32::NAN; n];
    for v in 0..n {
        let (qu, ql) = (q_of(&up, v), q_of(&lo, v));
        let au = scaled(&up.rows[v], qu);
        let al = scaled(&lo.rows[v], ql);
        let su: f32 = au.iter().map(|e| e.1).sum();
        let mut w = au;
        for e in &al {
            match w.iter_mut().find(|x| x.0 == e.0) {
                Some(x) => x.1 += e.1 * (1.0 - su),
                None => w.push((e.0, e.1 * (1.0 - su))),
            }
        }
        sort_desc(&mut w);
        let s_w: f32 = w.iter().map(|e| e.1).sum();
        if has_blend {
            let du = up.blend.as_ref().map(|b| b[v]).filter(|d| d.is_finite());
            let dl = lo.blend.as_ref().map(|b| b[v]).filter(|d| d.is_finite());
            let (qud, qld) = (du.map_or(0.0, |_| qu), dl.map_or(0.0, |_| ql));
            let c = 1.0 - (1.0 - qud) * (1.0 - qld);
            if c > 0.0 {
                blend[v] = ((1.0 - qud) * qld * dl.unwrap_or(0.0) + qud * du.unwrap_or(0.0)) / c;
            }
            if s_w > c + 1e-6 {
                return Err(bad("merging these layers would change the blend mask where only one of them paints it; flatten instead"));
            }
            if c > 0.0 {
                mask[v] = c;
                w.iter_mut().for_each(|e| e.1 /= c);
            } else {
                mask[v] = 0.0;
            }
        }
        rows.push(w);
    }
    let merged = Layer {
        name: lo.name.clone(),
        enabled: true,
        opacity: 1.0,
        mode: "over".into(),
        locked: lo.locked.clone(),
        mask: has_blend.then_some(mask),
        blend: has_blend.then_some(blend),
        rows,
    };
    st.layers[k - 1] = merged;
    st.layers.remove(k);
    if st.active >= k as i64 {
        st.active -= 1;
    }
    commit(doc, mi, st);
    Ok(())
}

pub fn flatten(doc: &mut Document, mi: usize, keep_layers: bool, respect_locks: bool) -> Result<usize, Fail> {
    let mut warnings = Vec::new();
    let mut st = stacked(doc, mi, &mut warnings)?;
    if st.layers.is_empty() {
        return Err(bad("this mesh has no layers to flatten"));
    }
    let count = st.layers.len();
    let mut rows = compose(&st.base, &st.layers);
    if respect_locks {
        let mut locked = vec![false; doc.skeleton.as_ref().map_or(0, |s| s.joints.len())];
        doc.skin_locks.iter().for_each(|j| {
            if *j < locked.len() {
                locked[*j] = true;
            }
        });
        for (v, row) in rows.iter_mut().enumerate() {
            if !st.base[v].iter().any(|e| crate::infl::is_locked(&locked, e.0)) {
                continue;
            }
            *row = crate::infl::finalize(&st.base[v], row.clone(), &locked, crate::infl::Fill::Proportional);
        }
    }
    let blend = compose_blend(&st.blend_base, &st.layers, st.vertices);
    st.base = rows;
    st.blend_base = blend;
    if keep_layers {
        st.layers.iter_mut().for_each(|l| l.enabled = false);
        st.active = -1;
    } else {
        st.layers.clear();
        st.active = -1;
    }
    commit(doc, mi, st);
    Ok(count)
}

pub fn describe(doc: &Document, mi: usize) -> Value {
    let n = doc.meshes.get(mi).map_or(0, |m| m.positions.len());
    let Some(st) = load(doc, mi) else {
        return json!({"mesh": mi, "vertices": n, "active": -1, "layers": [], "blend_painted": dqmask::painted(doc, mi)});
    };
    let layers: Vec<Value> = st
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            json!({"index": i, "name": l.name, "enabled": l.enabled, "opacity": l.opacity, "mode": l.mode, "locked_influences": l.locked, "has_mask": l.mask.is_some(), "has_blend": l.blend.is_some(), "coverage": l.rows.iter().enumerate().filter(|(v, r)| !r.is_empty() && l.mask.as_ref().is_none_or(|m| m.get(*v).is_none_or(|x| *x > 0.0))).count()})
        })
        .collect();
    json!({"mesh": mi, "vertices": n, "active": st.active, "layers": layers, "blend_painted": dqmask::painted(doc, mi)})
}

pub fn report(doc: &Document, mi: usize) -> Result<Value, Fail> {
    let mesh = doc.meshes.get(mi).ok_or_else(|| bad(format!("there is no mesh {mi}")))?;
    if !mesh.skinned() {
        return Err(fail("no_skin", format!("mesh {mi} carries no skin weights; bind first")));
    }
    let (mut worst, mut negative, mut empty) = (0.0f64, 0usize, 0usize);
    for v in 0..mesh.positions.len() {
        let mut total = 0.0f64;
        for s in &mesh.skin {
            for k in 0..4 {
                let w = s.weights[v][k];
                if w < 0.0 {
                    negative += 1;
                }
                total += w as f64;
            }
        }
        if total <= 0.0 {
            empty += 1;
        } else {
            worst = worst.max((total - 1.0).abs());
        }
    }
    let blend = dqmask::load(doc, mi);
    let range = blend.as_ref().map(|b| (b.iter().copied().fold(1.0f32, f32::min), b.iter().copied().fold(0.0f32, f32::max)));
    let applied = load(doc, mi).map_or(0, |s| s.layers.iter().filter(|l| l.enabled && l.opacity > 0.0).count());
    Ok(json!({"mesh": mi, "row_sum_max_error": worst, "negative_weights": negative, "empty_rows": empty, "layers_applied": applied, "blend_range": range}))
}

pub fn active_of(doc: &Document, mi: usize) -> i64 {
    load(doc, mi).map_or(-1, |s| s.active)
}

pub fn composite_rows(doc: &Document, mi: usize) -> Vec<Infl> {
    rows_of(&doc.meshes[mi])
}

pub fn layer_of(doc: &Document, mi: usize, layer: usize) -> Option<Layer> {
    load(doc, mi)?.layers.into_iter().nth(layer)
}

pub struct Layered {
    pub base: Vec<Infl>,
    pub blend_base: Option<Vec<f32>>,
    pub layers: Vec<Layer>,
}

pub fn layered(doc: &Document, mi: usize) -> Layered {
    match load(doc, mi) {
        Some(st) if !st.layers.is_empty() => Layered { base: st.base, blend_base: st.blend_base, layers: st.layers },
        Some(st) => Layered { base: rows_of(&doc.meshes[mi]), blend_base: st.blend_base, layers: Vec::new() },
        None => Layered { base: rows_of(&doc.meshes[mi]), blend_base: None, layers: Vec::new() },
    }
}

pub fn install(doc: &mut Document, mi: usize, l: Layered, active: i64) -> Result<(), Fail> {
    let mesh = doc.meshes.get(mi).ok_or_else(|| bad(format!("there is no mesh {mi}")))?;
    let n = mesh.positions.len();
    if l.base.len() != n || l.layers.iter().any(|x| x.rows.len() != n) {
        return Err(bad("the weights do not fit the mesh"));
    }
    let st = Stack { vertices: n, active: active.clamp(-1, l.layers.len() as i64 - 1), base: l.base, blend_base: l.blend_base, layers: l.layers, hash: 0 };
    if st.layers.is_empty() {
        diff_write(&mut doc.meshes[mi], &st.base);
        let mut st = st;
        st.base.clear();
        commit(doc, mi, st);
    } else {
        commit(doc, mi, st);
    }
    Ok(())
}
