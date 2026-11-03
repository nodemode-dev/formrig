use frg_core::Document;

use crate::tpose::{bake_with, Bake, Outcome};

pub const DEFAULT_DEGREES: f32 = 45.0;

pub fn bake(doc: &mut Document, degrees: f32, dqs: bool) -> Option<Outcome> {
    bake_with(doc, &Bake { degrees: degrees.clamp(10.0, 80.0), dqs, ..Bake::default() })
}
