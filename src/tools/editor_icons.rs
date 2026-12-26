//! VS Code dosya ikonu teması (örn. `pkief.material-icon-theme`) okuyucu ve eşleştirici.
//!
//! Kullanıcının bilgisayarında kurulu olan VS Code eklenti dizinlerindeki
//! `contributes.iconThemes` tanımlarını okur ve dosya/dizin adına göre
//! doğrudan eklentinin orijinal `.svg` ikon yollarını çözer.

use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Bir VS Code icon theme (`material-icons.json` vb.) için hafif override tablosu.
#[derive(Clone, Debug, Default)]
struct IconThemeOverrides {
    default_file: Option<String>,
    default_folder: Option<String>,
    default_folder_expanded: Option<String>,
    folder_names: HashMap<String, String>,
    folder_names_expanded: HashMap<String, String>,
    file_names: HashMap<String, String>,
    file_extensions: HashMap<String, String>,
}

/// Yüklenmiş bir VS Code dosya ikonu teması.
#[derive(Clone, Debug)]
pub struct VsCodeIconTheme {
    pub theme_name: String,
    pub source_dir: PathBuf,
    icon_paths: HashMap<String, PathBuf>,
    base: IconThemeOverrides,
    light: IconThemeOverrides,
}

impl VsCodeIconTheme {
    /// Dosya veya dizin için uygun `.svg` ikon yolunu döndürür.
    pub fn resolve_icon(
        &self,
        name: &str,
        is_dir: bool,
        is_expanded: bool,
        dark_mode: bool,
    ) -> Option<&Path> {
        let lower = name.to_lowercase();
        let def_id = if is_dir {
            self.resolve_folder_def_id(&lower, is_expanded, dark_mode)
        } else {
            self.resolve_file_def_id(&lower, dark_mode)
        }?;
        self.icon_paths.get(def_id).map(PathBuf::as_path)
    }

    fn resolve_folder_def_id(
        &self,
        lower_name: &str,
        is_expanded: bool,
        dark_mode: bool,
    ) -> Option<&str> {
        if is_expanded {
            if !dark_mode {
                if let Some(id) = self.light.folder_names_expanded.get(lower_name) {
                    return Some(id.as_str());
                }
            }
            if let Some(id) = self.base.folder_names_expanded.get(lower_name) {
                return Some(id.as_str());
            }
        }

        if !dark_mode {
            if let Some(id) = self.light.folder_names.get(lower_name) {
                return Some(id.as_str());
            }
        }
        if let Some(id) = self.base.folder_names.get(lower_name) {
            return Some(id.as_str());
        }

        if is_expanded {
            if !dark_mode {
                if let Some(id) = self.light.default_folder_expanded.as_deref() {
                    return Some(id);
                }
            }
            if let Some(id) = self.base.default_folder_expanded.as_deref() {
                return Some(id);
            }
        }

        if !dark_mode {
            if let Some(id) = self.light.default_folder.as_deref() {
                return Some(id);
            }
        }
        self.base.default_folder.as_deref()
    }

    fn resolve_file_def_id(&self, lower_name: &str, dark_mode: bool) -> Option<&str> {
        // 1. Tam dosya adı (örn. `cargo.toml`, `.gitignore`, `agents.md`)
        if !dark_mode {
            if let Some(id) = self.light.file_names.get(lower_name) {
                return Some(id.as_str());
            }
        }
        if let Some(id) = self.base.file_names.get(lower_name) {
            return Some(id.as_str());
        }

        // 2. Birleşik ve tekil uzantılar (en uzundan en kısaya: `test.tsx` → `tsx`)
        let mut search = lower_name;
        while let Some(dot_idx) = search.find('.') {
            let ext = &search[dot_idx + 1..];
            if !ext.is_empty() {
                if !dark_mode {
                    if let Some(id) = self.light.file_extensions.get(ext) {
                        return Some(id.as_str());
                    }
                }
                if let Some(id) = self.base.file_extensions.get(ext) {
                    return Some(id.as_str());
                }
            }
            search = ext;
        }

        // 3. Varsayılan dosya ikonu
        if !dark_mode {
            if let Some(id) = self.light.default_file.as_deref() {
                return Some(id);
            }
        }
        self.base.default_file.as_deref()
    }
}

/// `.` ve `..` bileşenlerini disk erişimi olmadan sadeleştirir.
fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn read_lowercase_map(obj: &Value, key: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(entries) = obj.get(key).and_then(Value::as_object) {
        for (k, v) in entries {
            if let Some(id) = v.as_str() {
                map.insert(k.to_lowercase(), id.to_string());
            }
        }
    }
    map
}

fn read_overrides(obj: &Value) -> IconThemeOverrides {
    IconThemeOverrides {
        default_file: obj.get("file").and_then(Value::as_str).map(str::to_string),
        default_folder: obj
            .get("folder")
            .and_then(Value::as_str)
            .map(str::to_string),
        default_folder_expanded: obj
            .get("folderExpanded")
            .and_then(Value::as_str)
            .map(str::to_string),
        folder_names: read_lowercase_map(obj, "folderNames"),
        folder_names_expanded: read_lowercase_map(obj, "folderNamesExpanded"),
        file_names: read_lowercase_map(obj, "fileNames"),
        file_extensions: read_lowercase_map(obj, "fileExtensions"),
    }
}

/// Bir VS Code icon theme JSON dosyasını ayrıştırır.
pub fn parse_vscode_icon_theme(json_path: &Path, theme_name: &str) -> Result<VsCodeIconTheme> {
    let raw = fs::read_to_string(json_path)
        .with_context(|| format!("İkon teması dosyası okunamadı: {}", json_path.display()))?;
    let val: Value = serde_json::from_str(&raw)
        .with_context(|| format!("İkon teması JSON ayrıştırılamadı: {}", json_path.display()))?;

    let base_dir = json_path.parent().unwrap_or_else(|| Path::new("."));
    let mut icon_paths = HashMap::new();
    if let Some(defs) = val.get("iconDefinitions").and_then(Value::as_object) {
        for (id, def) in defs {
            if let Some(rel_path) = def.get("iconPath").and_then(Value::as_str) {
                if rel_path.to_lowercase().ends_with(".svg") {
                    let full = normalize_path(&base_dir.join(rel_path));
                    icon_paths.insert(id.clone(), full);
                }
            }
        }
    }

    let base = read_overrides(&val);
    let light = val.get("light").map(read_overrides).unwrap_or_default();

    Ok(VsCodeIconTheme {
        theme_name: theme_name.to_string(),
        source_dir: base_dir.to_path_buf(),
        icon_paths,
        base,
        light,
    })
}

/// `zez` tarafından indirilen VS Code ikon temalarının saklandığı dizin.
pub fn zez_icon_themes_dir() -> Option<PathBuf> {
    crate::tools::config::gui_config_path()
        .parent()
        .map(|p| p.join("icon-themes"))
}

fn candidate_extension_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    if let Some(h) = home {
        dirs.push(h.join(".vscode").join("extensions"));
        dirs.push(h.join(".vscode-insiders").join("extensions"));
        dirs.push(h.join(".cursor").join("extensions"));
        dirs.push(h.join(".antigravity").join("extensions"));
    }
    if let Some(local) = zez_icon_themes_dir() {
        dirs.push(local);
    }
    dirs
}

/// VSIX (ZIP) arşivindeki Material Icon Theme dosyalarını hedef dizine güvenli biçimde çıkarır.
fn extract_material_vsix(bytes: &[u8], dest_dir: &Path) -> Result<PathBuf> {
    use std::io::Cursor;
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)
        .context("İndirilen Material Icon Theme VSIX arşivi açılamadı")?;

    fs::create_dir_all(dest_dir)
        .with_context(|| format!("Hedef ikon dizini oluşturulamadı: {}", dest_dir.display()))?;

    let mut extracted_count = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name()?.replace('\\', "/");
        let Some(rel) = raw_name.strip_prefix("extension/") else {
            continue;
        };
        let keep = rel == "package.json"
            || rel == "dist/material-icons.json"
            || (rel.starts_with("icons/") && rel.to_lowercase().ends_with(".svg"));
        if !keep {
            continue;
        }
        // Dizin dışına çıkma (zip-slip) koruması
        if rel.split('/').any(|seg| seg == ".." || seg.is_empty()) {
            continue;
        }
        let target = dest_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&target)
            .with_context(|| format!("İkon dosyası yazılamadı: {}", target.display()))?;
        std::io::copy(&mut entry, &mut out)?;
        extracted_count += 1;
    }

    if extracted_count == 0 {
        anyhow::bail!("VSIX paketinde beklenen Material Icon Theme dosyaları bulunamadı");
    }

    let json_path = dest_dir.join("dist").join("material-icons.json");
    if !json_path.is_file() {
        anyhow::bail!("dist/material-icons.json arşivden çıkarılamadı");
    }
    Ok(json_path)
}

/// Resmi VS Code Marketplace'ten `PKief.material-icon-theme` paketini indirip
/// `zez` veri dizinine (`icon-themes/pkief.material-icon-theme`) kurar.
pub fn install_material_icon_theme() -> Result<VsCodeIconTheme> {
    const VSIX_URL: &str =
        "https://marketplace.visualstudio.com/_apis/public/gallery/publishers/PKief/vsextensions/material-icon-theme/latest/vspackage";

    let base_dir = zez_icon_themes_dir()
        .ok_or_else(|| anyhow::anyhow!("Kullanıcı yapılandırma dizini belirlenemedi"))?;
    let dest_dir = base_dir.join("pkief.material-icon-theme");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("İndirme için geçici Tokio çalışma zamanı başlatılamadı")?;

    let bytes = rt.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("zez-gui")
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .context("HTTP istemcisi oluşturulamadı")?;
        let resp = client
            .get(VSIX_URL)
            .send()
            .await
            .context("Material Icon Theme indirilemedi (ağ bağlantısını kontrol edin)")?;
        if !resp.status().is_success() {
            anyhow::bail!("Marketplace yanıt hatası: HTTP {}", resp.status());
        }
        resp.bytes()
            .await
            .context("İndirilen paket verisi okunamadı")
    })?;

    let json_path = extract_material_vsix(&bytes, &dest_dir)?;
    parse_vscode_icon_theme(&json_path, "Material Icon Theme")
}

/// Sistemde kurulu VS Code eklentilerinden ikon temasını keşfeder.
/// Öncelik: `pkief.material-icon-theme`, ardından diğer `contributes.iconThemes` eklentileri.
pub fn discover_vscode_icon_theme() -> Option<VsCodeIconTheme> {
    let mut preferred: Vec<(String, PathBuf, String)> = Vec::new();
    let mut others: Vec<(String, PathBuf, String)> = Vec::new();

    for ext_root in candidate_extension_dirs() {
        let Ok(entries) = fs::read_dir(&ext_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let ext_dir = entry.path();
            if !ext_dir.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_lowercase();
            let pkg_path = ext_dir.join("package.json");
            let Ok(pkg_raw) = fs::read_to_string(&pkg_path) else {
                continue;
            };
            // Tam JSON ayrıştırmadan önce hızlı alt-metin ön filtresi (eklentilerin çoğu ikon teması içermez).
            if !pkg_raw.contains("iconThemes") {
                continue;
            }
            let Ok(pkg) = serde_json::from_str::<Value>(&pkg_raw) else {
                continue;
            };
            let Some(themes) = pkg
                .get("contributes")
                .and_then(|c| c.get("iconThemes"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            let Some(first) = themes.first() else {
                continue;
            };
            let Some(rel_json) = first.get("path").and_then(Value::as_str) else {
                continue;
            };
            let json_path = normalize_path(&ext_dir.join(rel_json));
            if !json_path.is_file() {
                continue;
            }
            let label = first
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("VS Code Icon Theme")
                .to_string();

            if dir_name.starts_with("pkief.material-icon-theme") {
                preferred.push((dir_name, json_path, label));
            } else {
                others.push((dir_name, json_path, label));
            }
        }
    }

    preferred.sort_by(|a, b| b.0.cmp(&a.0));
    others.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, json_path, label) in preferred.into_iter().chain(others) {
        if let Ok(theme) = parse_vscode_icon_theme(&json_path, &label) {
            return Some(theme);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_names_extensions_and_folders() {
        let dir = tempfile::tempdir().unwrap();
        let theme_json = dir.path().join("icons.json");
        fs::write(
            &theme_json,
            r#"{
                "iconDefinitions": {
                    "file": { "iconPath": "./icons/file.svg" },
                    "folder": { "iconPath": "./icons/folder.svg" },
                    "folder-open": { "iconPath": "./icons/folder-open.svg" },
                    "folder-src": { "iconPath": "./icons/folder-src.svg" },
                    "folder-src-open": { "iconPath": "./icons/folder-src-open.svg" },
                    "rust": { "iconPath": "./icons/rust.svg" },
                    "toml": { "iconPath": "./icons/toml.svg" },
                    "test-ts": { "iconPath": "./icons/test-ts.svg" },
                    "ts": { "iconPath": "./icons/ts.svg" },
                    "ts-light": { "iconPath": "./icons/ts-light.svg" }
                },
                "file": "file",
                "folder": "folder",
                "folderExpanded": "folder-open",
                "folderNames": { "src": "folder-src" },
                "folderNamesExpanded": { "src": "folder-src-open" },
                "fileNames": { "Cargo.toml": "toml" },
                "fileExtensions": { "rs": "rust", "test.ts": "test-ts", "ts": "ts" },
                "light": {
                    "fileExtensions": { "ts": "ts-light" }
                }
            }"#,
        )
        .unwrap();

        let theme = parse_vscode_icon_theme(&theme_json, "Test Theme").unwrap();
        assert!(theme
            .resolve_icon("Cargo.toml", false, false, true)
            .unwrap()
            .ends_with("toml.svg"));
        assert!(theme
            .resolve_icon("main.rs", false, false, true)
            .unwrap()
            .ends_with("rust.svg"));
        assert!(theme
            .resolve_icon("app.test.ts", false, false, true)
            .unwrap()
            .ends_with("test-ts.svg"));
        assert!(theme
            .resolve_icon("app.ts", false, false, false)
            .unwrap()
            .ends_with("ts-light.svg"));
        assert!(theme
            .resolve_icon("src", true, false, true)
            .unwrap()
            .ends_with("folder-src.svg"));
        assert!(theme
            .resolve_icon("src", true, true, true)
            .unwrap()
            .ends_with("folder-src-open.svg"));
        assert!(theme
            .resolve_icon("unknown.xyz", false, false, true)
            .unwrap()
            .ends_with("file.svg"));
    }
}
