mod checks;
mod data;
mod grade;
mod parts;
mod pose;
mod roles;
mod rom;

use std::time::Instant;

use frg_core::Document;
use glam::Vec3;
use serde_json::{json, Value};

use data::{Comp, Frame, MeshData, Rig};
use grade::{hi, lo, worse};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Warn => "warn",
            Status::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Worst {
    pub mesh: usize,
    pub vertex: usize,
    pub joint: Option<usize>,
    pub joint_name: Option<String>,
    pub value: f32,
    pub pose: Option<String>,
}

impl Worst {
    pub(crate) fn at(rig: &Rig, md: &MeshData, v: usize, value: f32, joint: Option<usize>) -> Worst {
        let j = joint.or_else(|| Some(md.dom[v] as usize)).filter(|j| *j < rig.len());
        Worst { mesh: md.index, vertex: v, joint: j, joint_name: j.map(|j| rig.names[j].clone()), value, pose: None }
    }

    fn json(&self) -> Value {
        let mut o = json!({"mesh": self.mesh, "vertex": self.vertex, "value": self.value});
        if let Some(j) = self.joint {
            o["joint"] = json!(j);
            o["joint_name"] = json!(self.joint_name);
        }
        if let Some(p) = &self.pose {
            o["pose"] = json!(p);
        }
        o
    }
}

#[derive(Debug, Clone)]
pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub value: f64,
    pub score: Option<f32>,
    pub detail: String,
    pub worst: Vec<Worst>,
    pub metrics: Value,
}

impl Section {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(id: &'static str, title: &'static str, status: Status, value: f64, score: Option<f32>, detail: String, worst: Vec<Worst>, metrics: Value) -> Section {
        Section { id, title, status, value, score, detail, worst, metrics }
    }
}

pub struct Options {
    pub rom: bool,
    pub targets: Vec<(String, usize)>,
}

pub struct Report {
    pub score: f32,
    pub sections: Vec<Section>,
    pub poses: usize,
    pub seconds: f32,
}

impl Report {
    pub fn json(&self) -> Value {
        let sections: Vec<Value> = self
            .sections
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "title": s.title,
                    "status": s.status.as_str(),
                    "value": s.value,
                    "score": s.score,
                    "detail": s.detail,
                    "worst": s.worst.iter().map(Worst::json).collect::<Vec<Value>>(),
                    "metrics": s.metrics,
                })
            })
            .collect();
        json!({"score": (self.score * 10.0).round() / 10.0, "sections": sections, "poses": self.poses, "seconds": self.seconds})
    }
}

pub(crate) struct Ctx<'a> {
    pub rig: &'a Rig,
    pub frame: Option<&'a Frame>,
    pub data: &'a [MeshData<'a>],
    pub comps: &'a [Comp],
    pub rest: &'a [Vec<Vec3>],
    pub h: f32,
    pub statics: usize,
}

pub fn default_targets() -> Vec<(String, usize)> {
    vec![("unity".into(), 4), ("unreal".into(), 8)]
}

pub fn report(doc: &Document, opts: &Options) -> Result<Report, String> {
    let started = Instant::now();
    let rig = Rig::new(doc).ok_or("the model has no skeleton")?;
    let (data, comps, statics) = data::gather(doc, rig.len());
    if data.is_empty() {
        return Err("no mesh carries skin weights".into());
    }
    let identity = rig.pose(&[]);
    let rest: Vec<Vec<Vec3>> = data.iter().map(|md| data::lbs(md, &identity)).collect();
    let (mut lo_y, mut hi_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for r in &rest {
        for p in r {
            lo_y = lo_y.min(p.y);
            hi_y = hi_y.max(p.y);
        }
    }
    let h = (hi_y - lo_y).max(1e-3);
    let frame = data::frame(&rig);
    let ctx = Ctx { rig: &rig, frame: frame.as_ref(), data: &data, comps: &comps, rest: &rest, h, statics };
    let poses = frame.as_ref().map(|f| pose::build(&rig, f, opts.rom)).unwrap_or_default();
    let motion = rom::run(&rig, &data, &comps, &rest, h, &poses);
    let pen = parts::cloth(&ctx, &poses);
    let sections = vec![
        checks::binding(&ctx),
        checks::bleed(&ctx),
        rom_section(&motion.rows),
        checks::symmetry(&ctx),
        checks::caps(&ctx, &opts.targets),
        parts::parts(&ctx, &motion.comp_max, &pen),
    ];
    let (mut num, mut den) = (0.0f32, 0.0f32);
    for s in &sections {
        if let (Some(score), Some((_, w))) = (s.score, grade::WEIGHTS.iter().find(|w| w.0 == s.id)) {
            num += score * w;
            den += w;
        }
    }
    let score = if den > 0.0 { num / den } else { 0.0 };
    Ok(Report { score, sections, poses: poses.len(), seconds: started.elapsed().as_secs_f32() })
}

fn rom_section(rows: &[rom::Row]) -> Section {
    if rows.is_empty() {
        return Section::new("rom", "Range of motion", Status::Pass, 0.0, None, "Not scored: no left and right limbs found by name, so no poses could be built.".into(), Vec::new(), json!({"applicable": false}));
    }
    let vol_dev = rows.iter().filter_map(|r| r.vol).map(|v| (1.0 - v).abs()).fold(0.0f32, f32::max);
    let stretch = rows.iter().map(|r| r.stretch).fold(1.0f32, f32::max);
    let ring = rows.iter().filter_map(|r| r.ring).fold(f32::INFINITY, f32::min);
    let (s_vol, c_vol) = lo(vol_dev, grade::VOLUME_DEV);
    let (s_str, c_str) = lo(stretch, grade::STRETCH);
    let (s_ring, c_ring) = if ring.is_finite() { hi(ring, grade::RING) } else { (Status::Pass, 100.0) };
    let status = worse(worse(s_vol, s_str), s_ring);
    let score = c_vol.min(c_str).min(c_ring);
    let mut ranked: Vec<&rom::Row> = rows.iter().collect();
    ranked.sort_by(|a, b| b.stretch.total_cmp(&a.stretch));
    let worst: Vec<Worst> = ranked.iter().filter_map(|r| r.worst.clone()).take(10).collect();
    let groups: Vec<Value> = rows
        .iter()
        .map(|r| json!({"pose": r.pose, "group": r.group, "side": r.side, "volume_ratio": r.vol, "stretch": r.stretch, "ring_ratio": r.ring}))
        .collect();
    let detail = format!(
        "{} poses by linear blend skinning. Largest volume change {:.0} percent, edge stretch at the 99.9th percentile up to {:.2}x, smallest forearm or upper arm twist ring {}.",
        rows.len(),
        vol_dev * 100.0,
        stretch,
        if ring.is_finite() { format!("{:.2} of rest", ring) } else { "not measured".into() }
    );
    Section::new(
        "rom",
        "Range of motion",
        status,
        stretch as f64,
        Some(score),
        detail,
        worst,
        json!({"applicable": true, "volume_deviation": vol_dev, "stretch": stretch, "ring": if ring.is_finite() { json!(ring) } else { Value::Null }, "status": {"volume": s_vol.as_str(), "stretch": s_str.as_str(), "ring": s_ring.as_str()}, "poses": groups}),
    )
}
