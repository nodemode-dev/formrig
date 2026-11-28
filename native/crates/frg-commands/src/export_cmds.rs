use frg_export::{Profile, Resolved};
use serde_json::{json, Value};

use crate::{args, no_args, Command, CommandError, Group, Session, DESTROY, READ};

fn profile_ids() -> Vec<Value> {
    frg_export::list().iter().map(|p| json!(p.id)).collect()
}

fn options_schema() -> Value {
    json!({
        "type": "object",
        "description": "format (glb or fbx for blender), influences (one of the profile's allowed caps), axis (y_up or z_up) and unit (m or cm) where the profile leaves them free, forward, embed_anim, t_pose (bake a T pose into the exported copy: default on for the profiles that want one, such as Unity, Godot, VRChat and VRM; arms are brought horizontal with skin weights and shapes carried along), force (write even when error findings remain).",
        "properties": {
            "format": {"type": "string"},
            "influences": {"type": "integer"},
            "axis": {"type": "string", "enum": ["y_up", "z_up"]},
            "unit": {"type": "string", "enum": ["m", "cm"]},
            "forward": {"type": "string"},
            "embed_anim": {"type": "boolean"},
            "textures": {"type": "string", "enum": ["copy", "embed", "none"], "description": "FBX only. copy (default) writes base colour, normal and emissive images beside the file in NAME.textures with relative paths; embed stores them in the FBX; none leaves them out."},
            "t_pose": {"type": "boolean"},
            "pose": {"type": "string", "enum": ["auto", "t", "a", "keep"], "description": "auto follows t_pose and the profile; t brings the arms horizontal; a lowers the upper arms to a_degrees below horizontal; keep writes the pose as it is."},
            "a_degrees": {"type": "number", "description": "Arm angle below horizontal for pose a (10 to 80, default 45)."},
            "skin_bake": {"type": "string", "enum": ["dqs", "linear"], "description": "How a baked pose moves the mesh: dqs (default) blends dual quaternions and avoids the armpit pinch, linear is the older linear blend."},
            "bake_mode": {"type": "string", "enum": ["repose", "reorient"], "description": "repose (default) moves the mesh into the pose. reorient leaves every vertex where it is, turns the joints to the pose and recomputes their inverse bind matrices so the bind matrices stay what they were; the mesh then keeps its current arm or leg pose."},
            "axilla": {"type": "string", "enum": ["auto", "smooth", "fit", "ddm", "helper", "off"], "description": "repose only, armpit repair on the exported copy: off keeps the dual quaternion result, smooth smooths skin weights inside the armpit region (border kept, at most 4 influences), fit chooses those weights so that the skinned result keeps the edge lengths and the volume of the region,ddm blends the engine's Direct Delta Mush evaluation into the armpit region through a mask, helper adds a shoulder volume helper joint (bisector, half the swing) and bakes it. auto (default) tries all four and keeps the one with the best volume and edge figures. The posed vertices are never relaxed."},
            "force": {"type": "boolean"}
        },
        "additionalProperties": false
    })
}

fn check_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "profile": {"type": "string", "enum": profile_ids(), "description": "Profile id from export.profiles."},
            "options": options_schema()
        },
        "required": ["profile"],
        "additionalProperties": false
    })
}

fn run_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "profile": {"type": "string", "enum": profile_ids(), "description": "Profile id from export.profiles."},
            "path": {"type": "string", "description": "Absolute path to write; the extension must match the profile's format (fbx, glb or vrm). Ignored for usd, which answers with its backend route."},
            "options": options_schema(),
            "overwrite": args::overwrite_schema()
        },
        "required": ["profile", "path"],
        "additionalProperties": false
    })
}

fn lookup(a: &Value) -> Result<&'static Profile, CommandError> {
    let id = args::string(a, "profile")?;
    frg_export::find(id).ok_or_else(|| CommandError::new("unknown_profile", format!("no export profile named {id}; see export.profiles")))
}

fn resolve(p: &Profile, a: &Value) -> Result<Resolved, CommandError> {
    let options = a.get("options").cloned().unwrap_or_else(|| json!({}));
    Resolved::from_options(p, &options).map_err(|m| CommandError::new("bad_args", m))
}

fn pending(p: &Profile, o: &Resolved) -> Option<String> {
    let known = ["glb", "fbx", "vrm", "usd"].contains(&o.format.as_str());
    let vrm_ok = o.format != "vrm" || matches!(p.vrm_version.as_deref(), Some("0" | "1"));
    let rename_ok = p.rename.as_deref().is_none_or(|t| ["ue5", "mixamo", "unity", "vrm"].contains(&t));
    if !known || !vrm_ok || !rename_ok {
        return Some(format!("no writer for {} with rename {}", o.format, p.rename.as_deref().unwrap_or("none")));
    }
    None
}

fn pose_target(p: &Profile, o: &Resolved, a: &Value) -> Result<Option<f32>, CommandError> {
    let mode = a.pointer("/options/pose").and_then(Value::as_str).unwrap_or("auto");
    if let Some(b) = a.pointer("/options/skin_bake").filter(|v| !v.is_null()) {
        if !matches!(b.as_str(), Some("dqs" | "linear")) {
            return Err(CommandError::new("bad_args", "skin_bake must be dqs or linear"));
        }
    }
    let degrees = match a.pointer("/options/a_degrees").filter(|v| !v.is_null()) {
        None => frg_export::apose::DEFAULT_DEGREES,
        Some(v) => v.as_f64().ok_or_else(|| CommandError::new("bad_args", "a_degrees must be a number between 10 and 80"))? as f32,
    };
    if !(10.0..=80.0).contains(&degrees) {
        return Err(CommandError::new("bad_args", "a_degrees must be between 10 and 80"));
    }
    match mode {
        "t" => Ok(Some(0.0)),
        "a" => Ok(Some(degrees)),
        "keep" => Ok(None),
        "auto" => Ok(o.t_pose.unwrap_or(p.pose.as_deref() == Some("t")).then_some(0.0)),
        other => Err(CommandError::new("bad_args", format!("pose must be auto, t, a or keep, not {other}"))),
    }
}

fn profiles(_: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let list: Vec<Value> = frg_export::list()
        .iter()
        .map(|p| {
            let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
            let o = Resolved::from_options(p, &json!({})).ok();
            let reason = o.as_ref().and_then(|o| pending(p, o));
            v["available"] = json!(reason.is_none());
            v["a_pose"] = json!(p.humanoid != "none");
            if let Some(r) = reason {
                v["not_available"] = json!(r);
            }
            v
        })
        .collect();
    Ok(json!({"profiles": list, "humanoid_core": frg_export::humanoid_core(), "visemes": frg_export::visemes().slots}))
}

fn report(findings: &[frg_export::Finding]) -> Value {
    json!({"ok": !frg_export::has_errors(findings), "summary": frg_export::summary(findings), "findings": findings})
}

fn check(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let p = lookup(a)?;
    let o = resolve(p, a)?;
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is nothing to check"));
    }
    let findings = frg_export::check(&s.doc, p, &o);
    let mut out = report(&findings);
    out["profile"] = json!(p.id);
    out["format"] = json!(o.format);
    out["influences"] = json!(o.influences);
    if let Some(reason) = pending(p, &o) {
        out["not_available"] = json!(reason);
    }
    Ok(out)
}

fn run(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let p = lookup(a)?;
    let o = resolve(p, a)?;
    if s.doc.is_empty() {
        return Err(CommandError::new("empty", "there is nothing to export"));
    }
    if let Some(route) = &p.route {
        let findings = frg_export::check(&s.doc, p, &o);
        let mut out = report(&findings);
        out["profile"] = json!(p.id);
        out["route"] = json!(route);
        return Ok(out);
    }
    if let Some(reason) = pending(p, &o) {
        return Err(CommandError::new("not_available", format!("profile {} cannot export yet: {reason}", p.id)));
    }
    let path = args::file_path(a, "path", Some(&o.format))?;
    args::may_replace(a, &path)?;
    let mut work = s.doc.clone();
    let mut renamed = Value::Null;
    if let Some(target) = &p.rename {
        renamed = frg_convert::rename(&mut work, target).map_err(|e| CommandError::new("rename_failed", e))?;
    }
    let want = pose_target(p, &o, a)?;
    let mut inner = o.clone();
    inner.t_pose = Some(false);
    let mut prepared = frg_export::prepare(&work, p, &inner);
    if let Some(n) = renamed.get("renamed").and_then(Value::as_u64).filter(|n| *n > 0) {
        prepared.fixed.insert(0, format!("renamed {n} joints to the {} convention", p.rename.as_deref().unwrap_or("")));
    }
    let mut pose_bake = Value::Null;
    if let Some(degrees) = want {
        let dqs = a.pointer("/options/skin_bake").and_then(Value::as_str) != Some("linear");
        let mode = match a.pointer("/options/bake_mode").and_then(Value::as_str) {
            None | Some("repose") => frg_export::tpose::Mode::Repose,
            Some("reorient") => frg_export::tpose::Mode::Reorient,
            Some(other) => return Err(CommandError::new("bad_args", format!("bake_mode must be repose or reorient, not {other}"))),
        };
        let axilla = match a.pointer("/options/axilla").and_then(Value::as_str) {
            None | Some("auto") => frg_export::tpose::Axilla::Auto,
            Some("smooth") => frg_export::tpose::Axilla::Smooth,
            Some("ddm") => frg_export::tpose::Axilla::Ddm,
            Some("helper") => frg_export::tpose::Axilla::Helper,
            Some("fit") => frg_export::tpose::Axilla::Fit,
            Some("off") => frg_export::tpose::Axilla::Off,
            Some(other) => return Err(CommandError::new("bad_args", format!("axilla must be auto, smooth, fit, ddm, helper or off, not {other}"))),
        };
        if let Some(b) = frg_export::tpose::bake_with(&mut prepared.doc, &frg_export::tpose::Bake { degrees, dqs, mode, axilla, iterations: a.pointer("/options/axilla_iterations").and_then(Value::as_u64).map_or(0, |v| v.clamp(1, 20) as usize) }) {
            let r1 = |v: f32| (v * 10.0).round() / 10.0;
            let r3 = |v: f32| (v * 1000.0).round() / 1000.0;
            let metres = prepared.doc.units.metres_per_unit;
            let rows = |v: &[(String, f32)]| v.iter().map(|(s, d)| json!({"side": s, "degrees": r1(*d)})).collect::<Vec<_>>();
            let edge = |e: &[f32; 4]| json!({"min": r3(e[0]), "p1": r3(e[1]), "p99": r3(e[2]), "max": r3(e[3])});
            let sides: Vec<Value> = b
                .sides
                .iter()
                .map(|s| json!({"side": s.side, "vertices": s.vertices, "radius": r3(s.radius), "volume_ratio": {"before_fix": r3(s.volume_before), "after_fix": r3(s.volume_after)}, "edge_stretch": {"before_fix": edge(&s.edge_before), "after_fix": edge(&s.edge_after)}, "normal_flips": {"before_fix": s.flips_before, "after_fix": s.flips_after}}))
                .collect();
            let worst_edge = b.sides.iter().map(|s| s.edge_after[0]).fold(f32::INFINITY, f32::min);
            let worst_vol = b.sides.iter().map(|s| s.volume_after).fold(f32::INFINITY, f32::min);
            pose_bake = json!({
                "mode": if degrees > 0.0 { "a" } else { "t" },
                "bake_mode": if mode == frg_export::tpose::Mode::Reorient { "reorient" } else { "repose" },
                "a_degrees": degrees,
                "skin_bake": if dqs { "dqs" } else { "linear" },
                "arm_degrees_before": rows(&b.before),
                "arm_degrees_after": rows(&b.after),
                "moved_vertices": b.moved,
                "max_edge_stretch": r3(b.max_edge_stretch),
                "armpit_ratio": r3(b.armpit_ratio),
                "pinch_flag": b.armpit_ratio < 0.6 || (worst_edge.is_finite() && worst_edge < 0.6) || (worst_vol.is_finite() && worst_vol < 0.9),
                "axilla": {"mode": b.axilla_mode.name(), "vertices": b.axilla_vertices, "iterations": b.axilla_iterations, "tried": b.tried.iter().map(|(n, s)| json!({"mode": n, "score": r3(*s)})).collect::<Vec<_>>(), "sides": sides},
                "bind_error": b.bind_error,
                "quadruped": b.quad.as_ref().map(|q| json!({"spine_pitch_deg": {"before": r1(q.spine_before), "after": r1(q.spine_after)}, "legs": q.legs.iter().map(|(n, x, y)| json!({"leg": n, "tilt_deg_before": r1(*x), "tilt_deg_after": r1(*y)})).collect::<Vec<_>>(), "needs_manual_edit": q.flagged, "sole_y_shift_m": r3(q.sole_shift * metres)})),
            });
            prepared.fixed.push(b.note);
        }
    }
    let findings = frg_export::check(&prepared.doc, p, &o);
    let mut out = report(&findings);
    if !pose_bake.is_null() {
        out["pose_bake"] = pose_bake;
    }
    out["profile"] = json!(p.id);
    out["format"] = json!(o.format);
    out["fixed"] = json!(prepared.fixed);
    if !renamed.is_null() {
        out["rename"] = renamed;
    }
    if frg_export::has_errors(&findings) && !o.force {
        out["written"] = json!(false);
        out["message"] = json!("error findings remain, nothing was written; fix them or pass options.force");
        return Ok(out);
    }
    let fail = |e: String| CommandError::new("export_failed", e);
    let mut doc = prepared.doc;
    let bytes = match o.format.as_str() {
        "glb" => frg_io::to_glb(&doc).map_err(fail)?,
        "fbx" => {
            let opts = frg_io::FbxOptions {
                axis: if o.axis == "z_up" { frg_io::FbxAxis::ZUp } else { frg_io::FbxAxis::YUp },
                unit: if o.unit == "cm" { frg_io::FbxUnit::Centimetre } else { frg_io::FbxUnit::Metre },
                forward: o.forward.clone(),
                embed_anim: o.embed_anim,
                textures: match a.pointer("/options/textures").and_then(Value::as_str) {
                    None => frg_io::FbxTextures::Copy,
                    Some(t) => frg_io::FbxTextures::parse(t).ok_or_else(|| CommandError::new("bad_args", format!("textures must be copy, embed or none, not {t}")))?,
                },
                target: Some(path.clone()),
            };
            let (fbx, mut fbx_report) = frg_io::to_fbx(&doc, &opts).map_err(fail)?;
            fbx_report["textures"]["files"] = json!(frg_io::write_fbx_textures(&doc, &opts).map_err(fail)?);
            out["fbx"] = fbx_report;
            fbx
        }
        _ => {
            let (vrm, vrm_report) = if p.vrm_version.as_deref() == Some("0") { frg_io::to_vrm0(&doc) } else { frg_io::to_vrm(&mut doc) }.map_err(fail)?;
            out["vrm"] = vrm_report;
            vrm
        }
    };
    args::write_atomic(&path, &bytes)?;
    out["written"] = json!(true);
    out["path"] = json!(path);
    out["bytes"] = json!(bytes.len());
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "export.profiles",
            mcp: "export_profiles",
            group: Group::Export,
            label: "Export Profiles",
            description: "Read only. The export profiles (Unity Humanoid, Unreal Mannequin, Godot, Mixamo-compatible, VRChat, VRM 1.0, VRM 0.x, Blender, Maya, USD) with format, axis, unit, influence cap, naming rule, required humanoid bones, the documents each follows, what could not be verified, and whether the writer is available yet.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: profiles,
        },
        Command {
            id: "export.check",
            mcp: "export_check",
            group: Group::Export,
            label: "Check Export",
            description: "Read only. Validates the document for a profile without writing: single skin root, joint indices in range, weights summing to 1 within 1e-6, influence cap, no NaN, unit quaternions, positive bone scale, required humanoid bones, joint and morph name rules, T pose and facing, size, and material notes. Each finding has a severity (error, warning, info), a message, a fix hint and whether export.run repairs it.",
            keys: &[],
            hints: READ,
            schema: check_schema,
            run: check,
        },
        Command {
            id: "export.run",
            mcp: "export_run",
            group: Group::Export,
            label: "Export With Profile",
            description: "Apply a profile to a copy of the document (influence cap and weight renormalisation, unit quaternions, root joint, viseme names) and write it with the profile's writer; the open document is never changed. Re-checks the result and returns the findings; error findings stop the write unless options.force. USD returns its backend route. A profile whose writer is missing answers not_available. An existing file is refused unless overwrite is true.",
            keys: &[],
            hints: DESTROY,
            schema: run_schema,
            run,
        },
    ]
}
