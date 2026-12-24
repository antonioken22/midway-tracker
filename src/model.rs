use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const DEFAULT_SOUVENIRS_JSON: &str = include_str!("../assets/souvenirs_default.json");
const GUIDES_JSON: &str = include_str!("../assets/guides.json");

static GUIDES_DATA: OnceLock<GuidesData> = OnceLock::new();

#[derive(Debug, Clone, Deserialize)]
pub struct RoleBuild {
    pub items: Vec<String>,
    pub antiques: Vec<String>,
    pub skills: String,
    #[serde(default)]
    pub skill_seq: Vec<[String; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HeroGuide {
    pub winrate: String,
    pub shard: String,
    pub scepter: String,
    #[allow(dead_code)]
    pub partners: Vec<String>,
    pub carry: RoleBuild,
    pub support: RoleBuild,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SouvenirGuide {
    pub role: String,
    pub effect: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuidesData {
    pub heroes: HashMap<String, HeroGuide>,
    pub souvenirs: HashMap<String, SouvenirGuide>,
    #[serde(default)]
    pub item_index: HashMap<String, usize>,
    #[serde(default)]
    pub item_recipes: HashMap<String, String>,
}

pub fn get_guides() -> &'static GuidesData {
    GUIDES_DATA.get_or_init(|| {
        serde_json::from_str(GUIDES_JSON).expect("Failed to parse embedded guides.json")
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SouvenirEntry {
    pub index: usize,
    pub name: String,
    pub id: String,
    pub hero_source: String,
    pub obtained: bool,
    pub sliced_icon: String,
    pub colored_icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistorySnapshot {
    pub souvenirs: Vec<SouvenirEntry>,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryLogEntry {
    pub label: String,
    pub snapshot: Vec<SouvenirEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedHistory {
    pub undo_stack: Vec<HistorySnapshot>,
    pub redo_stack: Vec<HistorySnapshot>,
    pub history_log: Vec<HistoryLogEntry>,
}

pub fn load_history(path: &Path) -> PersistedHistory {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(h) = serde_json::from_str::<PersistedHistory>(&raw) {
            return h;
        }
    }
    PersistedHistory::default()
}

pub fn save_history(path: &Path, history: &PersistedHistory) {
    if let Ok(json) = serde_json::to_string(history) {
        let _ = fs::write(path, json);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowConfig {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub fn load_default_souvenirs() -> Result<Vec<SouvenirEntry>, String> {
    serde_json::from_str(DEFAULT_SOUVENIRS_JSON)
        .map_err(|e| format!("Failed to parse embedded souvenirs.json: {e}"))
}

pub fn load_or_init_souvenirs(path: &Path) -> Result<Vec<SouvenirEntry>, String> {
    if path.exists() {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let entries: Vec<SouvenirEntry> = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
        return Ok(entries);
    }

    let entries = load_default_souvenirs()?;
    save_souvenirs(path, &entries)?;
    Ok(entries)
}

pub fn save_souvenirs(path: &Path, entries: &[SouvenirEntry]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Failed to serialize souvenirs: {e}"))?;
    fs::write(path, json)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(())
}

pub fn load_window_config(path: &Path) -> Option<WindowConfig> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_window_config(path: &Path, cfg: &WindowConfig) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}
