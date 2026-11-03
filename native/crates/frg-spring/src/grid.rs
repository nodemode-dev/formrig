use std::collections::BTreeMap;
use std::f32::consts::TAU;

use frg_core::Document;
use frg_drive::Skel;
use glam::{Mat4, Quat, Vec3};
use serde_json::{json, Value};

use crate::chain::Overrides;
use crate::model::{self, Grid, JointDef, Spring, BUILD_KEY};
use crate::part::{find_part, read, write};
use crate::sim::Sim;
use crate::skelops;

const FACE_WORDS: [&str; 9] = ["eye", "jaw", "tongue", "teeth", "tooth", "lid", "brow", "lip", "cheek"];
const WARNING: &str = "sideways links are not kept in VRM: each column runs as its own chain, and the grid tuning sets the columns to match the cloth";

pub fn add_grid(doc: &mut Document, name: &str, chains: &[String], closed: bool, stiffness: f64, iterations: u32) -> Result<Value, String> {
    let mut cfg = model::load(doc);
    if name.is_empty() {
        return Err("a grid needs a name".into());
    }
    cfg.grids.push(Grid { name: name.to_string(), chains: chains.to_vec(), closed, stiffness, iterations });
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    let g = cfg.grids.last().cloned().ok_or("the grid was not stored")?;
    let (per_level, levels, links) = grid_links(&cfg, &g);
    Ok(json!({"grid": name, "chains": chains, "loop": closed && chains.len() >= 3, "links": links, "links_per_level": per_level, "levels": levels}))
}

fn link_count(m: usize, closed: bool) -> usize {
    if m < 2 {
        0
    } else if closed && m >= 3 {
        m
    } else {
        m - 1
    }
}

pub fn grid_links(cfg: &model::Config, g: &Grid) -> (usize, usize, usize) {
    let depth: Vec<usize> = g.chains.iter().filter_map(|n| cfg.springs.iter().find(|s| &s.name == n)).map(|s| s.joints.len().saturating_sub(1)).collect();
    let m = depth.len();
    let levels = depth.iter().copied().max().unwrap_or(0);
    let closed = g.closed && m >= 3;
    let ring = link_count(m, g.closed);
    let total: usize = (0..levels)
        .map(|l| {
            let both = |a: usize, b: usize| depth[a] > l && depth[b] > l;
            (0..m.saturating_sub(1)).filter(|i| both(*i, i + 1)).count() + usize::from(closed && both(m - 1, 0))
        })
        .sum();
    (ring, levels, total)
}

pub fn remove_grid(doc: &mut Document, name: &str, keep_chains: bool) -> Result<Value, String> {
    let cfg = model::load(doc);
    let g = cfg.grids.iter().find(|g| g.name == name).cloned().ok_or_else(|| format!("there is no grid named {name}"))?;
    let mut removed = 0usize;
    if !keep_chains {
        for c in &g.chains {
            let built = doc.ext.get(BUILD_KEY).and_then(|v| v.get(c)).and_then(|v| v.get("grid")).and_then(Value::as_str) == Some(name);
            if built {
                crate::chain::remove_chain(doc, c, false)?;
                removed += 1;
            }
        }
    }
    let mut cfg = model::load(doc);
    cfg.grids.retain(|x| x.name != name);
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    Ok(json!({"removed": name, "chains_removed": removed}))
}

pub struct GridOpts<'a> {
    pub mesh: usize,
    pub component: Option<usize>,
    pub columns: usize,
    pub rows: usize,
    pub name: Option<&'a str>,
    pub parent: Option<&'a str>,
    pub closed: bool,
    pub stiffness: Option<f64>,
    pub tune: Overrides,
}

fn mean_or(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

pub fn from_part(doc: &mut Document, opts: &GridOpts) -> Result<Value, String> {
    let (cols, rows) = (opts.columns, opts.rows);
    if !(3..=48).contains(&cols) || !(2..=24).contains(&rows) {
        return Err("columns must be 3 to 48 and rows 2 to 24".into());
    }
    if doc.skeleton.as_ref().is_none_or(|s| s.joints.is_empty()) {
        return Err("build or import a skeleton first".into());
    }
    if opts.mesh >= doc.meshes.len() {
        return Err(format!("there is no mesh {}", opts.mesh));
    }
    if !doc.meshes[opts.mesh].skinned() {
        frg_skin::flatten(doc);
    }
    if doc.meshes[opts.mesh].skin.is_empty() {
        return Err("the part hangs from no joint: skin it to a joint or put its node under one".into());
    }
    let part = find_part(doc, opts.mesh, opts.component)?;
    if part.vertices.len() < cols * 2 {
        return Err("the part has too few vertices for that many columns".into());
    }
    let names = model::joint_names(doc);
    let binds = skelops::binds(doc);
    let mut cfg = model::load(doc);
    let pts: Vec<Vec3> = part.vertices.iter().map(|v| part.pos[*v as usize]).collect();
    let (ymax, ymin) = pts.iter().fold((f32::NEG_INFINITY, f32::INFINITY), |a, p| (a.0.max(p.y), a.1.min(p.y)));
    let h = ymax - ymin;
    if h < 1e-4 {
        return Err("the part has no height".into());
    }
    let top: Vec<Vec3> = pts.iter().copied().filter(|p| p.y >= ymax - 0.08 * h).collect();
    let centre = top.iter().copied().sum::<Vec3>() / top.len().max(1) as f32;
    let (cx, cz) = (centre.x, centre.z);
    let base = match opts.name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => "skirt".to_string(),
    };
    if cfg.grids.iter().any(|g| g.name == base) || cfg.springs.iter().any(|s| s.name.starts_with(&format!("{base}_c"))) {
        return Err(format!("a grid or spring named {base} already exists"));
    }
    let in_spring = |name: &str| cfg.springs.iter().any(|s| s.joints.iter().any(|j| j.joint == name));
    let attach = match opts.parent {
        Some(p) => names.iter().position(|x| x == p).ok_or_else(|| format!("parent joint {p} is not in the skeleton"))?,
        None => {
            let mesh = &doc.meshes[opts.mesh];
            let mut total = vec![0.0f32; names.len()];
            for v in &part.vertices {
                for (j, w) in read(mesh, *v as usize) {
                    if let Some(t) = total.get_mut(j as usize) {
                        *t += w;
                    }
                }
            }
            let eligible = |j: usize| {
                let low = names[j].to_lowercase();
                !FACE_WORDS.iter().any(|w| low.contains(w)) && !in_spring(&names[j])
            };
            (0..names.len()).filter(|j| eligible(*j) && total[*j] > 0.0).max_by(|a, b| total[*a].total_cmp(&total[*b])).ok_or("no joint can hold the grid, give parent")?
        }
    };
    let step = h / rows as f32;
    let theta = |c: usize| TAU * c as f32 / cols as f32;
    let mut rho = vec![vec![f32::NAN; rows + 1]; cols];
    for (c, column) in rho.iter_mut().enumerate() {
        for (r, slot) in column.iter_mut().enumerate() {
            let y = ymax - step * r as f32;
            let near: Vec<f32> = pts
                .iter()
                .filter(|p| {
                    let a = (p.z - cz).atan2(p.x - cx);
                    let d = (a - theta(c)).rem_euclid(TAU);
                    let d = d.min(TAU - d);
                    d <= TAU / cols as f32 * 0.5 && (p.y - y).abs() <= step * 0.5 + 1e-6
                })
                .map(|p| ((p.x - cx).powi(2) + (p.z - cz).powi(2)).sqrt())
                .collect();
            if let Some(m) = mean_or(&near) {
                *slot = m;
            }
        }
    }
    for r in 0..=rows {
        let fill = mean_or(&rho.iter().map(|c| c[r]).filter(|x| x.is_finite()).collect::<Vec<_>>());
        for column in rho.iter_mut() {
            if !column[r].is_finite() {
                column[r] = fill.or_else(|| (0..r).rev().map(|k| column[k]).find(|x| x.is_finite())).unwrap_or(0.05);
            }
        }
    }
    let position = |c: usize, r: usize| Vec3::new(cx + rho[c][r] * theta(c).cos(), ymax - step * r as f32, cz + rho[c][r] * theta(c).sin());
    let mut taken: Vec<String> = Vec::new();
    for c in 0..cols {
        for r in 0..=rows {
            let n = format!("{base}_c{:02}_{:02}", c + 1, r + 1);
            if names.contains(&n) {
                return Err(format!("a joint named {n} already exists"));
            }
            taken.push(n);
        }
    }
    let mut created: Vec<Vec<usize>> = Vec::with_capacity(cols);
    for c in 0..cols {
        let mut col_frames: Vec<Mat4> = Vec::with_capacity(rows + 1);
        let mut ids: Vec<usize> = Vec::with_capacity(rows + 1);
        for r in 0..=rows {
            let dir = if r < rows { position(c, r + 1) - position(c, r) } else { position(c, r) - position(c, r - 1) }.normalize_or_zero();
            let q = Quat::from_rotation_arc(Vec3::Y, if dir == Vec3::ZERO { -Vec3::Y } else { dir });
            let frame = Mat4::from_rotation_translation(q, position(c, r));
            let (parent, bind_parent) = if r == 0 { (attach, binds[attach]) } else { (ids[r - 1], col_frames[r - 1]) };
            ids.push(skelops::insert_joint(doc, &taken[c * (rows + 1) + r], parent, &frame, &bind_parent)?);
            col_frames.push(frame);
        }
        created.push(ids);
    }
    let mesh = &mut doc.meshes[opts.mesh];
    let mut widest = 0usize;
    let cell = TAU / cols as f32;
    for v in &part.vertices {
        let v = *v as usize;
        let p = part.pos[v];
        let f = (p.z - cz).atan2(p.x - cx).rem_euclid(TAU) / cell;
        let c0 = (f.floor() as usize) % cols;
        let c1 = (c0 + 1) % cols;
        let tc = f - f.floor();
        let u = ((ymax - p.y) / step).clamp(0.0, rows as f32);
        let r0 = (u.floor() as usize).min(rows - 1);
        let tr = (u - r0 as f32).clamp(0.0, 1.0);
        let a = (1.0 - u / 0.5).clamp(0.0, 1.0);
        let mut mix: BTreeMap<u16, f32> = BTreeMap::new();
        for (j, w) in read(mesh, v) {
            *mix.entry(j).or_insert(0.0) += w * a;
        }
        let mut put = |c: usize, r: usize, w: f32| {
            *mix.entry(created[c][r] as u16).or_insert(0.0) += w * (1.0 - a);
        };
        put(c0, r0, (1.0 - tc) * (1.0 - tr));
        put(c0, r0 + 1, (1.0 - tc) * tr);
        put(c1, r0, tc * (1.0 - tr));
        put(c1, r0 + 1, tc * tr);
        let list: Vec<(u16, f32)> = mix.into_iter().collect();
        widest = widest.max(list.iter().filter(|e| e.1 > 0.0).count());
        write(mesh, v, list, attach as u16);
    }
    let radius = (rho.iter().flatten().sum::<f32>() / ((rows + 1) * cols) as f32 * TAU / cols as f32 * 0.4).clamp(0.005, 0.05) as f64;
    let groups: Vec<String> = cfg.collider_groups.iter().map(|g| g.name.clone()).collect();
    let mut chain_names: Vec<String> = Vec::with_capacity(cols);
    let mut record = doc.ext.get(BUILD_KEY).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    for (c, ids) in created.iter().enumerate() {
        let joint_names: Vec<String> = (0..=rows).map(|r| taken[c * (rows + 1) + r].clone()).collect();
        let mut def: Vec<JointDef> = joint_names.iter().map(|j| JointDef::new(j)).collect();
        for d in def.iter_mut() {
            d.stiffness = 0.6;
            d.drag_force = 0.4;
            d.gravity_power = 0.2;
            d.hit_radius = radius;
            opts.tune.apply(d);
        }
        let chain = format!("{base}_c{:02}", c + 1);
        cfg.springs.push(Spring { name: chain.clone(), center: None, collider_groups: groups.clone(), joints: def });
        record.insert(chain.clone(), json!({"mesh": opts.mesh, "component": part.component, "attach": names[attach], "created": joint_names, "grid": base, "joints": ids.len()}));
        chain_names.push(chain);
    }
    cfg.grids.push(Grid { name: base.clone(), chains: chain_names.clone(), closed: opts.closed, stiffness: opts.stiffness.unwrap_or(0.8), iterations: 4 });
    model::validate(doc, &cfg)?;
    model::store(doc, &cfg);
    doc.ext.insert(BUILD_KEY.into(), Value::Object(record));
    let (per_level, levels, links) = cfg.grids.last().map_or((0, 0, 0), |g| grid_links(&cfg, g));
    Ok(json!({"grid": base, "chains": chain_names, "columns": cols, "rows": rows, "joints": cols * (rows + 1), "attach": names[attach], "vertices": part.vertices.len(), "max_influences": widest, "loop": opts.closed, "links": links, "links_per_level": per_level, "levels": levels, "height": h}))
}

fn motion(skel: &Skel, rest: &[Mat4], attach: usize, t: f32) -> Mat4 {
    let w0 = rest[attach];
    let c = w0.w_axis.truncate();
    let off = Vec3::new(0.04 * (TAU * t).sin(), 0.03 * (TAU * 0.9 * t).sin().abs(), 0.02 * (TAU * 0.5 * t).sin());
    let yaw = 25.0f32.to_radians() * (TAU * 0.5 * t).sin();
    let desired = Mat4::from_translation(off) * Mat4::from_translation(c) * Mat4::from_rotation_y(yaw) * Mat4::from_translation(-c) * w0;
    let parent = skel.parent[attach].map_or(skel.root[attach], |p| rest[p]);
    parent.inverse() * desired
}

fn run(doc: &Document, tips: &[usize], attach: usize, seconds: f32) -> Result<Vec<Vec<Vec3>>, String> {
    let skel = Skel::new(doc).ok_or("the skeleton is missing or malformed")?;
    let rest = skel.world(&skel.rest);
    let mut sim = Sim::default();
    let frames = (seconds * 60.0) as usize;
    let mut paths: Vec<Vec<Vec3>> = vec![Vec::with_capacity(frames); tips.len()];
    for f in 0..frames {
        let t = f as f32 / 60.0;
        let mut locals = skel.rest.clone();
        locals[attach] = motion(&skel, &rest, attach, t);
        let driven = sim.step(doc, 1, &locals, 1.0 / 60.0, false)?;
        for d in &driven {
            locals[d.joint] = d.local;
        }
        let world = skel.world(&locals);
        let (_, turn, at) = world[attach].to_scale_rotation_translation();
        let inv = Mat4::from_rotation_translation(turn, at).inverse();
        for (k, tip) in tips.iter().enumerate() {
            paths[k].push(inv.transform_point3(world[*tip].w_axis.truncate()));
        }
    }
    Ok(paths)
}

fn rms(a: &[Vec3], b: &[Vec3]) -> f32 {
    let n = a.len().min(b.len()).max(1);
    (a.iter().zip(b).map(|(x, y)| x.distance_squared(*y)).sum::<f32>() / n as f32).sqrt()
}

pub fn fit(doc: &mut Document, name: &str, apply: bool, seconds: f32) -> Result<Value, String> {
    let cfg = model::load(doc);
    let grid = cfg.grids.iter().find(|g| g.name == name).cloned().ok_or_else(|| format!("there is no grid named {name}"))?;
    let skel = Skel::new(doc).ok_or("the skeleton is missing or malformed")?;
    let rest = skel.world(&skel.rest);
    let columns: Vec<&Spring> = grid.chains.iter().filter_map(|c| cfg.springs.iter().find(|s| &s.name == c)).collect();
    let tips: Vec<usize> = columns.iter().filter_map(|s| skel.find(&s.joints[s.joints.len() - 1].joint)).collect();
    let firsts: Vec<usize> = columns.iter().filter_map(|s| skel.find(&s.joints[0].joint)).collect();
    if tips.len() != columns.len() || firsts.is_empty() {
        return Err("a chain of the grid is not in the skeleton".into());
    }
    let attach = skel.parent[firsts[0]].ok_or("the grid chains have no parent joint")?;
    let lengths: Vec<f32> = columns
        .iter()
        .map(|s| s.joints.windows(2).filter_map(|w| Some(rest[skel.find(&w[0].joint)?].w_axis.truncate().distance(rest[skel.find(&w[1].joint)?].w_axis.truncate()))).sum::<f32>())
        .collect();
    let reference = run(doc, &tips, attach, seconds)?;
    let mut base = doc.clone();
    let mut plain = model::load(&base);
    plain.grids.clear();
    model::store(&mut base, &plain);
    let measure = |d: &Document| run(d, &tips, attach, seconds).map(|paths| (0..tips.len()).map(|k| rms(&paths[k], &reference[k])).collect::<Vec<f32>>());
    let before = measure(&base)?;
    let mut best: Vec<(f32, f64, f64)> = before.iter().map(|e| (*e, f64::NAN, f64::NAN)).collect();
    for stiffness in [0.2, 0.4, 0.7, 1.0, 1.5, 2.5, 4.0] {
        for drag in [0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 0.95] {
            let mut cand = base.clone();
            let mut cfg2 = model::load(&cand);
            for s in cfg2.springs.iter_mut().filter(|s| grid.chains.contains(&s.name)) {
                for j in s.joints.iter_mut() {
                    j.stiffness = stiffness;
                    j.drag_force = drag;
                }
            }
            model::store(&mut cand, &cfg2);
            let errors = measure(&cand)?;
            for (k, e) in errors.iter().enumerate() {
                if *e < best[k].0 || best[k].1.is_nan() {
                    best[k] = (*e, stiffness, drag);
                }
            }
        }
    }
    let mut report = Vec::new();
    let mut cfg_out = model::load(doc);
    for (k, s) in columns.iter().enumerate() {
        let (e, st, dr) = best[k];
        let length = lengths[k].max(1e-6);
        let percent = e / length * 100.0;
        report.push(json!({
            "chain": s.name,
            "stiffness": st,
            "dragForce": dr,
            "rms_mm": e * 1000.0,
            "rms_percent": percent,
            "rms_percent_before": before[k] / length * 100.0,
            "length_mm": length * 1000.0,
            "flagged": percent > 10.0,
        }));
        if apply && st.is_finite() {
            if let Some(target) = cfg_out.springs.iter_mut().find(|x| x.name == s.name) {
                for j in target.joints.iter_mut() {
                    j.stiffness = st;
                    j.drag_force = dr;
                }
            }
        }
    }
    if apply {
        model::validate(doc, &cfg_out)?;
        model::store(doc, &cfg_out);
    }
    let flagged = report.iter().filter(|r| r["flagged"].as_bool() == Some(true)).count();
    Ok(json!({"grid": name, "columns": report, "flagged": flagged, "applied": apply, "seconds": seconds, "warning": WARNING}))
}
