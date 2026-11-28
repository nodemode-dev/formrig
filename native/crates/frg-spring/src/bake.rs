use frg_core::{Document, ScaleTrack, Track};
use frg_drive::Skel;
use glam::{Mat4, Quat, Vec3};

use crate::sim::{Sim, FIXED_STEP};

pub struct BakeOpts {
    pub duration: f32,
    pub fps: f32,
    pub warmup: f32,
}

pub struct Baked {
    pub tracks: Vec<Track>,
    pub scales: Vec<ScaleTrack>,
    pub keys: usize,
    pub steps: u64,
}

pub fn bake(doc: &Document, o: &BakeOpts, mut pose: impl FnMut(f32) -> Result<Vec<Mat4>, String>) -> Result<Baked, String> {
    let skel = Skel::new(doc).ok_or("the model has no skeleton")?;
    let fps = if o.fps > 0.0 { o.fps } else { 30.0 };
    let duration = o.duration.max(0.0);
    let keys = ((duration * fps).ceil() as usize).max(1) + 1;
    let times: Vec<f32> = (0..keys).map(|i| (i as f32 / fps).min(duration)).collect();
    let mut sim = Sim::default();
    let mut reset = true;
    let mut last: Vec<(usize, Mat4)> = Vec::new();
    let mut run = |sim: &mut Sim, t: f32, dt: f32, reset: &mut bool, last: &mut Vec<(usize, Mat4)>| -> Result<(), String> {
        let locals = pose(t)?;
        let out = sim.step(doc, 0, &locals, dt, *reset)?;
        *reset = false;
        for d in out {
            match last.iter_mut().find(|(j, _)| *j == d.joint) {
                Some(slot) => slot.1 = d.local,
                None => last.push((d.joint, d.local)),
            }
        }
        Ok(())
    };
    let warm = (o.warmup.max(0.0) / FIXED_STEP).round() as usize;
    for _ in 0..warm {
        run(&mut sim, 0.0, FIXED_STEP, &mut reset, &mut last)?;
    }
    let mut tracks: Vec<Track> = Vec::new();
    let mut scales: Vec<ScaleTrack> = Vec::new();
    let mut prev_t: Option<f32> = None;
    for &t in &times {
        match prev_t {
            None => run(&mut sim, t, FIXED_STEP, &mut reset, &mut last)?,
            Some(p) if t > p => {
                let n = (((t - p) / FIXED_STEP) - 1e-4).ceil().max(1.0) as usize;
                let dt = (t - p) / n as f32;
                for k in 1..=n {
                    run(&mut sim, p + dt * k as f32, dt, &mut reset, &mut last)?;
                }
            }
            Some(_) => {}
        }
        prev_t = Some(t);
        for (j, local) in &last {
            let name = &skel.names[*j];
            let k = match tracks.iter().position(|tk| tk.joint == *name) {
                Some(k) => k,
                None => {
                    tracks.push(Track { joint: name.clone(), ..Track::default() });
                    scales.push(ScaleTrack { joint: name.clone(), ..ScaleTrack::default() });
                    tracks.len() - 1
                }
            };
            let (s, r, tr) = local.to_scale_rotation_translation();
            let tk = &mut tracks[k];
            let r = match tk.rotations.last() {
                Some(prev) if Quat::from_array(*prev).dot(r) < 0.0 => -r,
                _ => r,
            };
            tk.times.push(t);
            tk.rotations.push(r.to_array());
            tk.translations.push(tr.to_array());
            scales[k].times.push(t);
            scales[k].scales.push(s.to_array());
        }
    }
    if tracks.is_empty() {
        return Err("there are no spring chains to bake".into());
    }
    scales.retain(|st| {
        let Some(j) = skel.find(&st.joint) else { return false };
        let rest = skel.rest[j].to_scale_rotation_translation().0;
        st.scales.iter().any(|s| (Vec3::from(*s) - rest).abs().max_element() > 1e-5)
    });
    Ok(Baked { tracks, scales, keys, steps: sim.steps() })
}
