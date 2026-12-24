use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::tools::config::gui_config_path;

/// Eklenti manifestinde (`plugin.json`) tanımlanan tek bir girdi parametresi.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginParam {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub label_en: String,
    #[serde(default)]
    pub flag: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub placeholder: String,
    /// İsteğe bağlı alan türü: `"text"`, `"file"`, `"dir"`, `"save_file"`.
    /// Boş bırakılırsa ad/etiket/placeholder'dan otomatik tahmin edilir.
    #[serde(default)]
    pub kind: String,
}

impl PluginParam {
    pub fn display_label(&self, english: bool) -> &str {
        if english && !self.label_en.trim().is_empty() {
            &self.label_en
        } else if !self.label.trim().is_empty() {
            &self.label
        } else {
            &self.name
        }
    }

    /// GUI'de dosya/klasör seçici buton gösterilip gösterilmeyeceğini döndürür:
    /// `"file"`, `"dir"`, `"save_file"` veya `"text"`.
    pub fn effective_kind(&self) -> &'static str {
        match self.kind.trim().to_ascii_lowercase().as_str() {
            "file" => return "file",
            "dir" | "directory" | "folder" => return "dir",
            "save_file" | "save" | "output_file" => return "save_file",
            "text" | "string" => return "text",
            _ => {}
        }

        let name = self.name.to_ascii_lowercase();
        let flag = self.flag.trim_start_matches('-').to_ascii_lowercase();
        let label = format!("{} {}", self.label, self.label_en).to_lowercase();
        let ph = self.placeholder.to_ascii_lowercase();

        let is_dir_name = matches!(
            name.as_str(),
            "dir" | "directory" | "folder" | "repo" | "out_dir" | "output_dir" | "root"
        ) || matches!(
            flag.as_str(),
            "dir" | "directory" | "folder" | "repo" | "out-dir" | "output-dir"
        );
        if is_dir_name
            || label.contains("klasör")
            || label.contains("dizin")
            || label.contains("folder")
            || label.contains("directory")
            || label.contains("repo")
        {
            // Eğer "out" özellikle bir dosya uzantısı belirtmiyorsa klasör olarak kabul et
            if !label.contains(".md") && !label.contains(".json") && !label.contains(".sql") {
                return "dir";
            }
        }

        let is_output_file = matches!(name.as_str(), "out" | "output")
            || matches!(flag.as_str(), "out" | "output")
            || label.contains("çıktı .")
            || label.contains("output .")
            || label.contains("çıktı görsel")
            || label.contains("output image");
        if is_output_file {
            return "save_file";
        }

        let is_input_file = matches!(
            name.as_str(),
            "file" | "db" | "input" | "collection" | "env_file" | "pdf" | "image" | "csv" | "path"
        ) || matches!(
            flag.as_str(),
            "file" | "db" | "input" | "collection" | "env" | "pdf" | "image"
        ) || label.contains("dosya")
            || label.contains("file")
            || label.contains("veritabanı")
            || label.contains("görsel")
            || ph.contains(".db")
            || ph.contains(".csv")
            || ph.contains(".json")
            || ph.contains(".pdf")
            || ph.contains(".png")
            || ph.contains(".webp")
            || ph.contains(".env");
        if is_input_file {
            return "file";
        }

        "text"
    }
}

/// Harici eklentinin `plugin.json` manifest yapısı.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default = "default_version")]
    pub version: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub params: Vec<PluginParam>,
    /// Desteklenen platformlar (`"windows"`, `"linux"`, `"macos"`). Boşsa tüm platformlar.
    #[serde(default)]
    pub platforms: Vec<String>,
    /// Çalışması için gereken dış komutlar/araçlar (ör. `["node", "docker"]`).
    /// Boş bırakılırsa `command` yerel dosya değilse otomatik kontrol edilir.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Çalıştırma ortamı: `"exec"` (varsayılan) veya `"wasm"` (sandboxed wasmi).
    #[serde(default = "default_runtime")]
    pub runtime: String,
    /// İstenen izinler (`"network"`, `"fs_read"`, `"fs_write"`, `"exec"`).
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Eksik gereksinim olduğunda gösterilecek kurulum ipucu (Türkçe).
    #[serde(default)]
    pub install_hint: String,
    /// Eksik gereksinim olduğunda gösterilecek kurulum ipucu (İngilizce).
    #[serde(default)]
    pub install_hint_en: String,
}

fn default_runtime() -> String {
    "exec".to_string()
}

fn default_version() -> String {
    "0.1.0".to_string()
}

impl PluginManifest {
    pub fn display_name(&self, english: bool) -> &str {
        if english && !self.name_en.trim().is_empty() {
            &self.name_en
        } else {
            &self.name
        }
    }

    pub fn display_description(&self, english: bool) -> &str {
        if english && !self.description_en.trim().is_empty() {
            &self.description_en
        } else {
            &self.description
        }
    }

    pub fn display_install_hint(&self, english: bool) -> &str {
        if english && !self.install_hint_en.trim().is_empty() {
            &self.install_hint_en
        } else {
            &self.install_hint
        }
    }
}

/// Bir eklentinin mevcut cihazda çalışabilirlik durumu.
#[derive(Clone, Debug, Serialize)]
pub struct PluginEnvStatus {
    pub current_platform: String,
    pub supported_platforms: Vec<String>,
    pub platform_ok: bool,
    pub present_deps: Vec<String>,
    pub missing_deps: Vec<String>,
    pub ready: bool,
}

fn command_exists_in_path(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    let direct = Path::new(trimmed);
    if direct.is_absolute() && direct.is_file() {
        return true;
    }
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    #[cfg(target_os = "windows")]
    let exts: &[&str] = &["", ".exe", ".cmd", ".bat", ".com"];
    #[cfg(not(target_os = "windows"))]
    let exts: &[&str] = &[""];

    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = if ext.is_empty() {
                dir.join(trimmed)
            } else {
                dir.join(format!("{}{}", trimmed, ext))
            };
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

/// Eklentinin platform uyumluluğunu ve gereken dış araçların kurulu olup olmadığını denetler.
pub fn check_plugin_requirements(plugin: &LoadedPlugin) -> PluginEnvStatus {
    let current = std::env::consts::OS.to_string();
    let supported_platforms: Vec<String> = if plugin.manifest.platforms.is_empty() {
        vec![
            "windows".to_string(),
            "linux".to_string(),
            "macos".to_string(),
        ]
    } else {
        plugin
            .manifest
            .platforms
            .iter()
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|p| !p.is_empty())
            .collect()
    };

    let platform_ok = plugin.manifest.platforms.is_empty()
        || supported_platforms
            .iter()
            .any(|p| p == "all" || p == "any" || p == &current);

    let deps_to_check: Vec<String> = if !plugin.manifest.requires.is_empty() {
        plugin.manifest.requires.clone()
    } else {
        let local = plugin.dir.join(&plugin.manifest.command);
        if local.is_file() {
            Vec::new()
        } else {
            vec![plugin.manifest.command.clone()]
        }
    };

    let mut present_deps = Vec::new();
    let mut missing_deps = Vec::new();
    for dep in deps_to_check {
        let clean = dep.trim().to_string();
        if clean.is_empty() {
            continue;
        }
        if plugin.dir.join(&clean).is_file() || command_exists_in_path(&clean) {
            present_deps.push(clean);
        } else {
            missing_deps.push(clean);
        }
    }

    let ready = platform_ok && missing_deps.is_empty();
    PluginEnvStatus {
        current_platform: current,
        supported_platforms,
        platform_ok,
        present_deps,
        missing_deps,
        ready,
    }
}

/// Diskte keşfedilmiş ve çalıştırılmaya hazır eklenti.
#[derive(Clone, Debug)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,
    pub dir: PathBuf,
    pub manifest_path: PathBuf,
}

/// Eklenti çalıştırma sonucu.
#[derive(Clone, Debug, Serialize)]
pub struct PluginRunResult {
    pub id: String,
    pub exit_code: i32,
    pub elapsed_ms: u128,
    pub stdout: String,
    pub stderr: String,
}

/// Kullanıcının varsayılan eklenti klasörü (`<config_dir>/zez/plugins`).
pub fn default_plugins_dir() -> PathBuf {
    gui_config_path()
        .parent()
        .map(|p| p.join("plugins"))
        .unwrap_or_else(|| PathBuf::from("plugins"))
}

/// Eklentilerin aranacağı dizinler (kullanıcı dizini, yerel `./plugins` ve exe yanı `plugins`).
pub fn plugin_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let user_dir = default_plugins_dir();
    dirs.push(user_dir);

    let cwd_plugins = PathBuf::from("plugins");
    if cwd_plugins.exists() && !dirs.iter().any(|d| d == &cwd_plugins) {
        dirs.push(cwd_plugins);
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let exe_plugins = parent.join("plugins");
            if exe_plugins.exists() && !dirs.iter().any(|d| d == &exe_plugins) {
                dirs.push(exe_plugins);
            }
        }
    }
    dirs
}

/// Tek bir `plugin.json` dosyasını okuyup doğrular.
pub fn load_plugin_manifest(manifest_path: &Path) -> Result<PluginManifest> {
    let raw = fs::read_to_string(manifest_path)
        .with_context(|| format!("Manifest okunamadı: {}", manifest_path.display()))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let manifest: PluginManifest = serde_json::from_str(trimmed)
        .with_context(|| format!("Manifest JSON hatası ({}):", manifest_path.display()))?;
    if manifest.id.trim().is_empty() {
        bail!(
            "Eklenti 'id' alanı boş olamaz ({})",
            manifest_path.display()
        );
    }
    if manifest.command.trim().is_empty() {
        bail!(
            "Eklenti 'command' alanı boş olamaz ({})",
            manifest_path.display()
        );
    }
    Ok(manifest)
}

/// Tüm arama dizinlerindeki geçerli `*/plugin.json` eklentilerini keşfeder.
/// Aynı `id` birden fazla dizinde varsa ilk bulunan (kullanıcı dizini öncelikli) korunur.
pub fn discover_plugins() -> Vec<LoadedPlugin> {
    let mut found: BTreeMap<String, LoadedPlugin> = BTreeMap::new();
    for root in plugin_search_dirs() {
        discover_plugins_in_dir(&root, &mut found);
    }
    found.into_values().collect()
}

pub fn discover_plugins_in_dir(root: &Path, out: &mut BTreeMap<String, LoadedPlugin>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("plugin.json");
        if !manifest_path.is_file() {
            continue;
        }
        if let Ok(manifest) = load_plugin_manifest(&manifest_path) {
            let id = manifest.id.trim().to_string();
            out.entry(id).or_insert_with(|| LoadedPlugin {
                manifest,
                dir,
                manifest_path,
            });
        }
    }
}

/// `id` ile kayıtlı eklentiyi bulur.
pub fn find_plugin(id: &str) -> Result<LoadedPlugin> {
    let needle = id.trim();
    discover_plugins()
        .into_iter()
        .find(|p| p.manifest.id.eq_ignore_ascii_case(needle))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Eklenti bulunamadı: '{}' (dizin: {})",
                needle,
                default_plugins_dir().display()
            )
        })
}

/// Manifestteki parametrelerden argüman listesi üretir ve harici süreci çalıştırır.
pub fn run_plugin(plugin: &LoadedPlugin, user_args: &[String]) -> Result<PluginRunResult> {
    let start = Instant::now();
    let cmd_path = plugin.dir.join(&plugin.manifest.command);
    let executable = if cmd_path.exists() {
        cmd_path.to_string_lossy().into_owned()
    } else {
        plugin.manifest.command.clone()
    };

    let mut cmd = Command::new(&executable);
    cmd.current_dir(&plugin.dir);
    for a in &plugin.manifest.args {
        cmd.arg(a);
    }
    for a in user_args {
        cmd.arg(a);
    }

    let output = cmd
        .output()
        .with_context(|| format!("Eklenti çalıştırılamadı: {}", executable))?;
    let exit_code = output.status.code().unwrap_or(-1);
    Ok(PluginRunResult {
        id: plugin.manifest.id.clone(),
        exit_code,
        elapsed_ms: start.elapsed().as_millis(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Eklenti listesini insan okunabilir tablo halinde biçimlendirir.
pub fn format_plugins_list(plugins: &[LoadedPlugin]) -> String {
    if plugins.is_empty() {
        return format!(
            "Henüz yüklü eklenti yok.\nEklenti dizini: {}\nÖrnek oluşturmak için: zez plugin init-sample",
            default_plugins_dir().display()
        );
    }
    let mut out = format!(
        "Bulunan eklenti sayısı: {}\n\nID                  SÜRÜM    AD                          AÇIKLAMA\n",
        plugins.len()
    );
    for p in plugins {
        out.push_str(&format!(
            "{:<19} {:<8} {:<27} {}\n",
            p.manifest.id, p.manifest.version, p.manifest.name, p.manifest.description
        ));
    }
    out
}

/// Belirtilen dizine örnek bir `hello-plugin` manifesti ve betiği oluşturur.
pub fn create_sample_plugin(plugins_root: &Path) -> Result<PathBuf> {
    let dir = plugins_root.join("hello-plugin");
    fs::create_dir_all(&dir)?;

    #[cfg(target_os = "windows")]
    let (command, args, script_name, script_body) = (
        "powershell",
        vec![
            "-NoProfile".to_string(),
            "-ExecutionPolicy".to_string(),
            "Bypass".to_string(),
            "-File".to_string(),
            "main.ps1".to_string(),
        ],
        "main.ps1",
        "param([string]$Name = 'Dünya')\nWrite-Output \"Merhaba, $Name! (zez eklentisi çalışıyor)\"\n",
    );

    #[cfg(not(target_os = "windows"))]
    let (command, args, script_name, script_body) = (
        "sh",
        vec!["main.sh".to_string()],
        "main.sh",
        "#!/bin/sh\nNAME=\"${2:-Dünya}\"\necho \"Merhaba, $NAME! (zez eklentisi çalışıyor)\"\n",
    );

    fs::write(dir.join(script_name), script_body)?;

    let manifest = PluginManifest {
        id: "hello-plugin".to_string(),
        name: "Merhaba Eklentisi".to_string(),
        name_en: "Hello Plugin".to_string(),
        description: "Örnek harici eklenti (manifest.json + betik)".to_string(),
        description_en: "Sample external plugin (plugin.json + script)".to_string(),
        version: "1.0.0".to_string(),
        command: command.to_string(),
        args,
        params: vec![PluginParam {
            name: "name".to_string(),
            label: "İsim".to_string(),
            label_en: "Name".to_string(),
            flag: "-Name".to_string(),
            default: "zez".to_string(),
            required: false,
            placeholder: "İsim girin...".to_string(),
            kind: "text".to_string(),
        }],
        platforms: vec![
            "windows".to_string(),
            "linux".to_string(),
            "macos".to_string(),
        ],
        requires: vec![command.to_string()],
        runtime: "exec".to_string(),
        permissions: vec!["exec".to_string()],
        install_hint: String::new(),
        install_hint_en: String::new(),
    };
    let json = serde_json::to_string_pretty(&manifest)?;
    fs::write(dir.join("plugin.json"), json)?;
    Ok(dir)
}
