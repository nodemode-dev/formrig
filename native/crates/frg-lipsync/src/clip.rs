use std::collections::{BTreeMap, BTreeSet};

use frg_core::{Clip, Document, MorphTrack};

use crate::map::Maps;
use crate::Cue;

const SILENT: &str = "\u{0}sil";

pub struct Options<'a> {
    pub name: String,
    pub fps: f32,
    pub smoothing: f32,
    pub jaw: Option<(f32, &'a [f32])>,
}

pub struct Built {
    pub clip: Clip,
    pub meshes: Vec<usize>,
    pub driven: Vec<String>,
    pub missing: Vec<String>,
}

fn visemes_of(maps: &Maps, value: &str) -> Result<Vec<(String, f32)>, String> {
    if let Some(w) = maps.rhubarb.get(value) {
        return Ok(w.clone());
    }
    let canonical = maps.viseme_name(value);
    if maps.visemes.contains_key(canonical) {
        return Ok(vec![(canonical.to_string(), 1.0)]);
    }
    Err(format!("cue value {value} is neither a mouth shape (A to H, X) nor a viseme in the mappings"))
}

fn overrides(doc: &Document) -> BTreeMap<String, Vec<(usize, String, f32)>> {
    let mut out = BTreeMap::new();
    let Some(list) = doc.ext.get("expressions").and_then(|v| v.as_array()) else { return out };
    for e in list {
        if e.get("kind").and_then(|k| k.as_str()) != Some("viseme") {
            continue;
        }
        let Some(name) = e.get("name").and_then(|n| n.as_str()).map(|n| n.strip_prefix("viseme_").unwrap_or(n)) else { continue };
        let morphs: Vec<(usize, String, f32)> = e
            .get("morphs")
            .and_then(|m| m.as_array())
            .map(|m| {
                m.iter()
                    .filter_map(|x| Some((x.get("mesh")?.as_u64()? as usize, x.get("name")?.as_str()?.to_string(), x.get("weight")?.as_f64()? as f32)))
                    .collect()
            })
            .unwrap_or_default();
        if !morphs.is_empty() {
            out.insert(name.to_string(), morphs);
        }
    }
    out
}

fn normalise(cues: &[Cue]) -> Result<Vec<Cue>, String> {
    let mut sorted: Vec<Cue> = Vec::with_capacity(cues.len());
    for c in cues {
        if !c.start.is_finite() || !c.end.is_finite() || c.start < 0.0 || c.end < c.start {
            return Err(format!("cue {} has a bad time range {} to {}", c.value, c.start, c.end));
        }
        if c.value.is_empty() {
            return Err("a cue has an empty value".into());
        }
        if c.end > c.start {
            sorted.push(c.clone());
        }
    }
    if sorted.is_empty() {
        return Err("there are no cues with a duration".into());
    }
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Cue> = Vec::with_capacity(sorted.len() + 2);
    let mut at = 0.0f32;
    for mut c in sorted {
        if c.end <= at {
            continue;
        }
        if c.start > at + 1e-4 {
            out.push(Cue { start: at, end: c.start, value: SILENT.into() });
        } else {
            c.start = at;
        }
        at = c.end.max(at);
        out.push(c);
    }
    out.push(Cue { start: at, end: f32::INFINITY, value: SILENT.into() });
    Ok(out)
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn build(doc: &Document, cues: &[Cue], o: &Options, maps: &Maps) -> Result<Built, String> {
    let cues = normalise(cues)?;
    let duration = cues[cues.len() - 2].end;
    let over = overrides(doc);
    let mut table: BTreeMap<String, Vec<(String, f32)>> = BTreeMap::new();
    table.insert(SILENT.into(), Vec::new());
    for c in &cues {
        if !table.contains_key(&c.value) {
            table.insert(c.value.clone(), visemes_of(maps, &c.value)?);
        }
    }
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    for (viseme, _) in table.values().flatten() {
        match over.get(viseme) {
            Some(list) => wanted.extend(list.iter().map(|m| m.1.clone())),
            None => wanted.extend(maps.visemes.get(viseme).into_iter().flatten().map(|m| m.0.clone())),
        }
    }
    let mut meshes = Vec::new();
    let mut vectors: Vec<BTreeMap<String, Vec<f32>>> = Vec::new();
    let mut found: BTreeSet<String> = BTreeSet::new();
    let mut jaw_at: Vec<Option<usize>> = Vec::new();
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        let index: BTreeMap<&str, usize> = mesh.morphs.iter().enumerate().map(|(i, m)| (m.name.as_str(), i)).collect();
        if !wanted.iter().any(|n| index.contains_key(n.as_str())) {
            continue;
        }
        let mut per: BTreeMap<String, Vec<f32>> = BTreeMap::new();
        for (value, list) in &table {
            let mut v = vec![0.0f32; mesh.morphs.len()];
            for (viseme, w) in list {
                if let Some(entries) = over.get(viseme) {
                    for (m, name, weight) in entries {
                        if *m == mi {
                            if let Some(&i) = index.get(name.as_str()) {
                                v[i] += w * weight;
                                found.insert(name.clone());
                            }
                        }
                    }
                } else {
                    for (name, aw) in maps.visemes.get(viseme).into_iter().flatten() {
                        if let Some(&i) = index.get(name.as_str()) {
                            v[i] += w * aw;
                            found.insert(name.clone());
                        }
                    }
                }
            }
            for x in &mut v {
                *x = x.clamp(0.0, 1.0);
            }
            per.insert(value.clone(), v);
        }
        meshes.push(mi);
        vectors.push(per);
        jaw_at.push(index.get("jawOpen").copied());
    }
    if meshes.is_empty() {
        return Err("no mesh has the face shapes the mappings drive (ARKit names such as jawOpen); run face.shapes.generate first".into());
    }
    let missing: Vec<String> = wanted.iter().filter(|n| !found.contains(*n)).cloned().collect();
    let fps = o.fps;
    let mut times: Vec<f32> = (0..=(duration * fps + 1e-3).floor() as usize).map(|i| i as f32 / fps).collect();
    if duration - times[times.len() - 1] > 1e-4 {
        times.push(duration);
    }
    let half = o.smoothing * 0.5;
    let mut weights: Vec<Vec<Vec<f32>>> = vec![Vec::with_capacity(times.len()); meshes.len()];
    let mut pointer = 0usize;
    for &t in &times {
        let shifted = t + half;
        while pointer + 1 < cues.len() && shifted >= cues[pointer].end {
            pointer += 1;
        }
        let cue = &cues[pointer];
        let s = if o.smoothing > 0.0 { smoothstep((shifted - cue.start) / o.smoothing) } else { 1.0 };
        let env = o.jaw.map(|(hop, values)| {
            let x = (t / hop).max(0.0);
            let i = (x as usize).min(values.len().saturating_sub(1));
            let j = (i + 1).min(values.len().saturating_sub(1));
            let f = x - x.floor();
            values.get(i).copied().unwrap_or(0.0) * (1.0 - f) + values.get(j).copied().unwrap_or(0.0) * f
        });
        for (k, per) in vectors.iter().enumerate() {
            let cur = &per[&cue.value];
            let mut out = if s < 1.0 {
                let prev = if pointer > 0 { &per[&cues[pointer - 1].value] } else { &per[SILENT] };
                cur.iter().zip(prev).map(|(c, p)| p * (1.0 - s) + c * s).collect()
            } else {
                cur.clone()
            };
            if let (Some(e), Some(j)) = (env, jaw_at[k]) {
                out[j] *= 0.5 + 0.5 * e;
            }
            weights[k].push(out);
        }
    }
    let morphs = meshes.iter().zip(weights).map(|(&mesh, weights)| MorphTrack { mesh, times: times.clone(), weights }).collect();
    let driven = found.into_iter().collect();
    let clip = Clip { name: o.name.clone(), source: "lipsync".into(), fps, duration, tracks: Vec::new(), morphs, ..Clip::default() };
    Ok(Built { clip, meshes, driven, missing })
}
