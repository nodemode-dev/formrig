use frg_core::{Document, Side};
use frg_rig::LimbKind;
use glam::Vec3;

pub struct Roles {
    pub hips: usize,
    pub forward: Vec3,
    pub chains: Vec<(String, Vec<usize>)>,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn plain_of(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

fn under(children: &[Vec<usize>], root: usize, target: usize) -> bool {
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        if i == target {
            return true;
        }
        stack.extend(children[i].iter().copied());
    }
    false
}

fn path_between(parent: &[Option<usize>], from: usize, to: usize) -> Vec<usize> {
    let mut up = vec![to];
    let mut cur = to;
    while cur != from {
        match parent[cur] {
            Some(p) => {
                up.push(p);
                cur = p;
            }
            None => return Vec::new(),
        }
    }
    up.reverse();
    up
}

fn leaf_chain(children: &[Vec<usize>], start: usize) -> Vec<usize> {
    let mut out = vec![start];
    let mut cur = start;
    while let Some(&next) = children[cur].iter().max_by_key(|c| subtree_len(children, **c)) {
        out.push(next);
        cur = next;
    }
    out
}

fn subtree_len(children: &[Vec<usize>], root: usize) -> usize {
    let mut n = 0;
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        n += 1;
        stack.extend(children[i].iter().copied());
    }
    n
}

pub fn source(names: &[String], parent: &[Option<usize>], pos: &[Vec3]) -> Option<Roles> {
    let n = names.len();
    if n < 8 {
        return None;
    }
    let plain: Vec<String> = names.iter().map(|s| plain_of(s)).collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (j, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            children[*p].push(j);
        }
    }
    let (ymin, ymax) = pos.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let leaves: Vec<usize> = (0..n).filter(|j| children[*j].is_empty() && !plain[*j].starts_with("tail") && !plain[*j].contains("end")).collect();
    let mut feet: Vec<usize> = leaves.iter().copied().filter(|j| pos[*j].y < ymin + 0.3 * (ymax - ymin)).collect();
    feet.sort_by(|a, b| pos[*a].y.partial_cmp(&pos[*b].y).unwrap_or(std::cmp::Ordering::Equal));
    feet.truncate(4);
    if feet.len() < 4 {
        return None;
    }
    let mut legs: Vec<Vec<usize>> = Vec::new();
    for &foot in &feet {
        let mut chain = vec![foot];
        let mut cur = foot;
        while let Some(p) = parent[cur] {
            chain.push(p);
            cur = p;
            if parent[cur].is_none_or(|q| children[q].len() > 1) {
                break;
            }
        }
        chain.reverse();
        if chain.len() > 4 {
            chain.drain(..chain.len() - 4);
        }
        if chain.len() < 3 {
            return None;
        }
        legs.push(chain);
    }
    let roots: Vec<Vec3> = legs.iter().map(|l| pos[l[0]]).collect();
    let centre = roots.iter().sum::<Vec3>() / 4.0;
    let head = {
        let mut best: Option<usize> = None;
        for &l in &leaves {
            if legs.iter().any(|c| c.contains(&l)) {
                continue;
            }
            if best.is_none_or(|b| pos[l].y > pos[b].y) {
                best = Some(l);
            }
        }
        best
    };
    let mut forward = head.and_then(|h| flat(pos[h] - centre).try_normalize());
    if forward.is_none() {
        let mut best = Vec3::ZERO;
        for a in &roots {
            for b in &roots {
                let d = flat(*a - *b);
                if d.length() > best.length() {
                    best = d;
                }
            }
        }
        forward = best.try_normalize();
    }
    let forward = forward?;
    let mut order: Vec<usize> = (0..4).collect();
    order.sort_by(|a, b| roots[*a].dot(forward).partial_cmp(&roots[*b].dot(forward)).unwrap_or(std::cmp::Ordering::Equal));
    let (hind, front) = ([order[0], order[1]], [order[2], order[3]]);
    let left = Vec3::Y.cross(forward);
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for (set, label) in [(front, "Front"), (hind, "Hind")] {
        for &k in &set {
            let side = if roots[k].dot(left) >= centre.dot(left) { "left" } else { "right" };
            out.push((format!("{side}{label}"), legs[k].clone()));
        }
    }
    let lca = |a: usize, b: usize| -> Option<usize> {
        let mut up = Vec::new();
        let mut cur = Some(a);
        while let Some(c) = cur {
            up.push(c);
            cur = parent[c];
        }
        let mut cur = Some(b);
        while let Some(c) = cur {
            if up.contains(&c) {
                return Some(c);
            }
            cur = parent[c];
        }
        None
    };
    let hips = lca(legs[hind[0]][0], legs[hind[1]][0])?;
    let chest = lca(legs[front[0]][0], legs[front[1]][0])?;
    let mut spine = path_between(parent, hips, chest);
    if spine.is_empty() {
        spine = vec![hips];
    }
    out.push(("spine".into(), spine.clone()));
    if let Some(h) = head {
        let from = chest;
        let neck_start = children[from].iter().copied().find(|c| under(&children, *c, h));
        if let Some(s) = neck_start {
            out.push(("neck".into(), path_between(parent, s, h)));
        }
    }
    let tail_start = children[hips].iter().copied().find(|c| plain[*c].starts_with("tail")).or_else(|| {
        children[hips].iter().copied().find(|c| !legs.iter().any(|l| l[0] == *c) && !spine.contains(c))
    });
    if let Some(t) = tail_start {
        out.push(("tail".into(), leaf_chain(&children, t)));
    }
    Some(Roles { hips, forward, chains: out })
}

pub struct TargetRoles {
    pub forward: Vec3,
    pub chains: Vec<(String, Vec<usize>)>,
}

pub fn target(doc: &Document, rest_pos: &dyn Fn(usize) -> Vec3) -> Option<TargetRoles> {
    let limbs = frg_rig::limbs(doc);
    let mut chains: Vec<(String, Vec<usize>)> = Vec::new();
    let mut fore = Vec::new();
    let mut hind = Vec::new();
    for l in &limbs {
        let label = match (l.kind, l.side) {
            (LimbKind::FrontLeg, Side::Left) => Some("leftFront"),
            (LimbKind::FrontLeg, Side::Right) => Some("rightFront"),
            (LimbKind::HindLeg, Side::Left) => Some("leftHind"),
            (LimbKind::HindLeg, Side::Right) => Some("rightHind"),
            _ => None,
        };
        if let Some(label) = label {
            if l.joints.len() >= 3 {
                if l.kind == LimbKind::FrontLeg {
                    fore.push(rest_pos(l.joints[0]));
                } else {
                    hind.push(rest_pos(l.joints[0]));
                }
                chains.push((label.into(), l.joints.clone()));
            }
        }
    }
    if fore.is_empty() || hind.is_empty() {
        return None;
    }
    let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len() as f32;
    let forward = flat(mean(&fore) - mean(&hind)).try_normalize()?;
    if let Some(l) = limbs.iter().find(|l| l.kind == LimbKind::Spine) {
        chains.push(("spine".into(), l.joints.clone()));
    }
    let mut neck: Vec<usize> = limbs.iter().filter(|l| l.kind == LimbKind::Neck).flat_map(|l| l.joints.clone()).collect();
    neck.extend(limbs.iter().filter(|l| l.kind == LimbKind::Head).flat_map(|l| l.joints.clone()));
    if !neck.is_empty() {
        chains.push(("neck".into(), neck));
    }
    if let Some(l) = limbs.iter().find(|l| l.kind == LimbKind::Tail) {
        chains.push(("tail".into(), l.joints.clone()));
    }
    Some(TargetRoles { forward, chains })
}
