use std::sync::OnceLock;

use serde_json::Value;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ENGINE_PACK: &str = "form3d";
const RECORD: &str = include_str!("../../../form3d.json");

pub fn engine_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| serde_json::from_str::<Value>(RECORD).ok().and_then(|r| r.get("version").and_then(Value::as_str).map(str::to_string)).unwrap_or_default())
}
