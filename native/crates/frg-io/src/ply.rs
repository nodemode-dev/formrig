use frg_core::Mesh;

#[derive(Clone, Copy)]
enum Kind {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Kind {
    fn parse(text: &str) -> Result<Kind, String> {
        Ok(match text {
            "char" | "int8" => Kind::I8,
            "uchar" | "uint8" => Kind::U8,
            "short" | "int16" => Kind::I16,
            "ushort" | "uint16" => Kind::U16,
            "int" | "int32" => Kind::I32,
            "uint" | "uint32" => Kind::U32,
            "float" | "float32" => Kind::F32,
            "double" | "float64" => Kind::F64,
            other => return Err(format!("unknown PLY type {other}")),
        })
    }

    fn size(self) -> usize {
        match self {
            Kind::I8 | Kind::U8 => 1,
            Kind::I16 | Kind::U16 => 2,
            Kind::I32 | Kind::U32 | Kind::F32 => 4,
            Kind::F64 => 8,
        }
    }
}

struct Prop {
    name: String,
    kind: Kind,
    list: Option<Kind>,
}

struct Element {
    name: String,
    count: usize,
    props: Vec<Prop>,
}

enum Source<'a> {
    Ascii(std::str::SplitAsciiWhitespace<'a>),
    Binary(&'a [u8], usize),
}

impl Source<'_> {
    fn read(&mut self, kind: Kind) -> Result<f64, String> {
        match self {
            Source::Ascii(tokens) => tokens.next().ok_or("the PLY data ends early")?.parse::<f64>().map_err(|_| "the PLY data has a bad number".to_string()),
            Source::Binary(data, at) => {
                let n = kind.size();
                let b = data.get(*at..*at + n).ok_or("the PLY data ends early")?;
                *at += n;
                Ok(match kind {
                    Kind::I8 => b[0] as i8 as f64,
                    Kind::U8 => b[0] as f64,
                    Kind::I16 => i16::from_le_bytes([b[0], b[1]]) as f64,
                    Kind::U16 => u16::from_le_bytes([b[0], b[1]]) as f64,
                    Kind::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                    Kind::U32 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                    Kind::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                    Kind::F64 => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
                })
            }
        }
    }
}

pub fn read(bytes: &[u8], name: &str) -> Result<Mesh, String> {
    let marker = b"end_header";
    let at = bytes.windows(marker.len()).position(|w| w == marker).ok_or("not a PLY file: no end_header")?;
    let mut body = at + marker.len();
    if bytes.get(body) == Some(&b'\r') {
        body += 1;
    }
    if bytes.get(body) == Some(&b'\n') {
        body += 1;
    }
    let header = String::from_utf8_lossy(&bytes[..at]);
    let mut lines = header.lines();
    if lines.next().map(str::trim) != Some("ply") {
        return Err("not a PLY file".into());
    }
    let mut format = String::new();
    let mut elements: Vec<Element> = Vec::new();
    for line in lines {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            ["format", f, ..] => format = f.to_string(),
            ["element", n, c] => elements.push(Element { name: n.to_string(), count: c.parse().map_err(|_| "bad PLY element count")?, props: Vec::new() }),
            ["property", "list", c, t, n] => {
                let el = elements.last_mut().ok_or("a PLY property has no element")?;
                el.props.push(Prop { name: n.to_string(), kind: Kind::parse(t)?, list: Some(Kind::parse(c)?) });
            }
            ["property", t, n] => {
                let el = elements.last_mut().ok_or("a PLY property has no element")?;
                el.props.push(Prop { name: n.to_string(), kind: Kind::parse(t)?, list: None });
            }
            _ => {}
        }
    }
    let mut source = match format.as_str() {
        "ascii" => Source::Ascii(std::str::from_utf8(&bytes[body..]).map_err(|_| "the ASCII PLY body is not text")?.split_ascii_whitespace()),
        "binary_little_endian" => Source::Binary(bytes, body),
        other => return Err(format!("PLY format {other} is not supported; use ascii or binary_little_endian")),
    };
    let mut mesh = Mesh { name: name.to_string(), ..Mesh::default() };
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let (mut has_normal, mut has_uv) = (false, false);
    for el in &elements {
        if el.count > 100_000_000 {
            return Err("the PLY element count is too large".into());
        }
        for _ in 0..el.count {
            let (mut p, mut n, mut t) = ([0.0f32; 3], [0.0f32; 3], [0.0f32; 2]);
            let mut tri_list: Option<Vec<u32>> = None;
            for prop in &el.props {
                if let Some(count_kind) = prop.list {
                    let c = source.read(count_kind)? as usize;
                    let mut items = Vec::with_capacity(c.min(64));
                    for _ in 0..c {
                        items.push(source.read(prop.kind)? as u32);
                    }
                    if el.name == "face" && (prop.name == "vertex_indices" || prop.name == "vertex_index") {
                        tri_list = Some(items);
                    }
                    continue;
                }
                let x = source.read(prop.kind)? as f32;
                if el.name == "vertex" {
                    match prop.name.as_str() {
                        "x" => p[0] = x,
                        "y" => p[1] = x,
                        "z" => p[2] = x,
                        "nx" => {
                            n[0] = x;
                            has_normal = true;
                        }
                        "ny" => n[1] = x,
                        "nz" => n[2] = x,
                        "s" | "u" | "texture_u" | "texture_s" => {
                            t[0] = x;
                            has_uv = true;
                        }
                        "t" | "v" | "texture_v" | "texture_t" => t[1] = 1.0 - x,
                        _ => {}
                    }
                }
            }
            if el.name == "vertex" {
                mesh.positions.push(p);
                normals.push(n);
                uvs.push(t);
            }
            if let Some(items) = tri_list {
                for k in 1..items.len().saturating_sub(1) {
                    mesh.indices.extend_from_slice(&[items[0], items[k], items[k + 1]]);
                }
            }
        }
    }
    if mesh.indices.is_empty() {
        return Err("the PLY file has no faces".into());
    }
    if has_uv {
        mesh.uvs = uvs;
    }
    if has_normal {
        mesh.normals = normals;
    } else {
        mesh.compute_normals();
    }
    mesh.valid()?;
    Ok(mesh)
}
