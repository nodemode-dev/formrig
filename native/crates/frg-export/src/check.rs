use std::collections::{BTreeMap, HashMap, HashSet};

use frg_core::Document;

use crate::finding::{Finding, Severity};
use crate::profile::{humanoid_core, visemes, Profile, Resolved};
use crate::slots::{joint_position, slot_map};

const SUM_TOLERANCE: f64 = 1e-6;
const QUAT_TOLERANCE: f32 = 1e-4;

#[derive(Default)]
struct Tally {
    count: usize,
    first: Option<String>,
}

impl Tally {
    fn hit(&mut self, mesh: &str, vertex: usize) {
        self.count += 1;
        self.first.get_or_insert_with(|| format!("{mesh} vertex {vertex}"));
    }

    fn where_(&self) -> String {
        self.first.clone().unwrap_or_default()
    }
}

pub fn check(doc: &Document, p: &Profile, o: &Resolved) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Err(e) = doc.validate() {
        out.push(Finding::error("doc.invalid", format!("the document is inconsistent: {e}"), "Re-import the model or undo the last edit."));
        return out;
    }
    skeleton(doc, p, &mut out);
    skin(doc, o, &mut out);
    finite(doc, &mut out);
    rotations(doc, &mut out);
    skinned_nodes(doc, &mut out);
    scale(doc, &mut out);
    names(doc, p, &mut out);
    morphs(doc, p, &mut out);
    humanoid(doc, p, &mut out);
    pose(doc, p, o, &mut out);
    size(doc, p, &mut out);
    materials(doc, &mut out);
    out
}

fn skeleton(doc: &Document, p: &Profile, out: &mut Vec<Finding>) {
    let Some(sk) = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()) else {
        let severity = if p.humanoid == "none" { Severity::Warning } else { Severity::Error };
        out.push(Finding::new("skeleton.missing", severity, "This character has no skeleton.", "Build a rig first from a template and the marker guess, or import a rigged model."));
        return;
    };
    let roots: Vec<usize> = (0..sk.joints.len()).filter(|i| sk.joints[*i].parent.is_none()).collect();
    if roots.is_empty() {
        out.push(Finding::error("skin.root", "The skeleton has no root joint, its parent links form a cycle.", "Detach one joint from its parent in the skeleton editor so it becomes the root."));
        return;
    }
    if roots.len() > 1 {
        let names: Vec<&str> = roots.iter().take(6).map(|i| sk.joints[*i].name.as_str()).collect();
        let severity = if p.single_root { Severity::Error } else { Severity::Warning };
        let mut f = Finding::new("skin.root", severity, format!("The skin has {} root joints ({}), a single skin root is expected.", roots.len(), names.join(", ")), "Move the extra roots under one root joint in the skeleton editor.").counted(roots.len());
        if p.root_joint.is_some() {
            f = f.automatic();
        }
        out.push(f);
    } else if let Some(name) = &p.root_joint {
        if sk.joints[roots[0]].name != *name {
            out.push(Finding::warning("skin.root_name", format!("The root joint is {}, profile {} expects a root joint named {name} at the origin.", sk.joints[roots[0]].name, p.id), "Exporting adds it to the exported copy.").automatic());
        }
    }
}

fn skin(doc: &Document, o: &Resolved, out: &mut Vec<Finding>) {
    let count = doc.skeleton.as_ref().map_or(0, |s| s.joints.len());
    let (mut bad_index, mut bad_sum, mut unweighted, mut over, mut duplicate, mut negative) = (Tally::default(), Tally::default(), Tally::default(), Tally::default(), Tally::default(), Tally::default());
    let mut most = 0usize;
    let mut worst = 0.0f64;
    for mesh in doc.meshes.iter().filter(|m| m.skinned()) {
        for v in 0..mesh.positions.len() {
            let mut used: Vec<u16> = Vec::new();
            let mut total = 0.0f64;
            let (mut out_of_range, mut below) = (false, false);
            for set in &mesh.skin {
                let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) else { continue };
                for k in 0..4 {
                    out_of_range |= j[k] as usize >= count;
                    below |= w[k] < 0.0;
                    total += w[k] as f64;
                    if w[k] > 0.0 {
                        used.push(j[k]);
                    }
                }
            }
            if out_of_range {
                bad_index.hit(&mesh.name, v);
            }
            if below {
                negative.hit(&mesh.name, v);
            }
            if used.is_empty() {
                unweighted.hit(&mesh.name, v);
            } else if (total - 1.0).abs() > SUM_TOLERANCE {
                bad_sum.hit(&mesh.name, v);
                worst = worst.max((total - 1.0).abs());
            }
            most = most.max(used.len());
            if used.len() > o.influences {
                over.hit(&mesh.name, v);
            }
            let unique: HashSet<u16> = used.iter().copied().collect();
            if unique.len() != used.len() {
                duplicate.hit(&mesh.name, v);
            }
        }
    }
    if bad_index.count > 0 {
        out.push(Finding::error("skin.index", format!("{} vertices reference a joint index outside the skeleton ({}).", bad_index.count, bad_index.where_()), "Rebuild the binding with skin.bind.").counted(bad_index.count));
    }
    if negative.count > 0 {
        out.push(Finding::error("skin.negative", format!("{} vertices carry a negative weight ({}).", negative.count, negative.where_()), "Run weights.normalize or repaint the weights.").counted(negative.count));
    }
    if unweighted.count > 0 {
        out.push(Finding::error("skin.unweighted", format!("{} vertices of skinned meshes have no weight ({}).", unweighted.count, unweighted.where_()), "Rebind with skin.bind or paint them with weights.stroke.").counted(unweighted.count));
    }
    if bad_sum.count > 0 {
        out.push(Finding::error("skin.sum", format!("{} vertices have weights that do not sum to 1 within 1e-6, worst {worst:.2e} ({}).", bad_sum.count, bad_sum.where_()), "Normalise the weights in the skin tools; exporting renormalises the exported copy.").counted(bad_sum.count).automatic());
    }
    if duplicate.count > 0 {
        out.push(Finding::error("skin.duplicate", format!("{} vertices list the same joint twice with weight ({}).", duplicate.count, duplicate.where_()), "Exporting merges them in the exported copy.").counted(duplicate.count).automatic());
    }
    if over.count > 0 {
        out.push(Finding::warning("skin.influences", format!("{} vertices use more than {} influences, the most is {most} ({}).", over.count, o.influences, over.where_()), format!("Limit the influences to {} in the skin tools, or export, which keeps the largest and renormalises the exported copy.", o.influences)).counted(over.count).automatic());
    }
}

fn finite(doc: &Document, out: &mut Vec<Finding>) {
    let mut bad: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut add = |what: &'static str, n: usize| {
        if n > 0 {
            *bad.entry(what).or_default() += n;
        }
    };
    let nan3 = |a: &[[f32; 3]]| a.iter().filter(|p| p.iter().any(|x| !x.is_finite())).count();
    for mesh in &doc.meshes {
        add("positions", nan3(&mesh.positions));
        add("normals", nan3(&mesh.normals));
        add("uvs", mesh.uvs.iter().filter(|p| p.iter().any(|x| !x.is_finite())).count());
        for m in &mesh.morphs {
            add("morph deltas", nan3(&m.positions) + nan3(&m.normals));
        }
        for s in &mesh.skin {
            add("weights", s.weights.iter().filter(|w| w.iter().any(|x| !x.is_finite())).count());
        }
        add("morph weights", mesh.morph_weights.iter().filter(|x| !x.is_finite()).count());
    }
    for n in &doc.nodes {
        let bad_node = n.translation.iter().chain(n.rotation.iter()).chain(n.scale.iter()).any(|x| !x.is_finite());
        add("node transforms", usize::from(bad_node));
    }
    if let Some(sk) = &doc.skeleton {
        add("inverse bind matrices", sk.joints.iter().filter(|j| j.inverse_bind.iter().any(|x| !x.is_finite())).count());
    }
    for c in &doc.clips {
        for t in &c.tracks {
            add("clip keys", t.times.iter().filter(|x| !x.is_finite()).count() + t.rotations.iter().filter(|q| q.iter().any(|x| !x.is_finite())).count() + t.translations.iter().filter(|q| q.iter().any(|x| !x.is_finite())).count());
        }
    }
    if !bad.is_empty() {
        let list: Vec<String> = bad.iter().map(|(k, n)| format!("{n} {k}")).collect();
        out.push(Finding::error("nan", format!("Non-finite numbers found: {}.", list.join(", ")), "Fix or delete the affected data; NaN breaks every importer.").counted(bad.values().sum()));
    }
}

fn rotations(doc: &Document, out: &mut Vec<Finding>) {
    let off = doc.nodes.iter().filter(|n| {
        let len = n.rotation.iter().map(|x| x * x).sum::<f32>().sqrt();
        n.rotation.iter().all(|x| x.is_finite()) && (len - 1.0).abs() > QUAT_TOLERANCE
    });
    let nodes = off.count();
    if nodes > 0 {
        out.push(Finding::error("quat.node", format!("{nodes} node rotations are not unit quaternions."), "Exporting normalises them in the exported copy.").counted(nodes).automatic());
    }
    let mut keys = 0usize;
    for c in &doc.clips {
        for t in &c.tracks {
            keys += t.rotations.iter().filter(|q| q.iter().all(|x| x.is_finite()) && (q.iter().map(|x| x * x).sum::<f32>().sqrt() - 1.0).abs() > 1e-3).count();
        }
    }
    if keys > 0 {
        out.push(Finding::warning("quat.clip", format!("{keys} clip rotation keys are not unit quaternions."), "The writers normalise clip keys on export.").counted(keys).automatic());
    }
}

pub(crate) fn has_local_transform(node: &frg_core::Node) -> bool {
    node.translation != [0.0; 3] || node.rotation != [0.0, 0.0, 0.0, 1.0] || node.scale != [1.0; 3]
}

pub(crate) fn skinned_node(doc: &Document, node: &frg_core::Node) -> bool {
    !node.meshes.is_empty() && node.meshes.iter().all(|m| doc.meshes.get(*m).is_some_and(|m| m.skinned()))
}

fn skinned_nodes(doc: &Document, out: &mut Vec<Finding>) {
    let n = doc.nodes.iter().filter(|node| skinned_node(doc, node) && has_local_transform(node)).count();
    if n > 0 {
        out.push(Finding::warning("skin.node_transform", format!("{n} nodes carrying skinned meshes have a local transform, which glTF and the engine's skinning ignore."), "Exporting resets them to identity in the exported copy; the skinned result is unchanged.").counted(n).automatic());
    }
}

fn scale(doc: &Document, out: &mut Vec<Finding>) {
    let Some(sk) = &doc.skeleton else { return };
    let bad: Vec<&str> = sk.joints.iter().filter(|j| doc.nodes.get(j.node).is_some_and(|n| n.scale.iter().any(|x| !x.is_finite() || *x <= 0.0))).map(|j| j.name.as_str()).collect();
    if !bad.is_empty() {
        out.push(Finding::error("scale.joint", format!("{} joints have a zero or negative scale ({}).", bad.len(), bad.iter().take(4).copied().collect::<Vec<_>>().join(", ")), "Bone scale must be positive; apply mirrored scale to the mesh or rebuild the joint.").counted(bad.len()));
    }
}

fn names(doc: &Document, p: &Profile, out: &mut Vec<Finding>) {
    let Some(sk) = doc.skeleton.as_ref().filter(|s| !s.joints.is_empty()) else { return };
    let empty = sk.joints.iter().filter(|j| j.name.trim().is_empty()).count();
    if empty > 0 {
        out.push(Finding::error("names.empty", format!("{empty} joints have an empty name."), "Give each of them a name in the skeleton editor.").counted(empty));
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for j in &sk.joints {
        *seen.entry(j.name.as_str()).or_default() += 1;
    }
    let mut dup: Vec<&str> = seen.iter().filter(|(n, c)| **c > 1 && !n.is_empty()).map(|(n, _)| *n).collect();
    dup.sort_unstable();
    if !dup.is_empty() {
        out.push(Finding::error("names.duplicate", format!("{} joint names are used more than once ({}).", dup.len(), dup.iter().take(4).copied().collect::<Vec<_>>().join(", ")), "Rename one of each pair in the skeleton editor; importers match bones by name.").counted(dup.len()));
    }
    let padded = sk.joints.iter().filter(|j| j.name != j.name.trim()).count();
    if padded > 0 {
        out.push(Finding::warning("names.space", format!("{padded} joint names start or end with a space."), "Trim the spaces in the skeleton editor.").counted(padded));
    }
    if let Some(prefix) = &p.name_prefix {
        let mapped: HashSet<String> = slot_map(doc).into_values().collect();
        let off = sk.joints.iter().filter(|j| mapped.contains(&j.name) && !j.name.starts_with(prefix.as_str())).count();
        if off > 0 {
            let mut f = Finding::error("names.prefix", format!("{off} humanoid joints do not start with {prefix}."), "Rename the joints with the Convert tool, in rename mode.").counted(off);
            if p.rename.is_some() {
                f = f.automatic();
            }
            out.push(f);
        }
        let extra = sk.joints.iter().filter(|j| !mapped.contains(&j.name) && !j.name.starts_with(prefix.as_str())).count();
        if extra > 0 {
            out.push(Finding::info("names.extra", format!("{extra} joints outside the humanoid keep their names (face, spring and helper joints have no {prefix} name).")).counted(extra));
        }
    }
}

fn viseme_key(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    lower.strip_prefix(visemes().source_prefix.as_str()).unwrap_or(&lower).to_string()
}

fn morphs(doc: &Document, p: &Profile, out: &mut Vec<Finding>) {
    let mut dup = 0usize;
    let mut empty = 0usize;
    let mut total = 0usize;
    for mesh in &doc.meshes {
        let mut seen: HashSet<&str> = HashSet::new();
        for m in &mesh.morphs {
            total += 1;
            if m.name.trim().is_empty() {
                empty += 1;
            } else if !seen.insert(m.name.as_str()) {
                dup += 1;
            }
        }
    }
    if dup > 0 {
        out.push(Finding::error("morph.duplicate", format!("{dup} morph names repeat inside a mesh."), "Rename them with morph.rename; importers key shapes by name.").counted(dup));
    }
    if empty > 0 {
        out.push(Finding::warning("morph.empty_name", format!("{empty} morphs have no name."), "Name them with morph.rename.").counted(empty));
    }
    if total > 0 {
        out.push(Finding::info("morph.count", format!("{total} morph targets across {} meshes.", doc.meshes.iter().filter(|m| !m.morphs.is_empty()).count())));
    }
    if p.viseme.is_some() {
        viseme_rules(doc, out);
    }
}

fn viseme_rules(doc: &Document, out: &mut Vec<Finding>) {
    let slots = &visemes().slots;
    let mut best: Option<(usize, usize, Vec<String>)> = None;
    for (mi, mesh) in doc.meshes.iter().enumerate() {
        let keys: HashSet<String> = mesh.morphs.iter().map(|m| viseme_key(&m.name)).collect();
        let missing: Vec<String> = slots.iter().filter(|s| !keys.contains(s.as_str())).cloned().collect();
        let have = slots.len() - missing.len();
        if best.as_ref().is_none_or(|b| have > b.0) {
            best = Some((have, mi, missing));
        }
    }
    let Some((have, mi, missing)) = best else {
        out.push(Finding::warning("morph.visemes", "No mesh has morph targets, so the 15 VRChat visemes are missing.", "Generate the face shapes with the all shapes set in the Shapes tab."));
        return;
    };
    if have < slots.len() {
        out.push(Finding::warning("morph.visemes", format!("Mesh {} has {have} of 15 viseme shapes, missing {}.", doc.meshes[mi].name, missing.join(", ")), "Generate the face shapes with the all shapes set in the Shapes tab, or name your shapes with the VRChat codes.").counted(slots.len() - have));
        return;
    }
    let mesh = &doc.meshes[mi];
    let pending = mesh.morphs.iter().filter(|m| slots.iter().any(|s| *s == viseme_key(&m.name)) && !slots.contains(&m.name)).count();
    if pending > 0 {
        out.push(Finding::info("morph.visemes_rename", format!("{pending} viseme shapes on {} are renamed to the VRChat codes on export.", mesh.name)).counted(pending).automatic());
    }
    let flat: Vec<&str> = mesh
        .morphs
        .iter()
        .filter(|m| slots.iter().any(|s| *s == viseme_key(&m.name)) && m.positions.iter().all(|d| d.iter().all(|x| x.abs() < 1e-9)))
        .map(|m| m.name.as_str())
        .collect();
    if !flat.is_empty() {
        out.push(Finding::warning("morph.visemes_empty", format!("Viseme shapes without any movement are deleted by Unity on import: {}.", flat.join(", ")), "Move at least one vertex a tiny amount in each, as VRChat advises for sil.").counted(flat.len()));
    }
}

fn humanoid(doc: &Document, p: &Profile, out: &mut Vec<Finding>) {
    if p.humanoid == "none" || doc.skeleton.as_ref().is_none_or(|s| s.joints.is_empty()) {
        return;
    }
    let map = slot_map(doc);
    let missing: Vec<&str> = humanoid_core().iter().filter(|s| !map.contains_key(s.as_str())).map(String::as_str).collect();
    if !missing.is_empty() {
        let severity = if p.humanoid == "required" { Severity::Error } else { Severity::Warning };
        out.push(Finding::new("humanoid.required", severity, format!("{} of the 15 required humanoid bones have no joint: {}.", missing.len(), missing.join(", ")), "Map the joints to humanoid bones in the VRM details, or rename them with the Convert tool.").detailed(format!("Missing: {}.", missing.join(", "))).counted(missing.len()));
    } else {
        out.push(Finding::info("humanoid.ok", format!("All 15 required humanoid bones are present ({} humanoid joints mapped).", map.len())));
    }
    if p.check_eyes {
        let gone: Vec<&str> = ["leftEye", "rightEye"].into_iter().filter(|s| !map.contains_key(*s)).collect();
        if !gone.is_empty() {
            out.push(Finding::warning("humanoid.eyes", format!("No eye bones for {}; VRChat Eye Look needs them.", gone.join(" and ")), "Build the face rig in the Face tab or add eye joints.").counted(gone.len()));
        }
    }
    if p.check_jaw && !map.contains_key("jaw") {
        out.push(Finding::warning("humanoid.jaw", "No jaw bone; VRChat advises a jaw bone in the Humanoid rig.", "Build the face rig in the Face tab or add a jaw joint."));
    }
}

fn pose(doc: &Document, p: &Profile, o: &Resolved, out: &mut Vec<Finding>) {
    if p.pose.is_none() && p.facing.is_none() && o.pose != "t" && o.pose != "a" {
        return;
    }
    let map = slot_map(doc);
    let world = doc.world_matrices();
    let at = |slot: &str| map.get(slot).and_then(|n| joint_position(doc, &world, n));
    let want_t = match o.pose.as_str() {
        "t" => true,
        "a" | "keep" => false,
        _ => o.t_pose.unwrap_or(true),
    };
    if let Some((pitch, legs)) = crate::pose::quad_state(doc) {
        let off: Vec<String> = legs.iter().filter(|(_, t)| *t > 3.0).map(|(n, t)| format!("{n} {t:.0}")).collect();
        if (o.pose == "t" || o.pose == "a" || p.pose.as_deref() == Some("t")) && (pitch.abs() > 2.0 || !off.is_empty()) {
            let state = format!("The spine is {:.0} degrees off level and the legs off vertical are: {}.", pitch.abs(), if off.is_empty() { "none".to_string() } else { off.join(", ") });
            let option = match o.pose.as_str() {
                "t" => "T pose",
                "a" => "A pose",
                "keep" => "Keep pose",
                _ => "Automatic",
            };
            let fix = if want_t || o.pose == "a" {
                "Export bakes the quadruped reference pose (level spine, vertical legs, soles kept at their height) into the copy it writes; choose the Keep pose option to leave the current rest pose."
            } else {
                "The rest pose is written as it is; choose the T pose option to bake the quadruped reference pose."
            };
            let finding = Finding::warning("pose.t", format!("{state} {} recommends the reference pose for a quadruped.", p.label), fix).detailed(format!("Pose option in effect: {option}."));
            out.push(if want_t || o.pose == "a" { finding.automatic() } else { finding });
        }
        return;
    }
    if o.pose == "a" {
        for side in ["left", "right"] {
            if let (Some(a), Some(h)) = (at(&format!("{side}UpperArm")), at(&format!("{side}Hand"))) {
                let d = h - a;
                if d.length() > 1e-6 {
                    let now = (d.y.abs() / d.length()).asin().to_degrees();
                    if (now - o.a_degrees).abs() > 3.0 {
                        out.push(Finding::info("pose.a", format!("The {side} arm is {now:.0} degrees off horizontal; the A pose option lowers the upper arms to {:.0} degrees below horizontal in the copy export writes.", o.a_degrees)).detailed("Pose option in effect: A pose.").automatic());
                    }
                    break;
                }
            }
        }
    } else if p.pose.as_deref() == Some("t") || o.pose == "t" {
        for side in ["left", "right"] {
            if let (Some(a), Some(h)) = (at(&format!("{side}UpperArm")), at(&format!("{side}Hand"))) {
                let d = h - a;
                if d.length() > 1e-6 && d.y.abs() > 0.35 * d.length() {
                    let fix = if want_t {
                        "Export bakes a T pose into the copy it writes; choose the Keep pose option to leave the current rest pose."
                    } else if o.pose == "keep" {
                        "The Keep pose option writes the rest pose as it is; choose the T pose option to bake one."
                    } else {
                        "The T pose option is off, so the rest pose is written as it is; turn it on to bake a T pose."
                    };
                    let option = match o.pose.as_str() {
                        "t" => "T pose",
                        "keep" => "Keep pose",
                        _ => "Automatic",
                    };
                    let finding = Finding::warning("pose.t", format!("The {side} arm is not horizontal ({:.0} degrees off); {} recommends a T pose.", (d.y.abs() / d.length()).asin().to_degrees(), p.label), fix).detailed(format!("Pose option in effect: {option}."));
                    out.push(if want_t { finding.automatic() } else { finding });
                    break;
                }
            }
        }
    }
    if let (Some(facing), Some(l), Some(r)) = (p.facing.as_deref(), at("leftUpperArm"), at("rightUpperArm")) {
        let faces_plus_z = l.x > r.x;
        if (facing == "+z") != faces_plus_z {
            out.push(Finding::warning("pose.facing", format!("The character faces {} (left arm on {}X); profile {} expects {facing}.", if faces_plus_z { "+Z" } else { "-Z" }, if l.x > r.x { "+" } else { "-" }, p.id), "Rotate the rig half a turn about Y."));
        }
    }
}

fn size(doc: &Document, p: &Profile, out: &mut Vec<Finding>) {
    let Some(b) = doc.bounds() else { return };
    let height = (b.max[1] - b.min[1]) as f64;
    let [lo, hi] = p.height_m.unwrap_or([0.1, 20.0]);
    if height < lo || height > hi {
        out.push(Finding::warning("size.range", format!("The model is {height:.3} m tall; profile {} expects {lo} to {hi} m.", p.id), "Check the scale; export converts units only between m and cm."));
    }
}

fn materials(doc: &Document, out: &mut Vec<Finding>) {
    if !doc.materials.is_empty() {
        let textured = doc.materials.iter().filter(|m| m.base_tex.is_some() || m.normal_tex.is_some() || m.emissive_tex.is_some()).count();
        let extra = doc.materials.iter().filter(|m| m.occlusion_tex.is_some() || m.metal_rough_tex.is_some()).count();
        let noun = |n: usize| if n == 1 { "material" } else { "materials" };
        let mut text = format!("{} {} in the file; {textured} with base colour, normal or emissive images.", doc.materials.len(), noun(doc.materials.len()));
        if extra > 0 {
            text.push_str(&format!(" Occlusion and metallic-roughness images of {extra} {} stay in GLB and VRM and are left out of FBX.", noun(extra)));
        }
        out.push(Finding::info("materials.base_colour", text));
    }
    let bare = doc.meshes.iter().filter(|m| !m.positions.is_empty() && m.uvs.is_empty()).count();
    if bare > 0 {
        out.push(Finding::info("materials.uvs", format!("{bare} meshes have no UV coordinates, so textures cannot be applied after import.")).counted(bare));
    }
}
