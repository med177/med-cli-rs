//! VS Code tarzı `settings.json` ve `keybindings.json` yönetimi,
//! komut kataloğu, klavye kısayolu ayrıştırıcı ve çakışma denetimi.

use crate::tools::config::gui_config_path;
use crate::tools::editor_launch::strip_jsonc;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static SETTINGS_WRITE_LOCK: Mutex<()> = Mutex::new(());
static SETTINGS_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// VS Code tarzı kullanıcı ayarları (`settings.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    #[serde(rename = "workbench.colorTheme")]
    pub color_theme: String,
    #[serde(rename = "workbench.language")]
    pub language: String,
    #[serde(rename = "editor.fontSize")]
    pub editor_font_size: f32,
    #[serde(rename = "editor.wordWrap")]
    pub editor_word_wrap: bool,
    #[serde(rename = "editor.lineNumbers")]
    pub editor_line_numbers: bool,
    #[serde(rename = "editor.formatOnSave")]
    pub editor_format_on_save: bool,
    #[serde(rename = "editor.autoSave")]
    pub editor_auto_save: bool,
    #[serde(rename = "files.showHidden")]
    pub files_show_hidden: bool,
    #[serde(rename = "files.ignoreNoisyDirs")]
    pub files_ignore_noisy_dirs: bool,
    #[serde(
        rename = "terminal.defaultShell",
        skip_serializing_if = "Option::is_none"
    )]
    pub terminal_default_shell: Option<String>,
    /// Bilinmeyen veya özel kullanıcı anahtarları kaybolmadan korunur.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            color_theme: "dark".to_string(),
            language: "tr".to_string(),
            editor_font_size: 13.0,
            editor_word_wrap: false,
            editor_line_numbers: true,
            editor_format_on_save: false,
            editor_auto_save: false,
            files_show_hidden: false,
            files_ignore_noisy_dirs: true,
            terminal_default_shell: None,
            extra: BTreeMap::new(),
        }
    }
}

/// VS Code `keybindings.json` tek bir satır girdisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeybindingEntry {
    pub key: String,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

/// Uygulama içinde kısayol atanabilen bir komutun meta bilgisi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandDescriptor {
    pub id: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub category_tr: &'static str,
    pub category_en: &'static str,
    pub default_key: &'static str,
}

/// Ayrıştırılmış, karşılaştırmaya hazır klavye kısayolu.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParsedKeystroke {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub platform: bool,
    /// Küçük harf normalize edilmiş tuş adı (ör. `"f"`, `"p"`, `","`, `` "`" ``, `"f12"`).
    pub key: String,
}

/// Tüm düzenlenebilir uygulama komutları (VS Code komut kimlikleri benzeri).
pub fn all_commands() -> &'static [CommandDescriptor] {
    &[
        CommandDescriptor {
            id: "workbench.openSettings",
            title_tr: "Ayarları / Tercihleri Aç",
            title_en: "Open Settings / Preferences",
            category_tr: "Genel",
            category_en: "General",
            default_key: "ctrl+,",
        },
        CommandDescriptor {
            id: "workbench.openPalette",
            title_tr: "Komut Paletini Aç",
            title_en: "Open Command Palette",
            category_tr: "Araç Kutusu",
            category_en: "Toolkit",
            default_key: "ctrl+k",
        },
        CommandDescriptor {
            id: "editor.quickOpen",
            title_tr: "Hızlı Dosya Aç",
            title_en: "Quick Open File",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+p",
        },
        CommandDescriptor {
            id: "editor.globalSearch",
            title_tr: "Dosyalarda Ara",
            title_en: "Search in Files",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+shift+f",
        },
        CommandDescriptor {
            id: "editor.save",
            title_tr: "Dosyayı Kaydet",
            title_en: "Save File",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "ctrl+s",
        },
        CommandDescriptor {
            id: "editor.saveAll",
            title_tr: "Tüm Dosyaları Kaydet",
            title_en: "Save All Files",
            category_tr: "Dosya",
            category_en: "File",
            default_key: "ctrl+shift+s",
        },
        CommandDescriptor {
            id: "editor.closeTab",
            title_tr: "Sekmeyi Kapat",
            title_en: "Close Tab",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+w",
        },
        CommandDescriptor {
            id: "editor.nextTab",
            title_tr: "Sonraki Sekme",
            title_en: "Next Tab",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+tab",
        },
        CommandDescriptor {
            id: "editor.prevTab",
            title_tr: "Önceki Sekme",
            title_en: "Previous Tab",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+shift+tab",
        },
        CommandDescriptor {
            id: "editor.formatDocument",
            title_tr: "Dosyayı Biçimlendir",
            title_en: "Format Document",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "alt+shift+f",
        },
        CommandDescriptor {
            id: "editor.goToLine",
            title_tr: "Satıra Git",
            title_en: "Go to Line",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "ctrl+g",
        },
        CommandDescriptor {
            id: "editor.gotoDefinition",
            title_tr: "Tanıma Git (LSP)",
            title_en: "Go to Definition (LSP)",
            category_tr: "Editör",
            category_en: "Editor",
            default_key: "f12",
        },
        CommandDescriptor {
            id: "editor.zoomIn",
            title_tr: "Yakınlaştır",
            title_en: "Zoom In",
            category_tr: "Görünüm",
            category_en: "View",
            default_key: "ctrl+=",
        },
        CommandDescriptor {
            id: "editor.zoomOut",
            title_tr: "Uzaklaştır",
            title_en: "Zoom Out",
            category_tr: "Görünüm",
            category_en: "View",
            default_key: "ctrl+-",
        },
        CommandDescriptor {
            id: "editor.zoomReset",
            title_tr: "Yakınlaştırmayı Sıfırla",
            title_en: "Reset Zoom",
            category_tr: "Görünüm",
            category_en: "View",
            default_key: "ctrl+0",
        },
        CommandDescriptor {
            id: "terminal.toggle",
            title_tr: "Terminali Aç / Kapat",
            title_en: "Toggle Terminal",
            category_tr: "Terminal",
            category_en: "Terminal",
            default_key: "ctrl+`",
        },
        CommandDescriptor {
            id: "terminal.toggleAlt",
            title_tr: "Terminali Aç / Kapat (Alternatif)",
            title_en: "Toggle Terminal (Alternate)",
            category_tr: "Terminal",
            category_en: "Terminal",
            default_key: "ctrl+j",
        },
        CommandDescriptor {
            id: "run.start",
            title_tr: "Çalıştır (Run)",
            title_en: "Run Active Configuration",
            category_tr: "Çalıştır",
            category_en: "Run",
            default_key: "f5",
        },
        CommandDescriptor {
            id: "run.build",
            title_tr: "Derle (Build)",
            title_en: "Build Active Configuration",
            category_tr: "Çalıştır",
            category_en: "Run",
            default_key: "ctrl+shift+b",
        },
        CommandDescriptor {
            id: "toolkit.clearOutput",
            title_tr: "Çıktıyı Temizle",
            title_en: "Clear Output",
            category_tr: "Araç Kutusu",
            category_en: "Toolkit",
            default_key: "ctrl+l",
        },
        CommandDescriptor {
            id: "toolkit.toggleHistory",
            title_tr: "Geçmişi Aç / Kapat",
            title_en: "Toggle History",
            category_tr: "Araç Kutusu",
            category_en: "Toolkit",
            default_key: "ctrl+h",
        },
        CommandDescriptor {
            id: "toolkit.copyOutput",
            title_tr: "Çıktıyı Kopyala",
            title_en: "Copy Output",
            category_tr: "Araç Kutusu",
            category_en: "Toolkit",
            default_key: "ctrl+shift+c",
        },
    ]
}

/// Varsayılan komut → kısayol eşlemesini döndürür.
pub fn default_keybindings_map() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for cmd in all_commands() {
        map.insert(cmd.id.to_string(), cmd.default_key.to_string());
    }
    map
}

/// `settings.json` dosya yolu (`gui_state.json` ile aynı dizinde).
pub fn zez_settings_path() -> PathBuf {
    gui_config_path().with_file_name("settings.json")
}

/// `keybindings.json` dosya yolu (`gui_state.json` ile aynı dizinde).
pub fn zez_keybindings_path() -> PathBuf {
    gui_config_path().with_file_name("keybindings.json")
}

fn atomic_write_text(path: &Path, content: &str) -> Result<()> {
    let _guard = SETTINGS_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let seq = SETTINGS_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("settings.json");
    let tmp = path.with_file_name(format!("{}.tmp.{}.{}", name, pid, seq));
    if let Err(e) = fs::write(&tmp, content.as_bytes()) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// `settings.json` dosyasını (JSONC yorumları destekli) ayrıştırır.
pub fn parse_user_settings_json(raw: &str) -> Result<UserSettings> {
    let cleaned = strip_jsonc(raw);
    let mut settings: UserSettings =
        serde_json::from_str(&cleaned).map_err(|e| anyhow::anyhow!("settings.json hatası: {e}"))?;
    settings.editor_font_size = settings.editor_font_size.clamp(10.0, 28.0);
    if settings.color_theme != "light" && settings.color_theme != "dark" {
        settings.color_theme = "dark".to_string();
    }
    if settings.language != "en" && settings.language != "tr" {
        settings.language = "tr".to_string();
    }
    Ok(settings)
}

/// Kullanıcı ayarlarını diskten yükler; dosya yoksa varsayılanları döndürür.
pub fn load_user_settings() -> UserSettings {
    load_user_settings_from(&zez_settings_path()).unwrap_or_default()
}

pub fn load_user_settings_from(path: &Path) -> Result<UserSettings> {
    let content = fs::read_to_string(path)?;
    parse_user_settings_json(&content)
}

/// Kullanıcı ayarlarını `settings.json` dosyasına atomik olarak kaydeder.
pub fn save_user_settings(settings: &UserSettings) -> Result<()> {
    save_user_settings_to(&zez_settings_path(), settings)
}

pub fn save_user_settings_to(path: &Path, settings: &UserSettings) -> Result<()> {
    let json = serde_json::to_string_pretty(settings)?;
    atomic_write_text(path, &format!("{json}\n"))
}

/// `keybindings.json` içeriğini (JSONC destekli) ayrıştırır.
pub fn parse_keybindings_json(raw: &str) -> Result<Vec<KeybindingEntry>> {
    let cleaned = strip_jsonc(raw);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<KeybindingEntry> = serde_json::from_str(trimmed)
        .map_err(|e| anyhow::anyhow!("keybindings.json hatası: {e}"))?;
    Ok(entries)
}

/// Kullanıcı ayarlarını güzel biçimli JSON dizgesi olarak döndürür.
pub fn format_user_settings_json(settings: &UserSettings) -> String {
    serde_json::to_string_pretty(settings).unwrap_or_else(|_| "{}".to_string())
}

/// Kısayol listesini güzel biçimli JSON dizgesi olarak döndürür.
pub fn format_keybindings_json(entries: &[KeybindingEntry]) -> String {
    serde_json::to_string_pretty(entries).unwrap_or_else(|_| "[]".to_string())
}

/// Kullanıcı kısayol dosyasını diskten yükler; dosya yoksa boş liste döndürür.
pub fn load_user_keybindings() -> Vec<KeybindingEntry> {
    load_user_keybindings_from(&zez_keybindings_path()).unwrap_or_default()
}

pub fn load_user_keybindings_from(path: &Path) -> Result<Vec<KeybindingEntry>> {
    let content = fs::read_to_string(path)?;
    parse_keybindings_json(&content)
}

/// Kullanıcı kısayollarını `keybindings.json` dosyasına atomik olarak kaydeder.
pub fn save_user_keybindings(entries: &[KeybindingEntry]) -> Result<()> {
    save_user_keybindings_to(&zez_keybindings_path(), entries)
}

pub fn save_user_keybindings_to(path: &Path, entries: &[KeybindingEntry]) -> Result<()> {
    let json = serde_json::to_string_pretty(entries)?;
    atomic_write_text(path, &format!("{json}\n"))
}

/// Varsayılan kısayollar üzerine kullanıcı `keybindings.json` geçersiz kılmalarını birleştirir.
/// Boş `key` değeri o komutun kısayolunu devre dışı bırakır.
pub fn resolve_keybindings(overrides: &[KeybindingEntry]) -> BTreeMap<String, String> {
    let mut resolved = default_keybindings_map();
    for entry in overrides {
        let cmd = entry.command.trim();
        if cmd.is_empty() {
            continue;
        }
        let key = normalize_keystroke_string(&entry.key);
        resolved.insert(cmd.to_string(), key);
    }
    resolved
}

/// Yalnızca varsayılandan farklı olan kısayolları `keybindings.json` dizisi olarak üretir.
pub fn diff_keybindings_from_defaults(current: &BTreeMap<String, String>) -> Vec<KeybindingEntry> {
    let defaults = default_keybindings_map();
    let mut out = Vec::new();
    for (cmd, key) in current {
        let norm_key = normalize_keystroke_string(key);
        let default_norm = defaults
            .get(cmd)
            .map(|d| normalize_keystroke_string(d))
            .unwrap_or_default();
        if norm_key != default_norm {
            out.push(KeybindingEntry {
                key: norm_key,
                command: cmd.clone(),
                when: None,
            });
        }
    }
    out
}

/// Tek bir tuş adını normalize eder.
fn normalize_key_token(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "plus" => "+".to_string(),
        "equal" | "equals" => "=".to_string(),
        "minus" | "hyphen" | "dash" => "-".to_string(),
        "comma" => ",".to_string(),
        "period" | "dot" => ".".to_string(),
        "backquote" | "grave" | "backtick" | "oem_3" => "`".to_string(),
        "spacebar" | " " => "space".to_string(),
        "esc" => "escape".to_string(),
        "return" => "enter".to_string(),
        other => other.to_string(),
    }
}

/// `"Ctrl+Shift+F"` veya `"ctrl-shift-f"` gibi bir dizgeyi ayrıştırır.
pub fn parse_keystroke(spec: &str) -> Option<ParsedKeystroke> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }

    // `ctrl++` veya `ctrl+-` gibi özel durumları korumak için `+` ile bölmeden önce işle.
    let normalized = trimmed.replace("++", "+plus").replace("-+", "-plus");
    let sep = if normalized.contains('+') { '+' } else { '-' };
    let parts: Vec<&str> = normalized.split(sep).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }

    let mut ctrl = false;
    let mut shift = false;
    let mut alt = false;
    let mut platform = false;
    let mut key: Option<String> = None;

    for (idx, part) in parts.iter().enumerate() {
        let lower = part.trim().to_ascii_lowercase();
        let is_last = idx + 1 == parts.len();
        if !is_last {
            match lower.as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                "cmd" | "meta" | "super" | "win" | "platform" | "secondary" => platform = true,
                _ => {
                    key = Some(normalize_key_token(&lower));
                }
            }
        } else {
            key = Some(normalize_key_token(&lower));
        }
    }

    let key = key?;
    if matches!(
        key.as_str(),
        "ctrl" | "control" | "shift" | "alt" | "meta" | "super"
    ) {
        return None;
    }
    Some(ParsedKeystroke {
        ctrl,
        shift,
        alt,
        platform,
        key,
    })
}

/// Kanonik küçük harf biçime dönüştürür (ör. `"Ctrl + Shift + F"` → `"ctrl+shift+f"`).
pub fn normalize_keystroke_string(spec: &str) -> String {
    let Some(p) = parse_keystroke(spec) else {
        return String::new();
    };
    let mut parts = Vec::new();
    if p.ctrl {
        parts.push("ctrl");
    }
    if p.alt {
        parts.push("alt");
    }
    if p.shift {
        parts.push("shift");
    }
    if p.platform {
        parts.push("meta");
    }
    parts.push(p.key.as_str());
    parts.join("+")
}

/// Kullanıcıya gösterilecek güzel biçimli kısayol etiketi (ör. `"ctrl+shift+f"` → `"Ctrl+Shift+F"`).
pub fn format_keystroke_display(spec: &str) -> String {
    let Some(p) = parse_keystroke(spec) else {
        return "—".to_string();
    };
    let mut parts = Vec::new();
    if p.ctrl {
        parts.push("Ctrl".to_string());
    }
    if p.alt {
        parts.push("Alt".to_string());
    }
    if p.shift {
        parts.push("Shift".to_string());
    }
    if p.platform {
        parts.push("Meta".to_string());
    }
    let key_disp = match p.key.as_str() {
        "tab" => "Tab".to_string(),
        "enter" => "Enter".to_string(),
        "escape" => "Esc".to_string(),
        "space" => "Space".to_string(),
        k if k.len() >= 2 && k.starts_with('f') && k[1..].chars().all(|c| c.is_ascii_digit()) => {
            k.to_ascii_uppercase()
        }
        k if k.len() == 1 => k.to_ascii_uppercase(),
        k => k.to_string(),
    };
    parts.push(key_disp);
    parts.join("+")
}

/// Bir `ParsedKeystroke`'un gelen klavye olayıyla eşleşip eşleşmediğini denetler.
pub fn matches_keystroke(
    expected: &ParsedKeystroke,
    key: &str,
    ctrl: bool,
    shift: bool,
    alt: bool,
    platform: bool,
) -> bool {
    let norm_key = normalize_key_token(key);
    if expected.key != norm_key {
        return false;
    }
    if expected.ctrl != ctrl || expected.alt != alt || expected.platform != platform {
        return false;
    }
    // `Ctrl+=` gibi klavye düzenine bağlı `Shift` üreten karakterlerde `shift` esnekliği yalnızca
    // `+` ve `=` için açık bırakılır.
    if expected.key == "+" && !expected.shift && shift && ctrl {
        return true;
    }
    expected.shift == shift
}

/// Aynı kısayolu paylaşan komut çakışmalarını bulur (`key -> Vec<command_id>`).
pub fn find_keybinding_conflicts(map: &BTreeMap<String, String>) -> HashMap<String, Vec<String>> {
    let mut by_key: HashMap<String, Vec<String>> = HashMap::new();
    for (cmd, key) in map {
        let norm = normalize_keystroke_string(key);
        if norm.is_empty() {
            continue;
        }
        by_key.entry(norm).or_default().push(cmd.clone());
    }
    by_key.retain(|_, cmds| cmds.len() > 1);
    by_key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_and_format_keystrokes() {
        let p = parse_keystroke("Ctrl+Shift+F").expect("parse ctrl+shift+f");
        assert!(p.ctrl && p.shift && !p.alt && !p.platform);
        assert_eq!(p.key, "f");
        assert_eq!(format_keystroke_display("ctrl-shift-f"), "Ctrl+Shift+F");
        assert_eq!(format_keystroke_display("ctrl+,"), "Ctrl+,");
        assert_eq!(format_keystroke_display("ctrl+`"), "Ctrl+`");
        assert_eq!(format_keystroke_display("f12"), "F12");
        assert_eq!(normalize_keystroke_string("Shift+Ctrl+P"), "ctrl+shift+p");
    }

    #[test]
    fn test_parse_plus_and_minus_keys() {
        let p_plus = parse_keystroke("ctrl++").expect("parse ctrl++");
        assert!(p_plus.ctrl);
        assert_eq!(p_plus.key, "+");
        let p_eq = parse_keystroke("ctrl+=").expect("parse ctrl+=");
        assert!(p_eq.ctrl);
        assert_eq!(p_eq.key, "=");
        let p_minus = parse_keystroke("ctrl+-").expect("parse ctrl+-");
        assert!(p_minus.ctrl);
        assert_eq!(p_minus.key, "-");
    }

    #[test]
    fn test_matches_keystroke() {
        let p = parse_keystroke("ctrl+shift+f").expect("parse");
        assert!(matches_keystroke(&p, "f", true, true, false, false));
        assert!(matches_keystroke(&p, "F", true, true, false, false));
        assert!(!matches_keystroke(&p, "f", true, false, false, false));
        assert!(!matches_keystroke(&p, "f", true, true, true, false));
    }

    #[test]
    fn test_settings_jsonc_roundtrip_and_extra_keys() {
        let raw = r#"{
            // VS Code tarzı yorum
            "workbench.colorTheme": "light",
            "workbench.language": "en",
            "editor.fontSize": 16,
            "editor.wordWrap": true,
            "custom.userFlag": 42,
        }"#;
        let parsed = parse_user_settings_json(raw).expect("jsonc settings parse");
        assert_eq!(parsed.color_theme, "light");
        assert_eq!(parsed.language, "en");
        assert_eq!(parsed.editor_font_size, 16.0);
        assert!(parsed.editor_word_wrap);
        assert_eq!(
            parsed.extra.get("custom.userFlag").and_then(|v| v.as_i64()),
            Some(42)
        );
    }

    #[test]
    fn test_keybindings_resolve_diff_and_conflicts() {
        let raw = r#"[
            // Özel kısayol
            { "key": "ctrl+alt+p", "command": "editor.quickOpen" },
            { "key": "ctrl+shift+f", "command": "editor.save" }
        ]"#;
        let overrides = parse_keybindings_json(raw).expect("parse overrides");
        let resolved = resolve_keybindings(&overrides);
        assert_eq!(
            resolved.get("editor.quickOpen").map(String::as_str),
            Some("ctrl+alt+p")
        );
        assert_eq!(
            resolved.get("editor.save").map(String::as_str),
            Some("ctrl+shift+f")
        );
        let diff = diff_keybindings_from_defaults(&resolved);
        assert_eq!(diff.len(), 2);

        let conflicts = find_keybinding_conflicts(&resolved);
        let c = conflicts.get("ctrl+shift+f").expect("conflict expected");
        assert!(c.contains(&"editor.globalSearch".to_string()));
        assert!(c.contains(&"editor.save".to_string()));
    }

    #[test]
    fn test_atomic_save_load_settings() {
        let path = std::env::temp_dir().join(format!(
            "zez_settings_test_{}_{}.json",
            std::process::id(),
            SETTINGS_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let s = UserSettings {
            editor_font_size: 15.0,
            editor_word_wrap: true,
            ..Default::default()
        };
        save_user_settings_to(&path, &s).expect("save settings");
        let loaded = load_user_settings_from(&path).expect("load settings");
        assert_eq!(loaded, s);
        let _ = fs::remove_file(&path);
    }
}
