use std::collections::BTreeMap;

use frg_raster::ViewIn;
use glam::{Mat4, Vec3};
use serde_json::{json, Value};

use crate::{Command, CommandError, Group, Session, READ, WRITE};

fn bad(m: impl Into<String>) -> CommandError {
    CommandError::new("bad_args", m)
}

fn failed(m: impl Into<String>) -> CommandError {
    CommandError::new("face_ai_failed", m)
}

fn floats(v: &Value, n: usize, what: &str) -> Result<Vec<f32>, CommandError> {
    let list = v.as_array().filter(|l| l.len() == n).ok_or_else(|| bad(format!("{what} must be an array of {n} numbers")))?;
    list.iter().map(|x| x.as_f64().filter(|f| f.is_finite()).map(|f| f as f32).ok_or_else(|| bad(format!("{what} must hold finite numbers")))).collect()
}

fn forward_of(a: &Value) -> Result<Vec3, CommandError> {
    match a.get("forward").filter(|v| !v.is_null()) {
        None => Ok(Vec3::Z),
        Some(v) => {
            let f = floats(v, 3, "forward")?;
            Vec3::new(f[0], f[1], f[2]).try_normalize().ok_or_else(|| bad("forward must not be zero"))
        }
    }
}

fn views_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "count": {"type": "integer", "description": "Number of views, 3 to 5: front, left34, right34, then up and down. Default 3."},
            "size": {"type": "integer", "description": "Square image size in pixels, 128 to 1024. Default 512."},
            "forward": {"type": "array", "description": "Direction the character faces, default [0, 0, 1]."}
        },
        "required": [],
        "additionalProperties": false
    })
}

fn views(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let count = a.get("count").and_then(Value::as_u64).unwrap_or(3);
    let size = a.get("size").and_then(Value::as_u64).unwrap_or(512);
    if !(3..=5).contains(&count) {
        return Err(bad("count must be 3 to 5"));
    }
    if !(128..=1024).contains(&size) {
        return Err(bad("size must be 128 to 1024"));
    }
    let forward = forward_of(a)?;
    let scene = frg_raster::build(&s.doc, forward).map_err(failed)?;
    let mut out = Vec::new();
    for camera in frg_raster::cameras(&scene, count as usize, size as u32) {
        let rgb = frg_raster::render(&scene, &camera);
        let png = frg_raster::encode_rgb(camera.width, camera.height, &rgb);
        out.push(json!({"name": camera.name, "width": camera.width, "height": camera.height, "png": frg_raster::base64_encode(&png), "camera": camera.json()}));
    }
    Ok(json!({
        "views": out,
        "coordinates": "points are [u, v] in 0..1 with the origin at the top left, as MediaPipe reports them",
        "head": {"center": scene.center.to_array(), "height": scene.height, "forward": scene.forward.to_array(), "parts": scene.parts, "triangles": scene.tris.len()}
    }))
}

fn fuse_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "views": {"type": "array", "description": "Per view: {\"camera\": {\"view\": [16], \"proj\": [16]} as returned by face.views, \"points\": {\"<MediaPipe index>\": [u, v]}} with u and v in 0..1 from the top left."},
            "forward": {"type": "array", "description": "Direction the character faces, default [0, 0, 1]. Must match the face.views call."},
            "dry_run": {"type": "boolean", "description": "Report the fused landmarks without storing them."}
        },
        "required": ["views"],
        "additionalProperties": false
    })
}

fn view_in(v: &Value) -> Result<ViewIn, CommandError> {
    let cam = v.get("camera").ok_or_else(|| bad("each view needs a camera"))?;
    let mat = |key: &str| -> Result<Mat4, CommandError> {
        let m = floats(cam.get(key).unwrap_or(&Value::Null), 16, key)?;
        Ok(Mat4::from_cols_array(&m.try_into().unwrap_or([0.0; 16])))
    };
    let mut points = BTreeMap::new();
    for (k, p) in v.get("points").and_then(Value::as_object).ok_or_else(|| bad("each view needs a points object"))? {
        let index: usize = k.parse().map_err(|_| bad(format!("point key {k} is not a MediaPipe index")))?;
        let uv = floats(p, 2, "a point")?;
        points.insert(index, [uv[0], uv[1]]);
    }
    Ok(ViewIn { view: mat("view")?, proj: mat("proj")?, points })
}

fn fuse(s: &mut Session, a: &Value) -> Result<Value, CommandError> {
    let list = a.get("views").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or_else(|| bad("views must be a non-empty array"))?;
    let views: Vec<ViewIn> = list.iter().map(view_in).collect::<Result<_, _>>()?;
    let scene = frg_raster::build(&s.doc, forward_of(a)?).map_err(failed)?;
    let fused = frg_raster::fuse(&scene, &views);
    if fused.is_empty() {
        return Err(failed("no landmark could be cast back onto the mesh"));
    }
    let wanted: Vec<&str> = frg_raster::table().iter().map(|t| t.name).chain(frg_raster::eye_centres().iter().map(|e| e.0)).collect();
    let missing: Vec<&str> = wanted.into_iter().filter(|n| !fused.iter().any(|f| f.name == *n)).collect();
    let dry = a.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
    if !dry {
        let pts: Vec<(String, [f32; 3], f32, &str)> = fused.iter().map(|f| (f.name.to_string(), f.p, f.confidence, "mediapipe")).collect();
        let mut next = s.doc.clone();
        frg_face::set_landmarks(&mut next, &pts);
        next.dirty = true;
        s.replace("AI face landmarks", next);
    }
    let rows: Vec<Value> = fused.iter().map(|f| json!({"name": f.name, "p": f.p, "confidence": f.confidence, "views": f.views, "spread": f.spread})).collect();
    Ok(json!({"landmarks": rows, "count": rows.len(), "missing": missing, "stored": !dry}))
}

pub(crate) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "face.views",
            mcp: "face_views",
            group: Group::Face,
            label: "Render Head Views",
            description: "Renders the head with a software rasterizer from the front, three-quarter left and right, and optionally up and down. Returns base64 PNGs and the camera matrices; nothing changes.",
            keys: &[],
            hints: READ,
            schema: views_schema,
            run: views,
        },
        Command {
            id: "face.landmarks.fuse",
            mcp: "face_landmarks_fuse",
            group: Group::Face,
            label: "Fuse AI Landmarks",
            description: "Casts MediaPipe 2D landmarks from several face.views renders back onto the head mesh, fuses them by robust median, maps the 478 indices to the FormRig landmark names and stores them with source mediapipe.",
            keys: &[],
            hints: WRITE,
            schema: fuse_schema,
            run: fuse,
        },
    ]
}
