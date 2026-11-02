use frg_core::Document;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KEY: &str = "control";

fn identity_q() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn one() -> u32 {
    1
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Attr {
    pub name: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    #[serde(default)]
    pub toggle: bool,
    #[serde(default)]
    pub pose: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Anchor {
    pub p: [f32; 3],
    pub pos: [f32; 3],
    pub rot: [f32; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Control {
    pub name: String,
    pub kind: String,
    pub shape: String,
    pub color: String,
    pub side: String,
    pub layer: String,
    pub limb: String,
    #[serde(default)]
    pub joint: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub of: u32,
    pub size: f32,
    pub gizmo: String,
    pub space: String,
    pub default_space: String,
    #[serde(default)]
    pub spaces: Vec<String>,
    #[serde(default)]
    pub t: [f32; 3],
    #[serde(default = "identity_q")]
    pub r: [f32; 4],
    #[serde(default)]
    pub attrs: Vec<Attr>,
    #[serde(default)]
    pub anchor: Option<Anchor>,
    #[serde(default)]
    pub before_pin: Option<String>,
}

impl Control {
    pub fn attr(&self, name: &str) -> Option<f32> {
        self.attrs.iter().find(|a| a.name == name).map(|a| a.value)
    }

    pub fn is_fk(&self) -> bool {
        matches!(self.kind.as_str(), "fk" | "neck" | "head" | "finger" | "toes" | "chain")
    }

    pub fn is_placed(&self) -> bool {
        matches!(self.kind.as_str(), "root" | "hips" | "chest" | "ik" | "pole")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FingerRec {
    pub name: String,
    pub joints: Vec<String>,
    pub thumb: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LimbRec {
    pub id: String,
    pub kind: String,
    pub side: String,
    pub name: String,
    pub joints: Vec<String>,
    #[serde(default)]
    pub fingers: Vec<FingerRec>,
    #[serde(default)]
    pub toes: Option<String>,
    #[serde(default)]
    pub tip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Options {
    #[serde(default = "yes")]
    pub fingers: bool,
    #[serde(default = "yes")]
    pub finger_controls: bool,
    #[serde(default = "yes")]
    pub ik: bool,
    #[serde(default)]
    pub spine: String,
}

impl Default for Options {
    fn default() -> Self {
        Options { fingers: true, finger_controls: true, ik: true, spine: "spline".into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Rig {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub limbs: Vec<LimbRec>,
    #[serde(default)]
    pub controls: Vec<Control>,
}

impl Rig {
    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.name == name)
    }

    pub fn control_mut(&mut self, name: &str) -> Option<&mut Control> {
        self.controls.iter_mut().find(|c| c.name == name)
    }

    pub fn limb(&self, id: &str) -> Option<&LimbRec> {
        self.limbs.iter().find(|l| l.id == id)
    }

    pub fn of_limb<'a>(&'a self, id: &'a str, kind: &'a str) -> impl Iterator<Item = &'a Control> + 'a {
        self.controls.iter().filter(move |c| c.limb == id && c.kind == kind)
    }

    pub fn layer_visible(&self, name: &str) -> bool {
        self.layers.iter().find(|l| l.name == name).is_none_or(|l| l.visible)
    }
}

pub fn load(doc: &Document) -> Option<Rig> {
    let v = doc.ext.get(KEY)?;
    serde_json::from_value(v.clone()).ok()
}

pub fn store(doc: &mut Document, rig: &Rig) {
    if let Ok(v) = serde_json::to_value(rig) {
        doc.ext.insert(KEY.to_string(), v);
    }
}

pub fn clear(doc: &mut Document) -> bool {
    doc.ext.remove(KEY).is_some()
}

pub fn value_of(rig: &Rig) -> Value {
    serde_json::to_value(rig).unwrap_or(Value::Null)
}
