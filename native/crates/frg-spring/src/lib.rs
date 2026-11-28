mod auto;
mod bake;
mod chain;
mod grid;
mod jiggle;
mod model;
mod part;
mod physbones;
mod sim;
mod skelops;

use frg_core::Document;
use serde_json::{json, Value};

pub use auto::auto_colliders;
pub use bake::{bake, BakeOpts, Baked};
pub use chain::{add_chain, add_collider, remove_chain, remove_collider, set_chain, Overrides, SetChain};
pub use grid::{add_grid, fit as fit_grid, from_part as grid_from_part, grid_links, remove_grid, GridOpts};
pub use jiggle::{add as add_jiggle, remove as remove_jiggle, JiggleOpts, PRESETS as JIGGLE_PRESETS};
pub use model::{load, store, validate, Collider, Config, Grid, Group, Jiggle, JointDef, Shape, Spring, BUILD_KEY, KEY};
pub use part::{find_part, from_part, Opts, Part};
pub use physbones::physbones;
pub use sim::{Driven, Sim};

pub fn state(doc: &Document) -> Value {
    let cfg = load(doc);
    let names = model::joint_names(doc);
    let built = doc.ext.get(BUILD_KEY).cloned().unwrap_or(Value::Null);
    let problem = validate(doc, &cfg).err();
    let chains: Vec<Value> = cfg
        .springs
        .iter()
        .map(|s| {
            let index = |n: &str| names.iter().position(|x| x == n);
            json!({
                "name": s.name,
                "joints": s.joints.iter().map(|j| json!({"joint": j.joint, "index": index(&j.joint)})).collect::<Vec<_>>(),
                "driven": s.joints.len().saturating_sub(1),
                "center": s.center,
                "from_part": built.get(&s.name).cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    json!({
        "colliders": cfg.colliders,
        "colliderGroups": cfg.collider_groups,
        "springs": cfg.springs,
        "grids": cfg
            .grids
            .iter()
            .map(|g| {
                let (per_level, levels, links) = grid_links(&cfg, g);
                json!({"name": g.name, "chains": g.chains, "loop": g.closed && g.chains.len() >= 3, "stiffness": g.stiffness, "iterations": g.iterations, "links": links, "links_per_level": per_level, "levels": levels})
            })
            .collect::<Vec<_>>(),
        "jiggle": cfg.jiggle,
        "chains": chains,
        "counts": {"springs": cfg.springs.len(), "colliders": cfg.colliders.len(), "groups": cfg.collider_groups.len(), "driven_joints": cfg.springs.iter().map(|s| s.joints.len().saturating_sub(1)).sum::<usize>(), "grids": cfg.grids.len(), "jiggle": cfg.jiggle.len()},
        "valid": problem.is_none(),
        "problem": problem,
    })
}
