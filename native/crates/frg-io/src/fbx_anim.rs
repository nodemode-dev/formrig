use frg_anim::{Motion, SrcJoint};
use glam::{Mat4, Quat};

fn mat(m: &ufbx::Matrix) -> Mat4 {
    Mat4::from_cols_array(&[
        m.m00 as f32, m.m10 as f32, m.m20 as f32, 0.0, m.m01 as f32, m.m11 as f32, m.m21 as f32, 0.0, m.m02 as f32, m.m12 as f32, m.m22 as f32, 0.0, m.m03 as f32, m.m13 as f32, m.m23 as f32, 1.0,
    ])
}

pub fn read(path: &str, stem: &str) -> Result<Vec<Motion>, String> {
    let opts = ufbx::LoadOpts {
        ignore_geometry: true,
        target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
        target_unit_meters: 1.0,
        space_conversion: ufbx::SpaceConversion::AdjustTransforms,
        ..Default::default()
    };
    let scene = ufbx::load_file(path, opts).map_err(|e| format!("could not read the FBX file: {}", e.description))?;
    if scene.anim_stacks.is_empty() {
        return Err("the FBX file has no animation".into());
    }
    let count = scene.nodes.len();
    let has_bone = scene.nodes.iter().any(|n| n.bone.is_some());
    let mut keep = vec![false; count];
    for node in scene.nodes.iter().filter(|n| !n.is_root) {
        let wanted = if has_bone { node.bone.is_some() } else { node.mesh.is_none() && node.camera.is_none() && node.light.is_none() };
        if !wanted {
            continue;
        }
        let mut at: Option<&ufbx::Node> = Some(node);
        while let Some(n) = at.filter(|n| !n.is_root) {
            keep[n.element.typed_id as usize] = true;
            at = n.parent.as_deref();
        }
    }
    let mut joint_of: Vec<Option<usize>> = vec![None; count];
    let mut joints: Vec<SrcJoint> = Vec::new();
    let mut ids: Vec<usize> = Vec::new();
    for node in scene.nodes.iter() {
        let id = node.element.typed_id as usize;
        if !keep[id] {
            continue;
        }
        let parent = node.parent.as_ref().filter(|p| !p.is_root).and_then(|p| joint_of[p.element.typed_id as usize]);
        let world = mat(&node.node_to_world);
        let local = match node.parent.as_ref().filter(|p| !p.is_root) {
            Some(p) => mat(&p.node_to_world).inverse() * world,
            None => world,
        };
        let (s, r, t) = local.to_scale_rotation_translation();
        joint_of[id] = Some(joints.len());
        joints.push(SrcJoint { name: node.element.name.to_string(), parent, rest_t: t.to_array(), rest_q: r.to_array(), rest_s: s.to_array() });
        ids.push(id);
    }
    if joints.is_empty() {
        return Err("the FBX file has no skeleton nodes".into());
    }
    let fps = if scene.settings.frames_per_second > 0.0 { scene.settings.frames_per_second } else { 30.0 };
    let file = std::path::Path::new(path).file_name().and_then(|f| f.to_str()).unwrap_or(stem).to_string();
    let several = scene.anim_stacks.len() > 1;
    let mut out = Vec::new();
    for stack in scene.anim_stacks.iter() {
        let frames = (((stack.time_end - stack.time_begin) * fps).round().max(0.0) as usize) + 1;
        let name = if several { format!("{stem} {}", stack.element.name) } else { stem.to_string() };
        let mut motion = Motion::new(&name, &file, fps as f32, joints.clone(), frames);
        for j in 0..joints.len() {
            motion.rotations[j].reserve(frames);
            motion.translations[j].reserve(frames);
        }
        for f in 0..frames {
            let time = stack.time_begin + f as f64 / fps;
            let evaluated = ufbx::evaluate_scene(&scene, &stack.anim, time, ufbx::EvaluateOpts::default()).map_err(|e| format!("could not evaluate the FBX animation: {}", e.description))?;
            for (j, id) in ids.iter().enumerate() {
                let node = &evaluated.nodes[*id];
                let world = mat(&node.node_to_world);
                let local = match joints[j].parent {
                    Some(p) => mat(&evaluated.nodes[ids[p]].node_to_world).inverse() * world,
                    None => world,
                };
                let (sc, mut r, t) = local.to_scale_rotation_translation();
                motion.scales[j].push(sc.to_array());
                if let Some(prev) = motion.rotations[j].last() {
                    if Quat::from_array(*prev).dot(r) < 0.0 {
                        r = -r;
                    }
                }
                motion.rotations[j].push(r.to_array());
                motion.translations[j].push(t.to_array());
            }
        }
        for (j, joint) in joints.iter().enumerate() {
            let rest = joint.rest_s;
            if motion.scales[j].iter().all(|s| (0..3).all(|k| (s[k] - rest[k]).abs() < 1e-5)) {
                motion.scales[j].clear();
            }
        }
        out.push(motion);
    }
    Ok(out)
}
