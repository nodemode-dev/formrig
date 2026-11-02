use std::path::{Path, PathBuf};

use frg_anim::Motion;

const MAX_MOTION: u64 = 256 * 1024 * 1024;
const SOURCE_FPS: f32 = 120.0;
const CLIP_FPS: f32 = 30.0;

fn extension(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn stem_of(p: &Path) -> String {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string()
}

fn sibling_skeleton(amc: &Path) -> Result<PathBuf, String> {
    let dir = amc.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let stem = stem_of(amc);
    let entries = std::fs::read_dir(dir).map_err(|e| format!("could not read {}: {e}", dir.display()))?;
    let asfs: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| extension(p) == "asf").collect();
    let named = |wanted: &str| asfs.iter().find(|p| stem_of(p).eq_ignore_ascii_case(wanted));
    named(&stem)
        .or_else(|| stem.split_once('_').and_then(|(subject, _)| named(subject)))
        .or_else(|| if asfs.len() == 1 { asfs.first() } else { None })
        .cloned()
        .ok_or_else(|| format!("no .asf skeleton beside {}; give it as the asf argument", amc.display()))
}

fn read_text(p: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(p).map_err(|e| format!("could not read {}: {e}", p.display()))?;
    if !meta.is_file() || meta.len() > MAX_MOTION {
        return Err(format!("{} is not a regular file under 256 MB", p.display()));
    }
    let bytes = std::fs::read(p).map_err(|e| format!("could not read {}: {e}", p.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn read(path: &str, companion: Option<&str>, fps: Option<f32>) -> Result<Vec<Motion>, String> {
    let given = Path::new(path);
    let other = companion.map(PathBuf::from);
    let (asf, amc) = match (extension(given).as_str(), other) {
        ("asf", Some(c)) => (given.to_path_buf(), c),
        ("asf", None) => return Err("an ASF file holds the skeleton only; give the AMC motion file as well (path the .amc, asf the skeleton)".into()),
        (_, Some(c)) => (c, given.to_path_buf()),
        (_, None) => (sibling_skeleton(given)?, given.to_path_buf()),
    };
    if extension(&asf) != "asf" || extension(&amc) != "amc" {
        return Err("a CMU clip is one .asf skeleton and one .amc motion".into());
    }
    if let Some(rate) = fps {
        if !(rate.is_finite() && rate > 0.0) {
            return Err("fps must be a positive number".into());
        }
    }
    let name = stem_of(&amc);
    let source = amc.file_name().and_then(|f| f.to_str()).unwrap_or(&name).to_string();
    let motion = frg_anim::parse_acclaim(&read_text(&asf)?, &read_text(&amc)?, &name, &source, fps.unwrap_or(SOURCE_FPS), CLIP_FPS)?;
    Ok(vec![motion])
}
