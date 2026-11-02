use frg_lipsync::{basic, clip, map, wav, Cue, Track};
use serde_json::{json, Value};

use crate::{args, no_args, Command, CommandError, Group, Session, READ, WRITE};

const WAV_LIMIT: u64 = 512 * 1024 * 1024;

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn basic_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "wav": {"type": "string", "description": "Absolute path of a 16, 24 or 32 bit PCM or 32 or 64 bit float WAV file."}
        },
        "required": ["wav"],
        "additionalProperties": false
    })
}

fn apply_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "cues": {"type": "array", "description": "Mouth cues [{start, end, value}] in seconds. value is a Rhubarb shape (A to H, X) or a viseme name from the mappings."},
            "name": {"type": "string", "description": "Clip name, default Lip sync."},
            "fps": {"type": "number", "description": "Key rate of the morph track, 1 to 240, default 30."},
            "smoothing": {"type": "number", "description": "Seconds taken to blend between two cues, 0 to 0.5, default 0.06."},
            "jaw": {"type": "object", "description": "Optional loudness envelope {hop, values} from lipsync.basic; scales the jawOpen weight between 0.5 and 1."},
            "audio": {"type": "string", "description": "Absolute path of the audio the cues came from, kept in the lip sync track."},
            "source": {"type": "string", "enum": ["rhubarb", "basic", "audio2face"], "description": "Where the cues came from, default rhubarb."},
            "offset": {"type": "number", "description": "Seconds the audio starts after the clip start, default 0."}
        },
        "required": ["cues"],
        "additionalProperties": false
    })
}

fn basic_run(_: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let path = args::file_path(a, "wav", None)?;
    let meta = std::fs::metadata(&path).map_err(|e| CommandError::new("not_found", format!("cannot read {path}: {e}")))?;
    if meta.len() > WAV_LIMIT {
        return Err(bad("the WAV file is larger than 512 MB"));
    }
    let bytes = std::fs::read(&path).map_err(|e| CommandError::new("io", format!("cannot read {path}: {e}")))?;
    let audio = wav::read_wav(&bytes).map_err(|e| CommandError::new("bad_audio", e))?;
    let out = basic::analyze(&audio);
    Ok(json!({
        "cues": out.cues,
        "jaw": {"hop": basic::HOP, "values": out.jaw},
        "duration": out.duration,
        "rate": audio.rate,
        "audio": path,
        "source": "basic"
    }))
}

fn cues_of(a: &Value) -> Result<Vec<Cue>, CommandError> {
    let raw = a.get("cues").ok_or_else(|| bad("cues is required"))?;
    let list = raw.get("mouthCues").unwrap_or(raw);
    serde_json::from_value(list.clone()).map_err(|e| bad(format!("cues must be [{{start, end, value}}]: {e}")))
}

fn number(a: &Value, key: &str, lo: f64, hi: f64, default: f64) -> Result<f32, CommandError> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(default as f32),
        Some(v) => {
            let x = v.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi).ok_or_else(|| bad(format!("{key} must be a number between {lo} and {hi}")))?;
            Ok(x as f32)
        }
    }
}

fn unique(s: &Session, name: &str) -> String {
    let taken = |n: &str| s.doc.clips.iter().any(|c| c.name == n);
    if !taken(name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} {n}")).find(|c| !taken(c)).unwrap_or_else(|| name.to_string())
}

fn apply_run(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let cues = cues_of(a)?;
    let fps = number(a, "fps", 1.0, 240.0, 30.0)?;
    let smoothing = number(a, "smoothing", 0.0, 0.5, 0.06)?;
    let offset = number(a, "offset", -3600.0, 3600.0, 0.0)?;
    let source = a.get("source").and_then(Value::as_str).unwrap_or("rhubarb").to_string();
    let audio = if a.get("audio").is_some() { args::file_path(a, "audio", None)? } else { String::new() };
    let jaw: Option<(f32, Vec<f32>)> = match a.get("jaw") {
        None | Some(Value::Null) => None,
        Some(j) => {
            let hop = j.get("hop").and_then(Value::as_f64).filter(|h| *h > 0.0 && *h <= 1.0).ok_or_else(|| bad("jaw.hop must be a number above 0 and at most 1"))? as f32;
            let values = j.get("values").and_then(Value::as_array).ok_or_else(|| bad("jaw.values must be an array of numbers"))?;
            Some((hop, values.iter().map(|v| v.as_f64().unwrap_or(0.0).clamp(0.0, 1.0) as f32).collect()))
        }
    };
    let base = a.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Lip sync");
    let name = unique(s, base);
    let maps = map::resolve(&s.doc).map_err(|e| CommandError::new("bad_mappings", e))?;
    let options = clip::Options { name: name.clone(), fps, smoothing, jaw: jaw.as_ref().map(|(h, v)| (*h, v.as_slice())) };
    let built = clip::build(&s.doc, &cues, &options, &maps).map_err(|e| CommandError::new("lipsync_failed", e))?;
    let mut next = s.doc.clone();
    let index = next.clips.len();
    let keys = built.clip.morphs.first().map(|m| m.times.len()).unwrap_or(0);
    let duration = built.clip.duration;
    next.clips.push(built.clip);
    let mut tracks = frg_lipsync::tracks(&next);
    tracks.push(Track { clip: index, name: name.clone(), audio, offset, source, cues });
    frg_lipsync::store(&mut next, &tracks);
    next.dirty = true;
    s.replace("Lip sync", next);
    Ok(json!({"clip": index, "name": name, "duration": duration, "keys": keys, "meshes": built.meshes, "driven": built.driven, "missing": built.missing}))
}

fn state_run(s: &mut Session, _: &Value) -> Result<Value, CommandError> {
    let maps = map::resolve(&s.doc).map_err(|e| CommandError::new("bad_mappings", e))?;
    let tracks: Vec<Value> = frg_lipsync::tracks(&s.doc)
        .into_iter()
        .map(|t| {
            let clip = s.doc.clips.iter().position(|c| c.name == t.name).or(Some(t.clip).filter(|c| t.name.is_empty() && *c < s.doc.clips.len()));
            json!({"clip": clip, "name": t.name, "audio": t.audio, "offset": t.offset, "source": t.source, "cues": t.cues})
        })
        .collect();
    let meshes: Vec<usize> = s.doc.meshes.iter().enumerate().filter(|(_, m)| m.morphs.iter().any(|x| x.name == "jawOpen")).map(|(i, _)| i).collect();
    Ok(json!({
        "tracks": tracks,
        "face_meshes": meshes,
        "ready": !meshes.is_empty(),
        "shapes": maps.rhubarb.keys().collect::<Vec<_>>(),
        "visemes": maps.visemes.keys().collect::<Vec<_>>()
    }))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "lipsync.basic",
            mcp: "lipsync_basic",
            group: Group::Face,
            label: "Basic Lip Sync Cues",
            description: "Read a WAV file and make mouth cues from its loudness and spectrum: closed (A), open (C, D), spread (B), rounded (E, F) and rest (X), plus a jaw loudness envelope. Needs no add-on. Read only: pass the cues to lipsync.apply.",
            keys: &[],
            hints: READ,
            schema: basic_schema,
            run: basic_run,
        },
        Command {
            id: "lipsync.apply",
            mcp: "lipsync_apply",
            group: Group::Face,
            label: "Apply Lip Sync",
            description: "Create a clip whose morph tracks drive the face shapes from mouth cues, through the Rhubarb to viseme to ARKit mappings (a project may override them in ext face_mappings, and viseme expressions in ext expressions win). Records the cues and audio in ext lipsync. Returns the clip index, driven shapes and any shape names the face lacks.",
            keys: &[],
            hints: WRITE,
            schema: apply_schema,
            run: apply_run,
        },
        Command {
            id: "lipsync.state",
            mcp: "lipsync_state",
            group: Group::Face,
            label: "Lip Sync State",
            description: "List the lip sync tracks (clip, audio, offset, source, cues), the meshes that carry jawOpen and the mouth shape and viseme names the mappings know.",
            keys: &[],
            hints: READ,
            schema: no_args,
            run: state_run,
        },
    ]
}
