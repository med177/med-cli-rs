use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedHistoryEntry {
    pub tool_id: String,
    pub tool_label: String,
    pub time: String,
    pub status: String,
    pub is_error: bool,
    pub output: String,
}

/// Vektör DB / RAG arayüzü için kalıcı (API anahtarsız) kullanıcı ayarları.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedVectorSettings {
    pub qdrant_url: String,
    pub collection: String,
    pub embed_url: String,
    pub embed_model: String,
    pub chat_url: String,
    pub chat_model: String,
    pub chunk_size: String,
    pub overlap: String,
    pub top_k: String,
    pub min_score: String,
    pub extensions: String,
    pub replace_source: bool,
}

/// Bir form için kaydedilmiş adlandırılmış parametre ön ayarı.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPreset {
    pub name: String,
    pub tool_id: String,
    pub fields: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiConfig {
    pub dark_mode: bool,
    pub language: String,
    pub favorites: Vec<String>,
    pub history: Vec<SavedHistoryEntry>,
    pub vector: SavedVectorSettings,
    pub presets: Vec<SavedPreset>,
    pub open_tabs: Vec<String>,
    pub recent_editor_dirs: Vec<String>,
    pub last_editor_dir: Option<String>,
    pub last_editor_files: Vec<String>,
    pub editor_font_size: Option<f32>,
}

pub fn gui_config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("zez").join("gui_state.json");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("zez").join("gui_state.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("zez")
            .join("gui_state.json");
    }
    PathBuf::from(".zez-state.json")
}

pub fn load_gui_config() -> GuiConfig {
    let path = gui_config_path();
    if path.exists() {
        return load_gui_config_from(&path).unwrap_or_default();
    }
    // Eski `med-cli-rs` kurulumundan tek seferlik geriye dönük uyumluluk
    if let Some(parent) = path.parent().and_then(|p| p.parent()) {
        let legacy = parent.join("med-cli-rs").join("gui_state.json");
        if legacy.exists() {
            if let Ok(cfg) = load_gui_config_from(&legacy) {
                return cfg;
            }
        }
    }
    GuiConfig::default()
}

pub fn load_gui_config_from(path: &std::path::Path) -> Result<GuiConfig> {
    let content = fs::read_to_string(path)?;
    let cfg: GuiConfig = serde_json::from_str(&content)?;
    Ok(cfg)
}

pub fn save_gui_config(cfg: &GuiConfig) -> Result<()> {
    let path = gui_config_path();
    save_gui_config_to(&path, cfg)
}

pub fn save_gui_config_to(path: &std::path::Path, cfg: &GuiConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(cfg)?;
    fs::write(path, json)?;
    Ok(())
}
