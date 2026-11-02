use frg_core::{Mesh, SkinSet};

pub type Infl = Vec<(u16, f32)>;

pub const FLOOR: f32 = 1e-3;

pub fn sort_desc(list: &mut Infl) {
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
}

pub fn read(mesh: &Mesh, v: usize) -> Infl {
    let mut out: Infl = Vec::new();
    for set in &mesh.skin {
        let (Some(j), Some(w)) = (set.joints.get(v), set.weights.get(v)) else { continue };
        for k in 0..4 {
            if w[k] > 0.0 {
                match out.iter_mut().find(|e| e.0 == j[k]) {
                    Some(e) => e.1 += w[k],
                    None => out.push((j[k], w[k])),
                }
            }
        }
    }
    sort_desc(&mut out);
    out
}

pub fn write(mesh: &mut Mesh, v: usize, list: &Infl) {
    let n = mesh.positions.len();
    while mesh.skin.len() < 2 && list.len() > 4 * mesh.skin.len() {
        mesh.skin.push(SkinSet { joints: vec![[0; 4]; n], weights: vec![[0.0; 4]; n] });
    }
    for (si, set) in mesh.skin.iter_mut().enumerate() {
        let mut j = [0u16; 4];
        let mut w = [0f32; 4];
        for k in 0..4 {
            if let Some(e) = list.get(si * 4 + k) {
                j[k] = e.0;
                w[k] = e.1;
            }
        }
        set.joints[v] = j;
        set.weights[v] = w;
    }
}

pub fn trim(mesh: &mut Mesh) {
    while mesh.skin.len() > 1 && mesh.skin.last().is_some_and(|s| s.weights.iter().all(|w| w.iter().all(|x| *x == 0.0))) {
        mesh.skin.pop();
    }
}

pub fn cap_of(mesh: &Mesh) -> usize {
    if mesh.skin.iter().skip(1).any(|s| s.weights.iter().any(|w| w.iter().any(|x| *x > 0.0))) {
        8
    } else {
        4
    }
}

pub fn channel(list: &Infl, joint: u16) -> f32 {
    list.iter().find(|e| e.0 == joint).map_or(0.0, |e| e.1)
}

pub fn mix(a: &Infl, ka: f32, b: &Infl, kb: f32) -> Infl {
    let mut out: Infl = a.iter().map(|e| (e.0, e.1 * ka)).collect();
    for e in b {
        match out.iter_mut().find(|x| x.0 == e.0) {
            Some(x) => x.1 += e.1 * kb,
            None => out.push((e.0, e.1 * kb)),
        }
    }
    out
}

pub fn distance(a: &Infl, b: &Infl) -> f32 {
    let mut total = 0.0;
    for e in a {
        total += (e.1 - channel(b, e.0)).abs();
    }
    for e in b {
        if !a.iter().any(|x| x.0 == e.0) {
            total += e.1;
        }
    }
    total * 0.5
}

pub fn max_diff(a: &Infl, b: &Infl) -> (f32, u16) {
    let mut best = (0.0f32, 0u16);
    for e in a {
        let d = (e.1 - channel(b, e.0)).abs();
        if d > best.0 {
            best = (d, e.0);
        }
    }
    for e in b {
        if !a.iter().any(|x| x.0 == e.0) && e.1 > best.0 {
            best = (e.1, e.0);
        }
    }
    best
}

fn exact(list: &mut Infl) {
    sort_desc(list);
    if list.len() > 1 {
        let rest: f64 = list[1..].iter().map(|e| e.1 as f64).sum();
        list[0].1 = (1.0 - rest) as f32;
    } else if let Some(e) = list.first_mut() {
        e.1 = 1.0;
    }
}

fn is_locked(locked: &[bool], joint: u16) -> bool {
    locked.get(joint as usize).copied().unwrap_or(false)
}

pub fn settle(old: &Infl, new: Infl, locked: &[bool], cap: usize) -> Infl {
    let kept: Infl = old.iter().filter(|e| is_locked(locked, e.0)).copied().collect();
    let held: f64 = kept.iter().map(|e| e.1 as f64).sum();
    if held >= 1.0 - 1e-6 {
        return old.clone();
    }
    let mut free: Infl = new.into_iter().filter(|e| !is_locked(locked, e.0) && e.1.is_finite() && e.1 >= FLOOR).collect();
    if free.is_empty() {
        free = old.iter().filter(|e| !is_locked(locked, e.0)).copied().collect();
    }
    sort_desc(&mut free);
    while free.len() + kept.len() > cap && !free.is_empty() {
        free.pop();
    }
    if free.is_empty() {
        return old.clone();
    }
    let sum: f64 = free.iter().map(|e| e.1 as f64).sum();
    if sum > 0.0 {
        let k = ((1.0 - held) / sum) as f32;
        free.iter_mut().for_each(|e| e.1 *= k);
    }
    let mut out = kept;
    out.extend(free);
    exact(&mut out);
    out
}
