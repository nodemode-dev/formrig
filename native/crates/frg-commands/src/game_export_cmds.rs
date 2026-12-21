use frg_gameexport::Options;
use serde_json::{json, Value};

use crate::{args, Command, CommandError, Group, Session, DESTROY, READ};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn options_schema() -> Value {
    json!({
        "clips": {"type": ["array", "string"], "items": {"type": ["string", "integer"]}, "description": "Clips of the document to write as animations of the game skeleton: names or indices from anim.list, or the word all. Default none."},
        "fps": {"type": "number", "description": "Sample rate of the written animations, 1 to 240 (default 30)."},
        "morphs": {"type": "boolean", "description": "Write the morph targets, sparse (default true)."},
        "morph_epsilon": {"type": "number", "description": "Morph deltas shorter than this many metres count as zero and are not stored (default 0.000001)."},
        "keep_pose": {"type": "boolean", "description": "Write the character in the pose the document holds instead of its bind pose (default false)."},
        "textures": {"type": "boolean", "description": "Carry PNG and JPEG images of the document's materials into the file (default true)."}
    })
}

fn plan_schema() -> Value {
    json!({"type": "object", "properties": options_schema(), "additionalProperties": false})
}

fn run_schema() -> Value {
    let mut properties = options_schema();
    properties["path"] = json!({"type": "string", "description": "Absolute path to write; it must end in .glb."});
    properties["overwrite"] = args::overwrite_schema();
    json!({"type": "object", "properties": properties, "required": ["path"], "additionalProperties": false})
}

fn options(s: &Session, a: &Value) -> Result<Options, CommandError> {
    let mut o = Options::default();
    match a.get("clips").filter(|v| !v.is_null()) {
        None => {}
        Some(Value::String(word)) if word.trim().eq_ignore_ascii_case("all") => o.clips = (0..s.doc.clips.len()).collect(),
        Some(Value::String(_)) => return Err(bad("clips must be a list of clip names or indices, or the word all")),
        Some(Value::Array(list)) => {
            for item in list {
                let index = match item {
                    Value::String(name) => s.doc.clips.iter().position(|c| c.name == *name).ok_or_else(|| bad(format!("no clip named {name}; see anim.list")))?,
                    other => other.as_u64().map(|i| i as usize).filter(|i| *i < s.doc.clips.len()).ok_or_else(|| bad("a clip index is out of range; see anim.list"))?,
                };
                if !o.clips.contains(&index) {
                    o.clips.push(index);
                }
            }
        }
        Some(_) => return Err(bad("clips must be a list of clip names or indices, or the word all")),
    }
    if let Some(v) = a.get("fps").filter(|v| !v.is_null()) {
        o.fps = v.as_f64().filter(|x| (1.0..=240.0).contains(x)).ok_or_else(|| bad("fps must be a number from 1 to 240"))? as f32;
    }
    if let Some(v) = a.get("morph_epsilon").filter(|v| !v.is_null()) {
        o.morph_epsilon = v.as_f64().filter(|x| (0.0..=0.01).contains(x)).ok_or_else(|| bad("morph_epsilon must be a number from 0 to 0.01"))? as f32;
    }
    for (key, slot) in [("morphs", &mut o.morphs), ("keep_pose", &mut o.keep_pose), ("textures", &mut o.textures)] {
        if let Some(v) = a.get(key).filter(|v| !v.is_null()) {
            *slot = v.as_bool().ok_or_else(|| bad(format!("{key} must be true or false")))?;
        }
    }
    Ok(o)
}

fn guard(s: &Session) -> Result<(), CommandError> {
    if s.doc.skeleton.as_ref().is_none_or(|k| k.joints.is_empty()) {
        return Err(CommandError::new("no_skeleton", "a game export needs a skeleton; import a rigged character first"));
    }
    Ok(())
}

fn plan(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    guard(s)?;
    let o = options(s, a)?;
    let built = frg_gameexport::build(&s.doc, &o).map_err(|e| CommandError::new("game_export_failed", e))?;
    let mut out = built.report;
    out["written"] = json!(false);
    Ok(out)
}

fn run(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    guard(s)?;
    let path = args::file_path(a, "path", Some("glb"))?;
    args::may_replace(a, &path)?;
    let o = options(s, a)?;
    let built = frg_gameexport::build(&s.doc, &o).map_err(|e| CommandError::new("game_export_failed", e))?;
    args::write_atomic(&path, &built.bytes)?;
    let mut out = built.report;
    out["written"] = json!(true);
    out["path"] = json!(path);
    Ok(out)
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "export.game.plan",
            mcp: "export_game_plan",
            group: Group::Export,
            label: "Plan Game Export",
            description: "Read only. Builds the game GLB in memory and reports what it holds without writing it: the joints kept on the reduced humanoid skeleton (55 at most, in the anatomical names Unity and Unreal map by themselves) with the character's joint behind each, how many joints were merged and which required humanoid joints are missing, the largest influence count per mesh before and after the reduction to 4 influences, the morph targets and how sparse they are, the clips written as animations, materials, images carried, the size in bytes and warnings. The open document is never changed.",
            keys: &[],
            hints: READ,
            schema: plan_schema,
            run: plan,
        },
        Command {
            id: "export.game.run",
            mcp: "export_game_run",
            group: Group::Export,
            label: "Export For Games",
            description: "Write a game GLB of the open document with form3d's export: the skeleton reduced to the humanoid joints games read (merged joints' skin weights go to the nearest kept ancestor), every vertex on at most 4 joints whose weights sum to 1, sparse morph targets, the pose or the bind pose, materials with their PNG and JPEG images, and chosen clips as animations. Returns the same report as export.game.plan plus the path. The open document is never changed. An existing file is refused unless overwrite is true.",
            keys: &[],
            hints: DESTROY,
            schema: run_schema,
            run,
        },
    ]
}
