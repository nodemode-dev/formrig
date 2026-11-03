use frg_core::Document;

use crate::slots::{joint_position, slot_map};

pub const LIMIT: f32 = 0.35;
const SIDES: [&str; 2] = ["left", "right"];

pub fn arm_degrees(doc: &Document) -> Vec<(String, f32)> {
    let map = slot_map(doc);
    let world = doc.world_matrices();
    let at = |slot: String| map.get(&slot).and_then(|n| joint_position(doc, &world, n));
    let mut out = Vec::new();
    for side in SIDES {
        if let (Some(a), Some(h)) = (at(format!("{side}UpperArm")), at(format!("{side}Hand"))) {
            let d = h - a;
            if d.length() > 1e-6 {
                out.push((side.to_string(), (d.y.abs() / d.length()).clamp(0.0, 1.0).asin().to_degrees()));
            }
        }
    }
    out
}

pub fn needs_bake(doc: &Document) -> bool {
    let limit = LIMIT.asin().to_degrees();
    arm_degrees(doc).iter().any(|(_, d)| *d > limit)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Repose,
    Reorient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axilla {
    Off,
    Smooth,
    Ddm,
    Helper,
    Fit,
    Auto,
}

impl Axilla {
    pub fn name(self) -> &'static str {
        match self {
            Axilla::Off => "off",
            Axilla::Fit => "fit",
            Axilla::Smooth => "smooth",
            Axilla::Ddm => "ddm",
            Axilla::Helper => "helper",
            Axilla::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bake {
    pub degrees: f32,
    pub dqs: bool,
    pub mode: Mode,
    pub axilla: Axilla,
    pub iterations: usize,
}

impl Default for Bake {
    fn default() -> Self {
        Bake { degrees: 0.0, dqs: true, mode: Mode::Repose, axilla: Axilla::Auto, iterations: 0 }
    }
}

#[derive(Debug, Clone)]
pub struct SideReport {
    pub side: String,
    pub vertices: usize,
    pub radius: f32,
    pub volume_before: f32,
    pub volume_after: f32,
    pub edge_before: [f32; 4],
    pub edge_after: [f32; 4],
    pub flips_before: usize,
    pub flips_after: usize,
}

#[derive(Debug, Clone)]
pub struct QuadReport {
    pub spine_before: f32,
    pub spine_after: f32,
    pub legs: Vec<(String, f32, f32)>,
    pub flagged: Vec<String>,
    pub sole_shift: f32,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub note: String,
    pub before: Vec<(String, f32)>,
    pub after: Vec<(String, f32)>,
    pub moved: usize,
    pub max_edge_stretch: f32,
    pub armpit_ratio: f32,
    pub mode: Mode,
    pub axilla_mode: Axilla,
    pub axilla_vertices: usize,
    pub axilla_iterations: usize,
    pub sides: Vec<SideReport>,
    pub quad: Option<QuadReport>,
    pub bind_error: f32,
    pub tried: Vec<(String, f32)>,
}

pub fn needs_bake_to(doc: &Document, degrees: f32) -> bool {
    if degrees <= 0.0 {
        return needs_bake(doc);
    }
    arm_degrees(doc).iter().any(|(_, d)| (*d - degrees).abs() > 3.0)
}

pub fn bake(doc: &mut Document) -> Option<String> {
    bake_with(doc, &Bake::default()).map(|o| o.note)
}

pub fn bake_with(doc: &mut Document, opts: &Bake) -> Option<Outcome> {
    crate::pose::run(doc, opts)
}
