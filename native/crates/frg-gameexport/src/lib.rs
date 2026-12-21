mod check;
mod source;
mod textures;

use form3d_export::{Character, GameMap, GameTable, GlbOptions, Palette};
use frg_core::Document;
use frg_motion::NameMap;
use serde_json::{json, Value};

const REQUIRED: [&str; 15] = [
    "Hips",
    "Spine",
    "Head",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub clips: Vec<usize>,
    pub fps: f32,
    pub morphs: bool,
    pub morph_epsilon: f32,
    pub keep_pose: bool,
    pub textures: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { clips: Vec::new(), fps: 30.0, morphs: true, morph_epsilon: 1e-6, keep_pose: false, textures: true }
    }
}

pub struct Built {
    pub bytes: Vec<u8>,
    pub report: Value,
}

fn complete(map: &mut NameMap, c: &Character) -> Vec<String> {
    let mut filled = Vec::new();
    for base in ["mhr", "mpfb"] {
        let Some(known) = NameMap::builtin(base) else { continue };
        for (slot, names) in &known.slots {
            if map.get(slot).is_none() && names.iter().all(|n| c.joint(n).is_some()) {
                map.slots.push((slot.clone(), names.clone()));
                filled.push(format!("{slot} ({base})"));
            }
        }
    }
    filled
}

pub fn build(doc: &Document, o: &Options) -> Result<Built, String> {
    if !(1.0..=240.0).contains(&o.fps) {
        return Err("fps must be from 1 to 240".into());
    }
    if !(0.0..=0.01).contains(&o.morph_epsilon) {
        return Err("morph_epsilon must be from 0 to 0.01 metres".into());
    }
    let src = source::character(doc, o.keep_pose)?;
    let mut map = frg_motionlib::name_map(doc)?;
    let filled = complete(&mut map, &src.character);
    let table = GameTable::builtin();
    let gm = GameMap::new(&src.character, &map, &table)?;
    let clips = source::clips(doc, &src, &o.clips, o.fps)?;
    let glb = GlbOptions { palette: Palette::Reduced, morph_epsilon: o.morph_epsilon, morphs: o.morphs };
    let bytes = form3d_export::game(&src.character, &map, &table, &clips, &glb)?;
    let mut warnings: Vec<String> = Vec::new();
    let carried = if o.textures {
        let c = textures::attach(&bytes, doc)?;
        warnings.extend(c.skipped.iter().map(|s| format!("texture left out, {s}")));
        c
    } else {
        textures::Carried { bytes, images: 0, skipped: Vec::new() }
    };
    let facts = check::facts(&carried.bytes)?;

    let kept: Vec<Value> = gm.kept.iter().map(|(j, name)| json!({"game": name, "source": src.character.joints[*j].name})).collect();
    let missing: Vec<&str> = table.joints.iter().map(|g| g.name.as_str()).filter(|n| !gm.kept.iter().any(|(_, k)| k == n)).collect();
    let missing_required: Vec<&str> = REQUIRED.iter().copied().filter(|n| !gm.kept.iter().any(|(_, k)| k == n)).collect();
    if !missing_required.is_empty() {
        warnings.push(format!("the humanoid avatars of Unity and Unreal need {}; the character has no joint for them; map its chains with anim.retarget.chain.set", missing_required.join(", ")));
    }
    if !src.skipped.is_empty() {
        warnings.push(format!("meshes without a skin were left out: {}", src.skipped.join(", ")));
    }
    let mut parts = Vec::new();
    for (i, f) in facts.parts.iter().enumerate() {
        let before = src.character.parts.get(i).map_or(0, |p| p.mesh.influences());
        let mut p = f.clone();
        p["influences_before"] = json!(before);
        let stored = f["morph_deltas_stored"].as_u64().unwrap_or(0);
        let dense = f["morph_deltas_dense"].as_u64().unwrap_or(0);
        p["morph_sparse_fraction"] = json!(if dense > 0 { stored as f64 / dense as f64 } else { 0.0 });
        let worst = f["influences_after"].as_u64().unwrap_or(0);
        if worst > 4 || f["joints_out_of_range"].as_u64().unwrap_or(0) > 0 {
            warnings.push(format!("{}: the written skin is not a valid four-influence skin", f["name"].as_str().unwrap_or("")));
        }
        parts.push(p);
    }
    let seconds = |i: usize| clips.get(i).and_then(|c| c.times.last().copied()).unwrap_or(0.0);
    let clip_rows: Vec<Value> = clips.iter().enumerate().map(|(i, c)| json!({"name": c.name, "frames": c.times.len(), "seconds": seconds(i), "fps": o.fps})).collect();
    let report = json!({
        "convention": table.convention,
        "bytes": carried.bytes.len(),
        "units": {"source": doc.units.name, "metres_per_unit": src.scale},
        "skeleton": {
            "source_joints": src.character.joints.len(),
            "game_joints": facts.joints,
            "written_names": facts.joint_names,
            "merged_joints": src.character.joints.len().saturating_sub(gm.kept.len()),
            "kept": kept,
            "slots_from_builtin_names": filled,
            "not_in_character": missing,
            "required_missing": missing_required,
            "humanoid_complete": missing_required.is_empty(),
        },
        "parts": parts,
        "clips": clip_rows,
        "animations": facts.animations,
        "materials": facts.materials,
        "images": carried.images.max(facts.images),
        "pose": if o.keep_pose && src.character.pose.is_some() { "current" } else { "bind" },
        "morphs": o.morphs,
        "morph_epsilon_m": o.morph_epsilon,
        "warnings": warnings,
    });
    Ok(Built { bytes: carried.bytes, report })
}
