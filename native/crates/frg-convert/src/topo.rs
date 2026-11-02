use frg_core::Document;
use glam::Vec3;

use crate::detect::Slots;
use crate::tables;

struct Tree {
    kids: Vec<Vec<usize>>,
    size: Vec<usize>,
    pos: Vec<Vec3>,
}

fn build(doc: &Document) -> Option<Tree> {
    let sk = doc.skeleton.as_ref()?;
    let n = sk.joints.len();
    let world = doc.world_matrices();
    let pos: Vec<Vec3> = sk.joints.iter().map(|j| world.get(j.node).map_or(Vec3::ZERO, |m| m.w_axis.truncate())).collect();
    let mut kids = vec![Vec::new(); n];
    for (i, j) in sk.joints.iter().enumerate() {
        if let Some(p) = j.parent.filter(|p| *p < n && *p != i) {
            kids[p].push(i);
        }
    }
    let mut size = vec![1usize; n];
    let mut order: Vec<usize> = (0..n).collect();
    let depth: Vec<usize> = (0..n).map(|i| depth_of(sk, i)).collect();
    if depth.iter().any(|d| *d > n) {
        return None;
    }
    order.sort_by_key(|i| std::cmp::Reverse(depth[*i]));
    for i in order {
        if let Some(p) = sk.joints[i].parent.filter(|p| *p < n && *p != i) {
            size[p] += size[i];
        }
    }
    Some(Tree { kids, size, pos })
}

impl Tree {
    fn heaviest(&self, j: usize, filter: impl Fn(usize) -> bool) -> Option<usize> {
        self.kids[j].iter().copied().filter(|k| filter(*k)).max_by_key(|k| self.size[*k])
    }

    fn follow(&self, start: usize, filter: impl Fn(usize, usize) -> bool, limit: usize, stop_at_split: usize) -> Vec<usize> {
        let mut v = vec![start];
        let mut cur = start;
        while v.len() < limit && self.kids[cur].len() < stop_at_split {
            let Some(k) = self.heaviest(cur, |k| filter(cur, k)) else { break };
            v.push(k);
            cur = k;
        }
        v
    }
}

pub(crate) fn fill(doc: &Document, slots: &mut Slots) {
    let Some(t) = build(doc) else { return };
    let n = t.kids.len();
    let eps = 1e-4;
    let hips = if let Some(&h) = slots.used.get("hips") {
        Some(h)
    } else {
        (0..n)
            .filter(|j| t.kids[*j].len() >= 3)
            .filter(|j| {
                let down = t.kids[*j].iter().filter(|k| t.pos[**k].y < t.pos[*j].y - eps).count();
                let up = t.kids[*j].iter().filter(|k| t.pos[**k].y > t.pos[*j].y + eps).count();
                down >= 2 && up >= 1
            })
            .min_by_key(|j| (doc.skeleton.as_ref().map_or(0, |s| depth_of(s, *j)), *j))
    };
    let Some(h) = hips else { return };
    slots.put("hips", h, 0.4, "topology");
    let hp = t.pos[h];

    let mut downs: Vec<usize> = t.kids[h].iter().copied().filter(|k| t.pos[*k].y < hp.y - eps).collect();
    downs.sort_by_key(|k| std::cmp::Reverse(t.size[*k]));
    downs.truncate(2);
    if downs.len() == 2 && (t.pos[downs[0]].x - hp.x) * (t.pos[downs[1]].x - hp.x) < 0.0 {
        for d in downs {
            let side = if t.pos[d].x > hp.x { "left" } else { "right" };
            let chain = t.follow(d, |p, k| t.pos[k].y < t.pos[p].y + eps, 6, 3);
            for (i, part) in ["UpperLeg", "LowerLeg", "Foot", "Toes"].iter().enumerate() {
                if let Some(j) = chain.get(i) {
                    slots.put(&format!("{side}{part}"), *j, 0.4, "topology");
                }
            }
        }
    }

    let Some(first) = t.heaviest(h, |k| t.pos[k].y > hp.y + eps) else { return };
    let spine = t.follow(first, |p, k| t.pos[k].y > t.pos[p].y - eps, 12, 3);
    let top = *spine.last().unwrap_or(&first);
    for (i, slot) in tables::chain_slots("spine", spine.len()).iter().enumerate() {
        if !slot.is_empty() {
            slots.put(slot, spine[i], 0.4, "topology");
        }
    }
    if t.kids[top].len() < 3 {
        return;
    }
    let mut ups: Vec<usize> = t.kids[top].clone();
    ups.sort_by(|a, b| (t.pos[*b].x - hp.x).abs().partial_cmp(&(t.pos[*a].x - hp.x).abs()).unwrap_or(std::cmp::Ordering::Equal));
    let arms: Vec<usize> = ups.iter().copied().take(2).collect();
    let neck_start = ups.iter().copied().filter(|k| !arms.contains(k)).max_by(|a, b| (t.pos[*a].y).partial_cmp(&t.pos[*b].y).unwrap_or(std::cmp::Ordering::Equal));
    if arms.len() == 2 && (t.pos[arms[0]].x - hp.x) * (t.pos[arms[1]].x - hp.x) < 0.0 {
        for a in arms {
            let side = if t.pos[a].x > hp.x { "left" } else { "right" };
            let chain = t.follow(a, |_, _| true, 8, 3);
            let names = ["Shoulder", "UpperArm", "LowerArm", "Hand"];
            if chain.len() >= 3 {
                let first_name = 4usize.saturating_sub(chain.len().min(4));
                let tail = &chain[chain.len().saturating_sub(4)..];
                for (k, j) in tail.iter().enumerate() {
                    slots.put(&format!("{side}{}", names[first_name + k]), *j, 0.4, "topology");
                }
            }
        }
    }
    if let Some(ns) = neck_start {
        let chain = t.follow(ns, |_, _| true, 6, 2);
        let head_at = chain.iter().position(|j| t.kids[*j].len() >= 2).unwrap_or(if chain.len() >= 3 { 1 } else { 0 });
        slots.put("head", chain[head_at], 0.4, "topology");
        if head_at > 0 {
            slots.put("neck", chain[0], 0.4, "topology");
        }
    }
}

fn depth_of(sk: &frg_core::Skeleton, j: usize) -> usize {
    let mut d = 0;
    let mut at = sk.joints[j].parent;
    while let Some(p) = at {
        d += 1;
        if d > sk.joints.len() {
            break;
        }
        at = sk.joints.get(p).and_then(|x| x.parent);
    }
    d
}
