use std::path::{Component, Path, PathBuf};

use frg_motion::{Clip, Entry, Index, NameMap, Performer};
use serde_json::{json, Value};

const RECORD: &str = include_str!("../../../form3d-motion.json");
pub const ENV_PACK: &str = "FORMRIG_MOTION_PACK";
pub const ENV_DATA: &str = "FORMRIG_DATA_DIR";
pub const ADDON: &str = "motion";
pub const INDEX_FILE: &str = "index.f3midx";
pub const NOTICE_FILE: &str = "NOTICE.md";

pub fn record() -> Value {
    serde_json::from_str(RECORD).unwrap_or(Value::Null)
}

pub fn version() -> String {
    record().get("version").and_then(Value::as_str).unwrap_or_default().to_string()
}

pub fn folder_name() -> String {
    format!("form3d-motion-{}", version())
}

pub fn data_dir() -> PathBuf {
    let given = std::env::var(ENV_DATA).unwrap_or_default();
    let given = given.trim();
    let home = || std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    if given.is_empty() {
        return home().join("Formrig");
    }
    match given.strip_prefix('~') {
        Some(rest) => home().join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(given),
    }
}

pub fn default_root() -> PathBuf {
    let given = std::env::var(ENV_PACK).unwrap_or_default();
    if !given.trim().is_empty() {
        return PathBuf::from(given.trim());
    }
    data_dir().join("addons").join(ADDON).join(folder_name())
}

pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = Path::new(relative);
    let plain = !relative.is_empty() && !relative.contains('\\') && rel.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain {
        return Err(format!("the pack names a path outside itself: {relative}"));
    }
    Ok(root.join(rel))
}

#[derive(Debug)]
pub enum Opened {
    Missing(PathBuf),
    Broken(String),
}

impl Opened {
    pub fn message(&self) -> String {
        match self {
            Opened::Missing(root) => format!("the motion library is not installed (looked in {}); install the Motion library add-on or run ./formrig motion fetch", root.display()),
            Opened::Broken(text) => text.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pack {
    pub root: PathBuf,
    pub index: Index,
    maps: Vec<(String, NameMap)>,
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub query: String,
    pub category: Option<String>,
    pub performer: Option<Performer>,
    pub root_motion: Option<String>,
    pub offset: usize,
    pub limit: usize,
}

pub fn performer_name(p: Performer) -> &'static str {
    match p {
        Performer::Unknown => "unknown",
        Performer::Female => "female",
        Performer::Male => "male",
    }
}

pub fn performer_from(text: &str) -> Option<Performer> {
    match text {
        "unknown" => Some(Performer::Unknown),
        "female" => Some(Performer::Female),
        "male" => Some(Performer::Male),
        _ => None,
    }
}

pub fn entry_json(e: &Entry) -> Value {
    json!({"name": e.name, "category": e.category, "performer": performer_name(e.performer), "root_motion": e.root_motion.as_str(), "fps": e.fps, "frames": e.frames, "seconds": e.seconds})
}

pub fn installed(root: &Path) -> bool {
    root.join(INDEX_FILE).is_file()
}

impl Pack {
    pub fn open(given: Option<&str>) -> Result<Pack, Opened> {
        let root = match given.map(str::trim).filter(|g| !g.is_empty()) {
            Some(g) => PathBuf::from(g),
            None => default_root(),
        };
        if !installed(&root) {
            return Err(Opened::Missing(root));
        }
        let bytes = std::fs::read(root.join(INDEX_FILE)).map_err(|e| Opened::Broken(format!("could not read the pack index: {e}")))?;
        let index = Index::from_bytes(&bytes).map_err(|e| Opened::Broken(format!("the pack index is not valid: {e}")))?;
        let mut maps: Vec<(String, NameMap)> = Vec::new();
        for entry in &index.entries {
            if maps.iter().any(|(file, _)| *file == entry.map) {
                continue;
            }
            let path = safe_join(&root, &entry.map).map_err(Opened::Broken)?;
            let bytes = std::fs::read(&path).map_err(|e| Opened::Broken(format!("could not read {}: {e}", entry.map)))?;
            let map = NameMap::from_bytes(&bytes).map_err(|e| Opened::Broken(format!("{} is not a valid name map: {e}", entry.map)))?;
            maps.push((entry.map.clone(), map));
        }
        Ok(Pack { root, index, maps })
    }

    pub fn entry(&self, name: &str) -> Result<&Entry, String> {
        self.index.find(name).ok_or_else(|| format!("the motion library has no clip named {name}"))
    }

    pub fn map_of(&self, entry: &Entry) -> Result<&NameMap, String> {
        self.maps.iter().find(|(file, _)| *file == entry.map).map(|(_, m)| m).ok_or_else(|| format!("no name map {} in the pack", entry.map))
    }

    pub fn clip(&self, entry: &Entry) -> Result<Clip, String> {
        let path = safe_join(&self.root, &entry.path)?;
        let bytes = std::fs::read(&path).map_err(|e| format!("could not read {}: {e}", entry.path))?;
        Clip::from_bytes(&bytes).map_err(|e| format!("{} is not a valid clip: {e}", entry.path))
    }

    pub fn filtered(&self, f: &Filter) -> (usize, Vec<&Entry>) {
        let words: Vec<String> = f.query.split_whitespace().map(|w| w.to_lowercase()).collect();
        let hits: Vec<&Entry> = self
            .index
            .entries
            .iter()
            .filter(|e| f.category.as_deref().is_none_or(|c| e.category == c))
            .filter(|e| f.performer.is_none_or(|p| e.performer == p))
            .filter(|e| f.root_motion.as_deref().is_none_or(|r| e.root_motion.as_str() == r))
            .filter(|e| {
                let name = e.name.to_lowercase();
                words.iter().all(|w| name.contains(w.as_str()))
            })
            .collect();
        let total = hits.len();
        let page: Vec<&Entry> = hits.into_iter().skip(f.offset).take(if f.limit == 0 { usize::MAX } else { f.limit }).collect();
        (total, page)
    }

    pub fn notice(&self) -> String {
        std::fs::read_to_string(self.root.join(NOTICE_FILE)).unwrap_or_default()
    }
}
