use frg_core::Document;
use serde_json::{json, Value};

use crate::infl;
use crate::source::{self, Resolved};
use crate::{fail, Fail};

fn r6(x: f32) -> f64 {
    (x as f64 * 1e6).round() / 1e6
}

fn scores(doc: &Document) -> Value {
    match frg_quality::report(doc, &frg_quality::Options { rom: false, targets: frg_quality::default_targets() }) {
        Ok(r) => {
            let j = r.json();
            let sections: Vec<Value> = j["sections"].as_array().map(|a| a.iter().map(|s| json!({"id": s["id"], "status": s["status"], "score": s["score"], "value": s["value"]})).collect()).unwrap_or_default();
            json!({"score": j["score"], "sections": sections})
        }
        Err(m) => json!({"error": m}),
    }
}

struct Group {
    name: String,
    kind: String,
    joints: Vec<String>,
    vertices: usize,
    agree: usize,
    sum: f64,
    max: f32,
    max_joint: u16,
}

pub fn run(doc: &Document, args: &Value) -> Result<Value, Fail> {
    source::ready(doc)?;
    let a = source::resolve(doc, args.get("a").unwrap_or(&json!("live")))?;
    let b = source::resolve(doc, args.get("b").ok_or_else(|| fail("bad_args", "b is required: live, geometric or a candidate index"))?)?;
    let with_report = args.get("report").and_then(Value::as_bool).unwrap_or(true);
    let sk = doc.skeleton.as_ref().ok_or_else(|| fail("no_skeleton", "build or import a skeleton first"))?;
    let limbs = frg_rig::limbs(doc);
    let mut owner: Vec<Option<usize>> = vec![None; sk.joints.len()];
    for (li, l) in limbs.iter().enumerate() {
        for j in &l.joints {
            if *j < owner.len() && owner[*j].is_none() {
                owner[*j] = Some(li);
            }
        }
    }
    let mut groups: Vec<Group> = limbs
        .iter()
        .map(|l| Group { name: l.name.clone(), kind: format!("{:?}", l.kind), joints: l.joints.iter().filter_map(|j| sk.joints.get(*j).map(|x| x.name.clone())).collect(), vertices: 0, agree: 0, sum: 0.0, max: 0.0, max_joint: 0 })
        .collect();
    let (mut total, mut agree, mut sum, mut worst, mut worst_joint, mut meshes) = (0usize, 0usize, 0f64, 0f32, 0u16, Vec::new());
    for mi in 0..doc.meshes.len() {
        let (Some(wa), Some(wb)) = (a.weights[mi].as_ref(), b.weights[mi].as_ref()) else { continue };
        if wa.len() != wb.len() {
            return Err(fail("mismatch", format!("mesh {mi} differs in vertex count between the two sources")));
        }
        let mut count = 0usize;
        for v in 0..wa.len() {
            let (Some(la), Some(lb)) = (wa[v].as_ref(), wb[v].as_ref()) else { continue };
            count += 1;
            let same = la.first().map(|e| e.0) == lb.first().map(|e| e.0);
            let dist = infl::distance(la, lb);
            let (d, dj) = infl::max_diff(la, lb);
            total += 1;
            sum += dist as f64;
            if same {
                agree += 1;
            }
            if d > worst {
                worst = d;
                worst_joint = dj;
            }
            let ga = la.first().and_then(|e| owner.get(e.0 as usize).copied().flatten());
            let gb = lb.first().and_then(|e| owner.get(e.0 as usize).copied().flatten());
            let mut seen = [ga, gb];
            if gb == ga {
                seen[1] = None;
            }
            for g in seen.into_iter().flatten() {
                let gr = &mut groups[g];
                gr.vertices += 1;
                gr.sum += dist as f64;
                if same {
                    gr.agree += 1;
                }
                if d > gr.max {
                    gr.max = d;
                    gr.max_joint = dj;
                }
            }
        }
        meshes.push(json!({"mesh": mi, "vertices": count}));
    }
    if total == 0 {
        return Err(fail("mismatch", "the two sources share no skinned vertices"));
    }
    let name = |j: u16| sk.joints.get(j as usize).map_or(String::new(), |x| x.name.clone());
    groups.retain(|g| g.vertices > 0);
    groups.sort_by(|x, y| y.max.total_cmp(&x.max).then(x.name.cmp(&y.name)));
    let rows: Vec<Value> = groups
        .iter()
        .map(|g| {
            json!({
                "group": g.name,
                "kind": g.kind,
                "joints": g.joints,
                "vertices": g.vertices,
                "largest_weight_difference": r6(g.max),
                "on_joint": name(g.max_joint),
                "mean_distance": r6((g.sum / g.vertices as f64) as f32),
                "dominant_agreement_percent": (g.agree as f64 / g.vertices as f64 * 1e4).round() / 100.0,
            })
        })
        .collect();
    let mut out = json!({
        "a": a.label,
        "b": b.label,
        "meshes": meshes,
        "vertices": total,
        "dominant_agreement_percent": (agree as f64 / total as f64 * 1e4).round() / 100.0,
        "mean_distance": r6((sum / total as f64) as f32),
        "largest_weight_difference": r6(worst),
        "on_joint": name(worst_joint),
        "groups": rows,
        "source_a": a.info,
        "source_b": b.info,
    });
    if with_report {
        let side = |r: &Resolved| scores(r.scoring.as_ref().unwrap_or(doc));
        out["report"] = json!({"a": side(&a), "b": side(&b)});
    }
    Ok(out)
}
