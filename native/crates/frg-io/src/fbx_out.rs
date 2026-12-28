use std::collections::HashMap;

use frg_core::{Document, Track};
use glam::{DMat3, DMat4, DQuat, DVec3};
use serde_json::{json, Value};

const KTIME: f64 = 46_186_158_000.0;
const FILE_ID: [u8; 16] = [0x28, 0xb3, 0x2a, 0xeb, 0xb6, 0x24, 0xcc, 0xc2, 0xbf, 0xc8, 0xb0, 0x2a, 0xa9, 0x2b, 0xfc, 0xf1];
const FOOT_ID: [u8; 16] = [0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e];
const FOOT_MAGIC: [u8; 16] = [0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b];
const CREATION: &str = "1970-01-01 10:00:00:000";
const VERSION: u32 = 7400;
const MAX_TURN: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FbxAxis {
    YUp,
    ZUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FbxUnit {
    Metre,
    Centimetre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FbxTextures {
    None,
    Copy,
    Embed,
}

impl FbxTextures {
    pub fn parse(text: &str) -> Option<FbxTextures> {
        match text {
            "none" => Some(FbxTextures::None),
            "copy" => Some(FbxTextures::Copy),
            "embed" => Some(FbxTextures::Embed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FbxOptions {
    pub axis: FbxAxis,
    pub unit: FbxUnit,
    pub forward: Option<String>,
    pub embed_anim: bool,
    pub textures: FbxTextures,
    pub target: Option<String>,
}

impl Default for FbxOptions {
    fn default() -> Self {
        FbxOptions { axis: FbxAxis::YUp, unit: FbxUnit::Metre, forward: None, embed_anim: true, textures: FbxTextures::Copy, target: None }
    }
}

fn ext_of(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => "bin",
    }
}

fn texture_stem(opts: &FbxOptions) -> String {
    opts.target.as_deref().and_then(|t| std::path::Path::new(t).file_stem()).and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("scene").to_string()
}

fn texture_names(doc: &Document, opts: &FbxOptions) -> Vec<String> {
    let folder = format!("{}.textures", texture_stem(opts));
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    doc.images
        .iter()
        .enumerate()
        .map(|(i, img)| {
            let base: String = std::path::Path::new(&img.name).file_stem().and_then(|s| s.to_str()).unwrap_or("").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            let base = if base.is_empty() { format!("texture_{i}") } else { base };
            let mut name = format!("{base}.{}", ext_of(&img.mime));
            let mut n = 1;
            while !taken.insert(name.to_ascii_lowercase()) {
                n += 1;
                name = format!("{base}_{n}.{}", ext_of(&img.mime));
            }
            format!("{folder}/{name}")
        })
        .collect()
}

fn used_images(doc: &Document) -> Vec<bool> {
    let mut used = vec![false; doc.images.len()];
    for mesh in &doc.meshes {
        let Some(material) = mesh.material.and_then(|m| doc.materials.get(m)) else { continue };
        for t in [material.base_tex, material.normal_tex, material.emissive_tex].into_iter().flatten() {
            if t < used.len() {
                used[t] = true;
            }
        }
    }
    used
}

pub fn write_fbx_textures(doc: &Document, opts: &FbxOptions) -> Result<Vec<String>, String> {
    if opts.textures != FbxTextures::Copy {
        return Ok(Vec::new());
    }
    let target = opts.target.as_deref().ok_or("texture copies need the path of the FBX file")?;
    let parent = std::path::Path::new(target).parent().unwrap_or_else(|| std::path::Path::new("."));
    let names = texture_names(doc, opts);
    let used = used_images(doc);
    let mut written = Vec::new();
    for (i, img) in doc.images.iter().enumerate().filter(|(i, _)| used[*i]) {
        let full = parent.join(&names[i]);
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        }
        std::fs::write(&full, img.bytes.as_slice()).map_err(|e| format!("could not write {}: {e}", full.display()))?;
        written.push(names[i].clone());
    }
    Ok(written)
}

fn video_node(id: i64, name: &str, rel: &str, abs: &str, content: Option<&[u8]>) -> N {
    let mut n = N::new("Video")
        .l(id)
        .s(&nm(name, "Video"))
        .s("Clip")
        .k(leaf("Type", V::S("Clip".into())))
        .k(props70(vec![p70("Path", "KString", "XRefUrl", "", vec![V::S(abs.to_string())])]))
        .k(leaf("UseMipMap", V::I32(0)))
        .k(leaf("Filename", V::S(abs.to_string())))
        .k(leaf("RelativeFilename", V::S(rel.to_string())));
    if let Some(bytes) = content {
        n = n.k(leaf("Content", V::Raw(bytes.to_vec())));
    }
    n
}

fn texture_node(id: i64, name: &str, rel: &str, abs: &str) -> N {
    N::new("Texture")
        .l(id)
        .s(&nm(name, "Texture"))
        .s("")
        .k(leaf("Type", V::S("TextureVideoClip".into())))
        .k(leaf("Version", V::I32(202)))
        .k(leaf("TextureName", V::S(nm(name, "Texture"))))
        .k(props70(vec![p70("UseMaterial", "bool", "", "", vec![V::I32(1)]), p70("UseMipMap", "bool", "", "", vec![V::I32(0)]), pe("WrapModeU", 0), pe("WrapModeV", 0)]))
        .k(leaf("Media", V::S(nm(name, "Video"))))
        .k(leaf("FileName", V::S(abs.to_string())))
        .k(leaf("RelativeFilename", V::S(rel.to_string())))
        .k(N::new("ModelUVTranslation").p(V::F64(0.0)).p(V::F64(0.0)))
        .k(N::new("ModelUVScaling").p(V::F64(1.0)).p(V::F64(1.0)))
        .k(leaf("Texture_Alpha_Source", V::S("None".into())))
        .k(N::new("Cropping").i(0).i(0).i(0).i(0))
}

enum V {
    Bool(bool),
    I32(i32),
    F64(f64),
    I64(i64),
    S(String),
    Raw(Vec<u8>),
    F32s(Vec<f32>),
    F64s(Vec<f64>),
    I32s(Vec<i32>),
    I64s(Vec<i64>),
}

struct N {
    name: &'static str,
    props: Vec<V>,
    kids: Vec<N>,
}

impl N {
    fn new(name: &'static str) -> N {
        N { name, props: Vec::new(), kids: Vec::new() }
    }

    fn p(mut self, v: V) -> N {
        self.props.push(v);
        self
    }

    fn s(self, v: &str) -> N {
        self.p(V::S(v.to_string()))
    }

    fn i(self, v: i32) -> N {
        self.p(V::I32(v))
    }

    fn l(self, v: i64) -> N {
        self.p(V::I64(v))
    }

    fn k(mut self, n: N) -> N {
        self.kids.push(n);
        self
    }
}

fn leaf(name: &'static str, v: V) -> N {
    N::new(name).p(v)
}

fn p70(name: &str, kind: &str, label: &str, flags: &str, vals: Vec<V>) -> N {
    let mut n = N::new("P").s(name).s(kind).s(label).s(flags);
    n.props.extend(vals);
    n
}

fn pd(name: &str, v: f64) -> N {
    p70(name, "double", "Number", "", vec![V::F64(v)])
}

fn pi(name: &str, v: i32) -> N {
    p70(name, "int", "Integer", "", vec![V::I32(v)])
}

fn pe(name: &str, v: i32) -> N {
    p70(name, "enum", "", "", vec![V::I32(v)])
}

fn pv3(name: &str, kind: &str, flags: &str, v: [f64; 3]) -> N {
    p70(name, kind, "", flags, vec![V::F64(v[0]), V::F64(v[1]), V::F64(v[2])])
}

fn props70(list: Vec<N>) -> N {
    let mut n = N::new("Properties70");
    n.kids = list;
    n
}

fn nm(name: &str, class: &str) -> String {
    format!("{name}\u{0}\u{1}{class}")
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn array(out: &mut Vec<u8>, tag: u8, count: usize, bytes: Vec<u8>) {
    out.push(tag);
    put_u32(out, count as u32);
    put_u32(out, 0);
    put_u32(out, bytes.len() as u32);
    out.extend_from_slice(&bytes);
}

fn write_prop(out: &mut Vec<u8>, v: &V) {
    match v {
        V::Bool(b) => {
            out.push(b'C');
            out.push(*b as u8);
        }
        V::I32(x) => {
            out.push(b'I');
            out.extend_from_slice(&x.to_le_bytes());
        }
        V::F64(x) => {
            out.push(b'D');
            out.extend_from_slice(&x.to_le_bytes());
        }
        V::I64(x) => {
            out.push(b'L');
            out.extend_from_slice(&x.to_le_bytes());
        }
        V::S(s) => {
            out.push(b'S');
            put_u32(out, s.len() as u32);
            out.extend_from_slice(s.as_bytes());
        }
        V::Raw(b) => {
            out.push(b'R');
            put_u32(out, b.len() as u32);
            out.extend_from_slice(b);
        }
        V::F32s(a) => array(out, b'f', a.len(), a.iter().flat_map(|x| x.to_le_bytes()).collect()),
        V::F64s(a) => array(out, b'd', a.len(), a.iter().flat_map(|x| x.to_le_bytes()).collect()),
        V::I32s(a) => array(out, b'i', a.len(), a.iter().flat_map(|x| x.to_le_bytes()).collect()),
        V::I64s(a) => array(out, b'l', a.len(), a.iter().flat_map(|x| x.to_le_bytes()).collect()),
    }
}

fn write_node(out: &mut Vec<u8>, node: &N) {
    let start = out.len();
    out.extend_from_slice(&[0u8; 12]);
    out.push(node.name.len() as u8);
    out.extend_from_slice(node.name.as_bytes());
    let body = out.len();
    for v in &node.props {
        write_prop(out, v);
    }
    let plen = out.len() - body;
    for k in &node.kids {
        write_node(out, k);
    }
    if !node.kids.is_empty() {
        out.extend_from_slice(&[0u8; 13]);
    }
    let end = out.len() as u32;
    out[start..start + 4].copy_from_slice(&end.to_le_bytes());
    out[start + 4..start + 8].copy_from_slice(&(node.props.len() as u32).to_le_bytes());
    out[start + 8..start + 12].copy_from_slice(&(plen as u32).to_le_bytes());
}

struct Scene {
    next: i64,
    objects: Vec<N>,
    conns: Vec<(i64, i64, Option<String>)>,
    counts: HashMap<&'static str, usize>,
}

impl Scene {
    fn id(&mut self) -> i64 {
        self.next += 1;
        self.next
    }

    fn add(&mut self, kind: &'static str, node: N) {
        *self.counts.entry(kind).or_insert(0) += 1;
        self.objects.push(node);
    }

    fn oo(&mut self, child: i64, parent: i64) {
        self.conns.push((child, parent, None));
    }

    fn op(&mut self, child: i64, parent: i64, prop: &str) {
        self.conns.push((child, parent, Some(prop.to_string())));
    }
}

fn parse_dir(text: &str) -> Result<DVec3, String> {
    let t = text.trim().to_ascii_lowercase();
    let (sign, axis) = match t.strip_prefix('-') {
        Some(rest) => (-1.0, rest.to_string()),
        None => (1.0, t.trim_start_matches('+').to_string()),
    };
    match axis.as_str() {
        "x" => Ok(DVec3::X * sign),
        "y" => Ok(DVec3::Y * sign),
        "z" => Ok(DVec3::Z * sign),
        _ => Err(format!("forward must be one of +x, -x, +y, -y, +z, -z, not {text}")),
    }
}

fn axis_of(v: DVec3) -> (i32, i32) {
    let a = v.abs();
    let idx = if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    };
    (idx, if v[idx as usize] < 0.0 { -1 } else { 1 })
}

fn euler_xyz(q: DQuat) -> [f64; 3] {
    let q = if q.length_squared() > 1e-18 { q.normalize() } else { DQuat::IDENTITY };
    let m = DMat3::from_quat(q);
    let e = |r: usize, c: usize| m.col(c)[r];
    let sb = (-e(2, 0)).clamp(-1.0, 1.0);
    let b = sb.asin();
    let (a, c) = if sb.abs() < 0.999_999_9 { (e(2, 1).atan2(e(2, 2)), e(1, 0).atan2(e(0, 0))) } else { ((-e(1, 2)).atan2(e(1, 1)), 0.0) };
    [a.to_degrees(), b.to_degrees(), c.to_degrees()]
}

fn unwrap_series(series: &mut [[f64; 3]]) {
    let Some(mut prev) = series.first().copied() else { return };
    for e in series.iter_mut().skip(1) {
        for (x, p) in e.iter_mut().zip(prev.iter()) {
            *x -= 360.0 * ((*x - p) / 360.0).round();
        }
        prev = *e;
    }
}

fn quat(q: [f32; 4]) -> DQuat {
    let q = DQuat::from_xyzw(q[0] as f64, q[1] as f64, q[2] as f64, q[3] as f64);
    if q.length_squared() > 1e-18 {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

fn ktime(t: f32) -> i64 {
    (t as f64 * KTIME).round() as i64
}

fn time_mode(fps: f64) -> i32 {
    let table = [(120.0, 1), (100.0, 2), (60.0, 3), (50.0, 4), (48.0, 5), (30.0, 6), (25.0, 10), (24.0, 11), (1000.0, 12), (96.0, 15), (72.0, 16)];
    table.iter().find(|(f, _)| (f - fps).abs() < 1e-6).map(|(_, m)| *m).unwrap_or(14)
}

fn model_node(id: i64, name: &str, class: &str, t: [f64; 3], r: [f64; 3], s: [f64; 3]) -> N {
    N::new("Model")
        .l(id)
        .s(&nm(name, "Model"))
        .s(class)
        .k(leaf("Version", V::I32(232)))
        .k(props70(vec![
            pe("InheritType", 1),
            pi("DefaultAttributeIndex", 0),
            pv3("Lcl Translation", "Lcl Translation", "A", t),
            pv3("Lcl Rotation", "Lcl Rotation", "A", r),
            pv3("Lcl Scaling", "Lcl Scaling", "A", s),
        ]))
        .k(leaf("MultiLayer", V::I32(0)))
        .k(leaf("MultiTake", V::I32(0)))
        .k(leaf("Shading", V::Bool(true)))
        .k(leaf("Culling", V::S("CullingOff".into())))
}

fn curve(sc: &mut Scene, times: &[i64], values: Vec<f32>) -> i64 {
    let id = sc.id();
    let n = times.len() as i32;
    let first = values.first().copied().unwrap_or(0.0) as f64;
    sc.add(
        "AnimationCurve",
        N::new("AnimationCurve")
            .l(id)
            .s(&nm("", "AnimCurve"))
            .s("")
            .k(leaf("Default", V::F64(first)))
            .k(leaf("KeyVer", V::I32(4008)))
            .k(leaf("KeyTime", V::I64s(times.to_vec())))
            .k(leaf("KeyValueFloat", V::F32s(values)))
            .k(leaf("KeyAttrFlags", V::I32s(vec![4])))
            .k(leaf("KeyAttrDataFloat", V::F32s(vec![0.0; 4])))
            .k(leaf("KeyAttrRefCount", V::I32s(vec![n]))),
    );
    id
}

fn curve_node(sc: &mut Scene, name: &str, channels: &[(&str, f64)]) -> i64 {
    let id = sc.id();
    let list: Vec<N> = channels.iter().map(|(c, v)| p70(&format!("d|{c}"), "Number", "", "A", vec![V::F64(*v)])).collect();
    sc.add("AnimationCurveNode", N::new("AnimationCurveNode").l(id).s(&nm(name, "AnimCurveNode")).s("").k(props70(list)));
    id
}

fn mat_flat(m: DMat4) -> Vec<f64> {
    m.to_cols_array().to_vec()
}

fn keep_times(times: &[f32], limit: usize) -> (Vec<usize>, Vec<i64>) {
    let mut keep = Vec::new();
    let mut kt: Vec<i64> = Vec::new();
    for (i, t) in times.iter().enumerate().take(limit) {
        let k = ktime(*t);
        if kt.last().is_none_or(|last| k > *last) && t.is_finite() {
            keep.push(i);
            kt.push(k);
        }
    }
    (keep, kt)
}

fn turn_keys(track: &Track, keep: &[usize], fps: f32) -> (Vec<i64>, Vec<DQuat>) {
    let fps = if fps.is_finite() && fps > 0.0 { fps as f64 } else { 30.0 };
    let mut times = Vec::with_capacity(keep.len());
    let mut turns = Vec::with_capacity(keep.len());
    for (n, i) in keep.iter().enumerate() {
        let from = quat(track.rotations[*i]);
        times.push(ktime(track.times[*i]));
        turns.push(from);
        let Some(next) = keep.get(n + 1) else { break };
        let to = quat(track.rotations[*next]);
        let (start, end) = (track.times[*i] as f64 * fps, track.times[*next] as f64 * fps);
        let angle = 2.0 * from.dot(to).abs().min(1.0).acos().to_degrees();
        if angle <= MAX_TURN || end - start < 1.5 {
            continue;
        }
        let stride = ((end - start) / angle.ceil()).floor().max(1.0);
        let mut frame = (start + 0.25).ceil();
        while frame < end - 0.25 {
            times.push((frame / fps * KTIME).round() as i64);
            turns.push(from.slerp(to, (frame - start) / (end - start)));
            frame += stride;
        }
    }
    (times, turns)
}

pub fn to_fbx(doc: &Document, opts: &FbxOptions) -> Result<(Vec<u8>, Value), String> {
    to_fbx_with(doc, opts, false)
}

pub fn to_fbx_with(doc: &Document, opts: &FbxOptions, index_morph_names: bool) -> Result<(Vec<u8>, Value), String> {
    doc.validate()?;
    let s = match opts.unit {
        FbxUnit::Metre => 1.0f64,
        FbxUnit::Centimetre => 100.0,
    };
    let unit_scale_factor = if opts.unit == FbxUnit::Metre { 100.0 } else { 1.0 };
    let up = match opts.axis {
        FbxAxis::YUp => DVec3::Y,
        FbxAxis::ZUp => DVec3::Z,
    };
    let facing = match &opts.forward {
        Some(f) => parse_dir(f)?,
        None => match opts.axis {
            FbxAxis::YUp => DVec3::Z,
            FbxAxis::ZUp => -DVec3::Y,
        },
    };
    if facing.dot(up).abs() > 0.5 {
        return Err("forward must be perpendicular to the up axis".into());
    }
    let right = up.cross(facing);
    let rot = DMat3::from_cols(right, up, facing);
    let rot4 = DMat4::from_mat3(rot);
    let qr = DQuat::from_mat3(&rot).normalize();
    let (up_i, up_s) = axis_of(up);
    let (front_i, front_s) = axis_of(facing);
    let (coord_i, coord_s) = axis_of(right);

    let skel = doc.skeleton.as_ref().filter(|k| !k.joints.is_empty());
    let mut joint_of_node: HashMap<usize, usize> = HashMap::new();
    let mut joint_by_name: HashMap<&str, usize> = HashMap::new();
    if let Some(k) = skel {
        for (ji, j) in k.joints.iter().enumerate() {
            joint_of_node.entry(j.node).or_insert(ji);
            joint_by_name.entry(j.name.as_str()).or_insert(ji);
        }
    }

    let mut sc = Scene { next: 1_000_000, objects: Vec::new(), conns: Vec::new(), counts: HashMap::new() };
    let node_name = |i: usize| -> String {
        let n = &doc.nodes[i].name;
        if n.is_empty() {
            format!("Node{i}")
        } else {
            n.clone()
        }
    };
    let node_id: Vec<i64> = (0..doc.nodes.len()).map(|_| sc.id()).collect();
    let taken: std::collections::HashSet<String> = (0..doc.nodes.len()).map(node_name).collect();
    let skinned_mesh = |m: usize| skel.is_some() && doc.meshes[m].skinned();
    let mut claimed = vec![false; doc.meshes.len()];
    let mut mesh_model = vec![0i64; doc.meshes.len()];
    let mut mesh_order: Vec<(usize, i64)> = Vec::new();

    for (i, node) in doc.nodes.iter().enumerate() {
        let is_joint = joint_of_node.contains_key(&i);
        let single = if !is_joint && node.meshes.len() == 1 && !skinned_mesh(node.meshes[0]) && !claimed[node.meshes[0]] { Some(node.meshes[0]) } else { None };
        let class = if is_joint {
            "LimbNode"
        } else if single.is_some() {
            "Mesh"
        } else {
            "Null"
        };
        let is_root = node.parent.is_none();
        let t = DVec3::new(node.translation[0] as f64, node.translation[1] as f64, node.translation[2] as f64) * s;
        let t = if is_root { rot * t } else { t };
        let q = quat(node.rotation);
        let q = if is_root { qr * q } else { q };
        let name = node_name(i);
        sc.add("Model", model_node(node_id[i], &name, class, t.to_array(), euler_xyz(q), [node.scale[0] as f64, node.scale[1] as f64, node.scale[2] as f64]));
        match class {
            "LimbNode" => {
                let aid = sc.id();
                sc.add("NodeAttribute", N::new("NodeAttribute").l(aid).s(&nm(&name, "NodeAttribute")).s("LimbNode").k(props70(vec![pd("Size", 1.0)])).k(leaf("TypeFlags", V::S("Skeleton".into()))));
                sc.oo(aid, node_id[i]);
            }
            "Null" => {
                let aid = sc.id();
                sc.add("NodeAttribute", N::new("NodeAttribute").l(aid).s(&nm(&name, "NodeAttribute")).s("Null").k(props70(vec![])).k(leaf("TypeFlags", V::S("Null".into()))));
                sc.oo(aid, node_id[i]);
            }
            _ => {}
        }
        match node.parent {
            Some(p) => sc.oo(node_id[i], node_id[p]),
            None => sc.oo(node_id[i], 0),
        }
        if let Some(m) = single {
            claimed[m] = true;
            mesh_model[m] = node_id[i];
            mesh_order.push((m, node_id[i]));
        }
    }
    for (i, node) in doc.nodes.iter().enumerate() {
        for &m in &node.meshes {
            if claimed[m] {
                continue;
            }
            claimed[m] = true;
            let id = sc.id();
            mesh_model[m] = id;
            let skinned = skinned_mesh(m);
            let mut name = doc.meshes[m].name.clone();
            if name.is_empty() || taken.contains(&name) {
                name = format!("{name}_mesh{m}");
            }
            sc.add("Model", model_node(id, &name, "Mesh", [0.0; 3], [0.0; 3], [1.0; 3]));
            if skinned {
                sc.oo(id, 0);
            } else {
                sc.oo(id, node_id[i]);
            }
            mesh_order.push((m, id));
        }
    }
    for m in 0..doc.meshes.len() {
        if claimed[m] {
            continue;
        }
        claimed[m] = true;
        let id = sc.id();
        mesh_model[m] = id;
        let mut name = doc.meshes[m].name.clone();
        if name.is_empty() || taken.contains(&name) {
            name = format!("{name}_mesh{m}");
        }
        sc.add("Model", model_node(id, &name, "Mesh", [0.0; 3], [0.0; 3], [1.0; 3]));
        sc.oo(id, 0);
        mesh_order.push((m, id));
    }

    let texture_mode = opts.textures;
    let texture_paths = texture_names(doc, opts);
    let mut video_of: HashMap<usize, i64> = HashMap::new();
    let mut texture_total = 0usize;
    let mut dropped: Vec<String> = Vec::new();
    let mat_id: Vec<i64> = doc.materials.iter().map(|_| sc.id()).collect();
    let mut used_material = vec![false; doc.materials.len()];
    for &(m, _) in &mesh_order {
        if let Some(mi) = doc.meshes[m].material.filter(|x| *x < doc.materials.len()) {
            used_material[mi] = true;
        }
    }
    for (mi, material) in doc.materials.iter().enumerate() {
        if !used_material[mi] {
            continue;
        }
        let c = material.base_color;
        let slot_image = |t: Option<usize>| t.filter(|i| texture_mode != FbxTextures::None && *i < doc.images.len());
        let slots = [("DiffuseColor", "Diffuse", slot_image(material.base_tex)), ("NormalMap", "Normal", slot_image(material.normal_tex)), ("EmissiveColor", "Emissive", slot_image(material.emissive_tex))];
        let tint = if slots[0].2.is_some() { [1.0; 3] } else { [c[0] as f64, c[1] as f64, c[2] as f64] };
        let mut list = vec![pv3("DiffuseColor", "Color", "A", tint)];
        if material.emissive != [0.0; 3] || slots[2].2.is_some() {
            let e = if material.emissive == [0.0; 3] { [1.0; 3] } else { material.emissive.map(f64::from) };
            list.push(pv3("EmissiveColor", "Color", "A", e));
        }
        if c[3] < 1.0 {
            list.push(pd("Opacity", c[3] as f64));
        }
        let name = if material.name.is_empty() { format!("Material{mi}") } else { material.name.clone() };
        sc.add(
            "Material",
            N::new("Material")
                .l(mat_id[mi])
                .s(&nm(&name, "Material"))
                .s("")
                .k(leaf("Version", V::I32(102)))
                .k(leaf("ShadingModel", V::S("lambert".into())))
                .k(leaf("MultiLayer", V::I32(0)))
                .k(props70(list)),
        );
        for (prop, label, image) in slots {
            let Some(ii) = image else { continue };
            let rel = &texture_paths[ii];
            let abs = match opts.target.as_deref().and_then(|t| std::path::Path::new(t).parent()) {
                Some(dir) if dir.is_absolute() => dir.join(rel).to_string_lossy().replace('\\', "/"),
                _ => rel.clone(),
            };
            let video = match video_of.get(&ii) {
                Some(v) => *v,
                None => {
                    let v = sc.id();
                    let embedded = (texture_mode == FbxTextures::Embed).then(|| doc.images[ii].bytes.as_slice());
                    sc.add("Video", video_node(v, &format!("{name}_{label}"), rel, &abs, embedded));
                    video_of.insert(ii, v);
                    v
                }
            };
            let tid = sc.id();
            sc.add("Texture", texture_node(tid, &format!("{name}_{label}"), rel, &abs));
            sc.oo(video, tid);
            sc.op(tid, mat_id[mi], prop);
            texture_total += 1;
        }
        for (slot, tex) in [("occlusion", material.occlusion_tex), ("metallic_roughness", material.metal_rough_tex), ("specular_color", material.specular_color_tex)] {
            if tex.is_some() {
                dropped.push(format!("{name}: {slot}"));
            }
        }
    }

    let mut channel_ids: Vec<Vec<i64>> = vec![Vec::new(); doc.meshes.len()];
    let mut skin_models: Vec<i64> = Vec::new();
    let mut vertex_total = 0usize;
    let mut cluster_total = 0usize;
    for &(m, model) in &mesh_order {
        let mesh = &doc.meshes[m];
        let skinned = skinned_mesh(m);
        let n = mesh.positions.len();
        vertex_total += n;
        let place = |p: [f32; 3]| -> DVec3 {
            let v = DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64) * s;
            if skinned {
                rot * v
            } else {
                v
            }
        };
        let turn = |p: [f32; 3]| -> DVec3 {
            let v = DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
            if skinned {
                rot * v
            } else {
                v
            }
        };
        let gid = sc.id();
        let mut vertices: Vec<f64> = Vec::with_capacity(n * 3);
        for p in &mesh.positions {
            vertices.extend_from_slice(&place(*p).to_array());
        }
        let indices: Vec<u32> = if mesh.indices.is_empty() && n.is_multiple_of(3) { (0..n as u32).collect() } else { mesh.indices.clone() };
        let mut poly: Vec<i32> = Vec::with_capacity(indices.len());
        let triangles = indices.as_chunks::<3>().0;
        for tri in triangles {
            poly.push(tri[0] as i32);
            poly.push(tri[1] as i32);
            poly.push(!(tri[2] as i32));
        }
        let corners: Vec<u32> = triangles.iter().flatten().copied().collect();
        let mut geometry = N::new("Geometry")
            .l(gid)
            .s(&nm(&mesh.name, "Geometry"))
            .s("Mesh")
            .k(props70(vec![]))
            .k(leaf("GeometryVersion", V::I32(124)))
            .k(leaf("Vertices", V::F64s(vertices)))
            .k(leaf("PolygonVertexIndex", V::I32s(poly)));
        let mut layer = N::new("Layer").i(0).k(leaf("Version", V::I32(100)));
        if mesh.normals.len() == n {
            let mut normals: Vec<f64> = Vec::with_capacity(corners.len() * 3);
            for &c in &corners {
                normals.extend_from_slice(&turn(mesh.normals[c as usize]).to_array());
            }
            geometry = geometry.k(
                N::new("LayerElementNormal")
                    .i(0)
                    .k(leaf("Version", V::I32(102)))
                    .k(leaf("Name", V::S(String::new())))
                    .k(leaf("MappingInformationType", V::S("ByPolygonVertex".into())))
                    .k(leaf("ReferenceInformationType", V::S("Direct".into())))
                    .k(leaf("Normals", V::F64s(normals))),
            );
            layer = layer.k(N::new("LayerElement").k(leaf("Type", V::S("LayerElementNormal".into()))).k(leaf("TypedIndex", V::I32(0))));
        }
        if mesh.uvs.len() == n {
            let mut uv: Vec<f64> = Vec::with_capacity(n * 2);
            for t in &mesh.uvs {
                uv.push(t[0] as f64);
                uv.push(1.0 - t[1] as f64);
            }
            geometry = geometry.k(
                N::new("LayerElementUV")
                    .i(0)
                    .k(leaf("Version", V::I32(101)))
                    .k(leaf("Name", V::S("map1".into())))
                    .k(leaf("MappingInformationType", V::S("ByPolygonVertex".into())))
                    .k(leaf("ReferenceInformationType", V::S("IndexToDirect".into())))
                    .k(leaf("UV", V::F64s(uv)))
                    .k(leaf("UVIndex", V::I32s(corners.iter().map(|c| *c as i32).collect()))),
            );
            layer = layer.k(N::new("LayerElement").k(leaf("Type", V::S("LayerElementUV".into()))).k(leaf("TypedIndex", V::I32(0))));
        }
        let material = mesh.material.filter(|x| *x < doc.materials.len());
        if material.is_some() {
            geometry = geometry.k(
                N::new("LayerElementMaterial")
                    .i(0)
                    .k(leaf("Version", V::I32(101)))
                    .k(leaf("Name", V::S(String::new())))
                    .k(leaf("MappingInformationType", V::S("AllSame".into())))
                    .k(leaf("ReferenceInformationType", V::S("IndexToDirect".into())))
                    .k(leaf("Materials", V::I32s(vec![0]))),
            );
            layer = layer.k(N::new("LayerElement").k(leaf("Type", V::S("LayerElementMaterial".into()))).k(leaf("TypedIndex", V::I32(0))));
        }
        geometry = geometry.k(layer);
        sc.add("Geometry", geometry);
        sc.oo(gid, model);
        if let Some(mi) = material {
            sc.oo(mat_id[mi], model);
        }

        if let (true, Some(k)) = (skinned, skel) {
            let mut per_joint: Vec<Vec<(i32, f64)>> = vec![Vec::new(); k.joints.len()];
            for v in 0..n {
                let mut merged: Vec<(usize, f64)> = Vec::new();
                for set in &mesh.skin {
                    let (Some(js), Some(ws)) = (set.joints.get(v), set.weights.get(v)) else { continue };
                    for slot in 0..4 {
                        let (j, w) = (js[slot] as usize, ws[slot] as f64);
                        if w <= 0.0 || j >= k.joints.len() {
                            continue;
                        }
                        match merged.iter_mut().find(|(x, _)| *x == j) {
                            Some(e) => e.1 += w,
                            None => merged.push((j, w)),
                        }
                    }
                }
                for (j, w) in merged {
                    per_joint[j].push((v as i32, w));
                }
            }
            let skin_id = sc.id();
            sc.add(
                "Deformer",
                N::new("Deformer").l(skin_id).s(&nm(&mesh.name, "Deformer")).s("Skin").k(leaf("Version", V::I32(101))).k(leaf("Link_DeformAcuracy", V::F64(50.0))).k(leaf("SkinningType", V::S("Linear".into()))),
            );
            sc.oo(skin_id, gid);
            for (ji, list) in per_joint.into_iter().enumerate() {
                let joint = &k.joints[ji];
                let ibm = DMat4::from_cols_array(&joint.inverse_bind.map(|x| x as f64));
                let mut bind = ibm.inverse();
                bind.w_axis = (bind.w_axis.truncate() * s).extend(1.0);
                let link = rot4 * bind;
                let cid = sc.id();
                sc.add(
                    "Deformer",
                    N::new("Deformer")
                        .l(cid)
                        .s(&nm(&joint.name, "SubDeformer"))
                        .s("Cluster")
                        .k(leaf("Version", V::I32(100)))
                        .k(N::new("UserData").s("").s(""))
                        .k(leaf("Indexes", V::I32s(list.iter().map(|x| x.0).collect())))
                        .k(leaf("Weights", V::F64s(list.iter().map(|x| x.1).collect())))
                        .k(leaf("Transform", V::F64s(mat_flat(link.inverse()))))
                        .k(leaf("TransformLink", V::F64s(mat_flat(link)))),
                );
                sc.oo(cid, skin_id);
                sc.oo(node_id[joint.node], cid);
                cluster_total += 1;
            }
            skin_models.push(model);
        }

        let usable: Vec<usize> = (0..mesh.morphs.len()).filter(|i| mesh.morphs[*i].positions.len() == n).collect();
        if !usable.is_empty() {
            let bs = sc.id();
            sc.add("Deformer", N::new("Deformer").l(bs).s(&nm(&mesh.name, "Deformer")).s("BlendShape").k(leaf("Version", V::I32(100))));
            sc.oo(bs, gid);
            for (slot, mi) in usable.into_iter().enumerate() {
                let morph = &mesh.morphs[mi];
                let label = if index_morph_names { slot.to_string() } else { morph.name.clone() };
                let mut indexes: Vec<i32> = Vec::new();
                let mut offsets: Vec<f64> = Vec::new();
                let mut normals: Vec<f64> = Vec::new();
                let with_normals = morph.normals.len() == n;
                for v in 0..n {
                    let d = morph.positions[v];
                    if d == [0.0; 3] {
                        continue;
                    }
                    indexes.push(v as i32);
                    let o = if skinned { rot * (DVec3::new(d[0] as f64, d[1] as f64, d[2] as f64) * s) } else { DVec3::new(d[0] as f64, d[1] as f64, d[2] as f64) * s };
                    offsets.extend_from_slice(&o.to_array());
                    if with_normals {
                        normals.extend_from_slice(&turn(morph.normals[v]).to_array());
                    }
                }
                let ch = sc.id();
                let shape = sc.id();
                let weight = mesh.morph_weights.get(mi).copied().unwrap_or(0.0) as f64 * 100.0;
                sc.add(
                    "Deformer",
                    N::new("Deformer").l(ch).s(&nm(&label, "SubDeformer")).s("BlendShapeChannel").k(leaf("Version", V::I32(100))).k(leaf("DeformPercent", V::F64(weight))).k(leaf("FullWeights", V::F64s(vec![100.0]))),
                );
                let mut g = N::new("Geometry").l(shape).s(&nm(&label, "Geometry")).s("Shape").k(leaf("Version", V::I32(100))).k(leaf("Indexes", V::I32s(indexes))).k(leaf("Vertices", V::F64s(offsets)));
                if with_normals {
                    g = g.k(leaf("Normals", V::F64s(normals)));
                }
                sc.add("Geometry", g);
                sc.oo(ch, bs);
                sc.oo(shape, ch);
                channel_ids[m].push(ch);
            }
        }
    }

    if let Some(k) = skel.filter(|_| !skin_models.is_empty()) {
        let pid = sc.id();
        let mut pose = N::new("Pose").l(pid).s(&nm("BindPose", "Pose")).s("BindPose").k(leaf("Type", V::S("BindPose".into()))).k(leaf("Version", V::I32(100)));
        let mut entries: Vec<(i64, Vec<f64>)> = Vec::new();
        for joint in &k.joints {
            let mut bind = DMat4::from_cols_array(&joint.inverse_bind.map(|x| x as f64)).inverse();
            bind.w_axis = (bind.w_axis.truncate() * s).extend(1.0);
            entries.push((node_id[joint.node], mat_flat(rot4 * bind)));
        }
        for m in &skin_models {
            entries.push((*m, mat_flat(DMat4::IDENTITY)));
        }
        pose = pose.k(leaf("NbPoseNodes", V::I32(entries.len() as i32)));
        for (id, mat) in entries {
            pose = pose.k(N::new("PoseNode").k(leaf("Node", V::I64(id))).k(leaf("Matrix", V::F64s(mat))));
        }
        sc.add("Pose", pose);
    }

    let mut stack_names: Vec<String> = Vec::new();
    let mut stack_spans: Vec<i64> = Vec::new();
    let mut curve_total = 0usize;
    let mut first_fps = 30.0f64;
    let mut longest = 0i64;
    if opts.embed_anim {
        for (ci, clip) in doc.clips.iter().enumerate() {
            let stack = sc.id();
            let layer = sc.id();
            let curves_before = sc.counts.get("AnimationCurve").copied().unwrap_or(0);
            let mut last_time = 0i64;
            for track in &clip.tracks {
                let Some(&ji) = joint_by_name.get(track.joint.as_str()) else { continue };
                let node_index = skel.map(|k| k.joints[ji].node).unwrap_or(0);
                let model = node_id[node_index];
                let is_root = doc.nodes[node_index].parent.is_none();
                let n = track.times.len().min(track.rotations.len());
                let (keep, kt) = keep_times(&track.times, n);
                if keep.is_empty() {
                    continue;
                }
                last_time = last_time.max(*kt.last().unwrap());
                let (turn_times, turns) = turn_keys(track, &keep, clip.fps);
                let mut eulers: Vec<[f64; 3]> = turns.into_iter().map(|q| euler_xyz(if is_root { qr * q } else { q })).collect();
                unwrap_series(&mut eulers);
                let node = curve_node(&mut sc, "R", &[("X", eulers[0][0]), ("Y", eulers[0][1]), ("Z", eulers[0][2])]);
                for (c, label) in ["d|X", "d|Y", "d|Z"].iter().enumerate() {
                    let id = curve(&mut sc, &turn_times, eulers.iter().map(|e| e[c] as f32).collect());
                    sc.op(id, node, label);
                }
                sc.op(node, model, "Lcl Rotation");
                sc.oo(node, layer);
                if track.translations.len() >= n && n > 0 {
                    let moved: Vec<[f64; 3]> = keep
                        .iter()
                        .map(|i| {
                            let t = DVec3::new(track.translations[*i][0] as f64, track.translations[*i][1] as f64, track.translations[*i][2] as f64) * s;
                            (if is_root { rot * t } else { t }).to_array()
                        })
                        .collect();
                    let node = curve_node(&mut sc, "T", &[("X", moved[0][0]), ("Y", moved[0][1]), ("Z", moved[0][2])]);
                    for (c, label) in ["d|X", "d|Y", "d|Z"].iter().enumerate() {
                        let id = curve(&mut sc, &kt, moved.iter().map(|e| e[c] as f32).collect());
                        sc.op(id, node, label);
                    }
                    sc.op(node, model, "Lcl Translation");
                    sc.oo(node, layer);
                }
            }
            for track in &clip.scales {
                let Some(&ji) = joint_by_name.get(track.joint.as_str()) else { continue };
                let model = node_id[skel.map(|k| k.joints[ji].node).unwrap_or(0)];
                let n = track.times.len().min(track.scales.len());
                let (keep, kt) = keep_times(&track.times, n);
                if keep.is_empty() {
                    continue;
                }
                last_time = last_time.max(*kt.last().unwrap());
                let node = curve_node(&mut sc, "S", &[("X", track.scales[keep[0]][0] as f64), ("Y", track.scales[keep[0]][1] as f64), ("Z", track.scales[keep[0]][2] as f64)]);
                for (c, label) in ["d|X", "d|Y", "d|Z"].iter().enumerate() {
                    let id = curve(&mut sc, &kt, keep.iter().map(|i| track.scales[*i][c]).collect());
                    sc.op(id, node, label);
                }
                sc.op(node, model, "Lcl Scaling");
                sc.oo(node, layer);
            }
            for track in &clip.morphs {
                let Some(channels) = channel_ids.get(track.mesh).filter(|c| !c.is_empty()) else { continue };
                let mesh = &doc.meshes[track.mesh];
                let usable: Vec<usize> = (0..mesh.morphs.len()).filter(|i| mesh.morphs[*i].positions.len() == mesh.positions.len()).collect();
                let n = track.times.len().min(track.weights.len());
                let (keep, kt) = keep_times(&track.times, n);
                if keep.is_empty() || keep.iter().any(|i| track.weights[*i].len() != mesh.morphs.len()) {
                    continue;
                }
                last_time = last_time.max(*kt.last().unwrap());
                for (slot, mi) in usable.iter().enumerate() {
                    let values: Vec<f32> = keep.iter().map(|i| track.weights[*i][*mi] * 100.0).collect();
                    let base = mesh.morph_weights.get(*mi).copied().unwrap_or(0.0) * 100.0;
                    if values.iter().all(|v| (v - base).abs() < 1e-9) {
                        continue;
                    }
                    let node = curve_node(&mut sc, "DeformPercent", &[("DeformPercent", values[0] as f64)]);
                    let id = curve(&mut sc, &kt, values);
                    sc.op(id, node, "d|DeformPercent");
                    sc.op(node, channels[slot], "DeformPercent");
                    sc.oo(node, layer);
                }
            }
            let span = last_time.max(ktime(clip.duration.max(0.0)));
            let name = if clip.name.is_empty() { format!("Take {:03}", ci + 1) } else { clip.name.clone() };
            sc.add(
                "AnimationStack",
                N::new("AnimationStack").l(stack).s(&nm(&name, "AnimStack")).s("").k(props70(vec![
                    p70("LocalStart", "KTime", "Time", "", vec![V::I64(0)]),
                    p70("LocalStop", "KTime", "Time", "", vec![V::I64(span)]),
                    p70("ReferenceStart", "KTime", "Time", "", vec![V::I64(0)]),
                    p70("ReferenceStop", "KTime", "Time", "", vec![V::I64(span)]),
                ])),
            );
            sc.add("AnimationLayer", N::new("AnimationLayer").l(layer).s(&nm("BaseLayer", "AnimLayer")).s(""));
            sc.oo(layer, stack);
            sc.oo(stack, 0);
            let made = sc.counts.get("AnimationCurve").copied().unwrap_or(0) - curves_before;
            curve_total += made;
            if ci == 0 && clip.fps > 0.0 {
                first_fps = clip.fps as f64;
            }
            longest = longest.max(span);
            stack_names.push(name);
            stack_spans.push(span);
        }
    }

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"Kaydara FBX Binary  \0");
    out.extend_from_slice(&[0x1a, 0x00]);
    put_u32(&mut out, VERSION);

    let creator = format!("FormRig {}", crate::APP_VERSION);
    let header = N::new("FBXHeaderExtension")
        .k(leaf("FBXHeaderVersion", V::I32(1003)))
        .k(leaf("FBXVersion", V::I32(VERSION as i32)))
        .k(leaf("EncryptionType", V::I32(0)))
        .k(
            N::new("CreationTimeStamp")
                .k(leaf("Version", V::I32(1000)))
                .k(leaf("Year", V::I32(1970)))
                .k(leaf("Month", V::I32(1)))
                .k(leaf("Day", V::I32(1)))
                .k(leaf("Hour", V::I32(10)))
                .k(leaf("Minute", V::I32(0)))
                .k(leaf("Second", V::I32(0)))
                .k(leaf("Millisecond", V::I32(0))),
        )
        .k(leaf("Creator", V::S(creator.clone())))
        .k(
            N::new("SceneInfo").s(&nm("GlobalInfo", "SceneInfo")).s("UserData").k(leaf("Type", V::S("UserData".into()))).k(leaf("Version", V::I32(100))).k(
                N::new("MetaData")
                    .k(leaf("Version", V::I32(100)))
                    .k(leaf("Title", V::S(doc.name.clone())))
                    .k(leaf("Subject", V::S(String::new())))
                    .k(leaf("Author", V::S(String::new())))
                    .k(leaf("Keywords", V::S(String::new())))
                    .k(leaf("Revision", V::S(String::new())))
                    .k(leaf("Comment", V::S(String::new()))),
            ),
        );
    let globals = N::new("GlobalSettings").k(leaf("Version", V::I32(1000))).k(props70(vec![
        pi("UpAxis", up_i),
        pi("UpAxisSign", up_s),
        pi("FrontAxis", front_i),
        pi("FrontAxisSign", front_s),
        pi("CoordAxis", coord_i),
        pi("CoordAxisSign", coord_s),
        pi("OriginalUpAxis", up_i),
        pi("OriginalUpAxisSign", up_s),
        pd("UnitScaleFactor", unit_scale_factor),
        pd("OriginalUnitScaleFactor", unit_scale_factor),
        p70("AmbientColor", "ColorRGB", "Color", "", vec![V::F64(0.0), V::F64(0.0), V::F64(0.0)]),
        p70("DefaultCamera", "KString", "", "", vec![V::S("Producer Perspective".into())]),
        pe("TimeMode", time_mode(first_fps)),
        p70("TimeSpanStart", "KTime", "Time", "", vec![V::I64(0)]),
        p70("TimeSpanStop", "KTime", "Time", "", vec![V::I64(longest)]),
        pd("CustomFrameRate", first_fps),
    ]));
    let active = stack_names.first().cloned().unwrap_or_default();
    let documents = N::new("Documents").k(leaf("Count", V::I32(1))).k(
        N::new("Document")
            .l(1)
            .s("Scene")
            .s("Scene")
            .k(props70(vec![p70("SourceObject", "object", "", "", vec![]), p70("ActiveAnimStackName", "KString", "", "", vec![V::S(active)])]))
            .k(leaf("RootNode", V::I64(0))),
    );

    let order = ["Geometry", "Model", "NodeAttribute", "Material", "Texture", "Video", "Deformer", "Pose", "AnimationStack", "AnimationLayer", "AnimationCurveNode", "AnimationCurve"];
    let mut defs = N::new("Definitions").k(leaf("Version", V::I32(100)));
    let present: Vec<&str> = order.iter().copied().filter(|k| sc.counts.get(*k).copied().unwrap_or(0) > 0).collect();
    defs = defs.k(leaf("Count", V::I32(present.len() as i32 + 1))).k(N::new("ObjectType").s("GlobalSettings").k(leaf("Count", V::I32(1))));
    for kind in present {
        let mut t = N::new("ObjectType").s(kind).k(leaf("Count", V::I32(sc.counts[kind] as i32)));
        if kind == "Model" {
            t = t.k(N::new("PropertyTemplate").s("FbxNode").k(props70(vec![
                pe("QuaternionInterpolate", 0),
                pe("RotationOrder", 0),
                pe("InheritType", 0),
                pi("DefaultAttributeIndex", -1),
                pv3("Lcl Translation", "Lcl Translation", "A", [0.0; 3]),
                pv3("Lcl Rotation", "Lcl Rotation", "A", [0.0; 3]),
                pv3("Lcl Scaling", "Lcl Scaling", "A", [1.0; 3]),
                p70("Visibility", "Visibility", "", "A", vec![V::F64(1.0)]),
            ])));
        }
        defs = defs.k(t);
    }

    let objects = {
        let mut n = N::new("Objects");
        n.kids = std::mem::take(&mut sc.objects);
        n
    };
    let mut connections = N::new("Connections");
    for (child, parent, prop) in &sc.conns {
        let mut c = N::new("C").s(if prop.is_some() { "OP" } else { "OO" }).l(*child).l(*parent);
        if let Some(p) = prop {
            c = c.s(p);
        }
        connections = connections.k(c);
    }
    let mut takes = N::new("Takes").k(leaf("Current", V::S(String::new())));
    for (name, span) in stack_names.iter().zip(&stack_spans) {
        takes = takes.k(N::new("Take").s(name).k(leaf("FileName", V::S(format!("{name}.tak")))).k(N::new("LocalTime").l(0).l(*span)).k(N::new("ReferenceTime").l(0).l(*span)));
    }

    let top = vec![
        header,
        leaf("FileId", V::Raw(FILE_ID.to_vec())),
        leaf("CreationTime", V::S(CREATION.into())),
        leaf("Creator", V::S(creator)),
        globals,
        documents,
        N::new("References"),
        defs,
        objects,
        connections,
        takes,
    ];
    for n in &top {
        write_node(&mut out, n);
    }
    out.extend_from_slice(&[0u8; 13]);
    out.extend_from_slice(&FOOT_ID);
    out.extend_from_slice(&[0u8; 4]);
    let at = out.len();
    let mut pad = ((at + 15) & !15) - at;
    if pad == 0 {
        pad = 16;
    }
    out.extend(std::iter::repeat_n(0u8, pad));
    put_u32(&mut out, VERSION);
    out.extend(std::iter::repeat_n(0u8, 120));
    out.extend_from_slice(&FOOT_MAGIC);
    if out.len() > u32::MAX as usize {
        return Err("the FBX file would be larger than 4 GB".into());
    }

    let report = json!({
        "bytes": out.len(),
        "version": VERSION,
        "unit": if opts.unit == FbxUnit::Metre { "m" } else { "cm" },
        "unit_scale_factor": unit_scale_factor,
        "axis": if opts.axis == FbxAxis::YUp { "y_up" } else { "z_up" },
        "up": up.to_array(),
        "forward": facing.to_array(),
        "models": sc.counts.get("Model").copied().unwrap_or(0),
        "joints": skel.map_or(0, |k| k.joints.len()),
        "meshes": doc.meshes.len(),
        "vertices": vertex_total,
        "clusters": cluster_total,
        "blend_shapes": channel_ids.iter().map(|c| c.len()).sum::<usize>(),
        "clips": stack_names.len(),
        "curves": curve_total,
        "textures": {
            "mode": match texture_mode {
                FbxTextures::None => "none",
                FbxTextures::Copy => "copy",
                FbxTextures::Embed => "embed",
            },
            "attached": texture_total,
            "folder": if texture_mode == FbxTextures::Copy && texture_total > 0 { Value::String(format!("{}.textures", texture_stem(opts))) } else { Value::Null },
            "dropped": dropped,
        },
    });
    Ok((out, report))
}
