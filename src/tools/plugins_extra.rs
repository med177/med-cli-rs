//! Eklenti ekosistemi yol haritası:
//! - Git URL üzerinden uzaktan eklenti kurulumu (`install_plugin_from_git`)
//! - Manifest şema doğrulaması (`validate_plugin_manifest`)
//! - İzin bildirimi ve onay kontrolü (`check_plugin_permissions`)
//! - `wasmi` ile yakıt (fuel) sınırlı WASM sandbox çalıştırıcı (`run_wasm_plugin`)

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use wasmi::{Config, Engine, Linker, Module, Store};

use crate::tools::plugins::{default_plugins_dir, load_plugin_manifest, PluginManifest};

/// Desteklenen eklenti izin tanımları.
pub const KNOWN_PERMISSIONS: &[&str] = &["network", "fs_read", "fs_write", "exec"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestValidationReport {
    pub valid: bool,
    pub path: String,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// `plugin.json` manifest dosyasını JSON Schema kurallarına göre doğrular.
pub fn validate_plugin_manifest(manifest_path: &Path) -> Result<ManifestValidationReport> {
    let raw = fs::read_to_string(manifest_path)
        .with_context(|| format!("Manifest okunamadı: {}", manifest_path.display()))?;
    let val: Value =
        serde_json::from_str(&raw).map_err(|e| anyhow!("Manifest geçerli JSON değil: {}", e))?;

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let Some(obj) = val.as_object() else {
        return Ok(ManifestValidationReport {
            valid: false,
            path: manifest_path.to_string_lossy().to_string(),
            errors: vec!["Kök değer bir JSON nesnesi olmalıdır.".to_string()],
            warnings,
        });
    };

    for req in ["id", "name", "command"] {
        match obj.get(req).and_then(|v| v.as_str()) {
            Some(s) if !s.trim().is_empty() => {}
            _ => errors.push(format!("Zorunlu alan eksik veya boş: '{}'", req)),
        }
    }
    if let Some(id) = obj.get("id").and_then(|v| v.as_str()) {
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            errors.push("id yalnızca harf, rakam, '-' ve '_' içerebilir.".to_string());
        }
    }
    if let Some(rt) = obj.get("runtime").and_then(|v| v.as_str()) {
        if !matches!(rt, "exec" | "wasm" | "") {
            errors.push(format!(
                "Geçersiz runtime değeri: '{}' (exec veya wasm)",
                rt
            ));
        }
    }
    if let Some(perms) = obj.get("permissions").and_then(|v| v.as_array()) {
        for p in perms {
            if let Some(ps) = p.as_str() {
                if !KNOWN_PERMISSIONS.contains(&ps) {
                    warnings.push(format!("Bilinmeyen izin tanımı: '{}'", ps));
                }
            }
        }
    } else {
        warnings.push("İzin listesi ('permissions') tanımlanmamış.".to_string());
    }
    if obj
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .is_empty()
    {
        warnings.push("'description' alanı boş.".to_string());
    }

    Ok(ManifestValidationReport {
        valid: errors.is_empty(),
        path: manifest_path.to_string_lossy().to_string(),
        errors,
        warnings,
    })
}

/// Bir eklentinin manifestinde bildirdiği izinleri döndürür ve onay durumunu denetler.
pub fn check_plugin_permissions(
    manifest_path: &Path,
    granted: &[String],
) -> Result<(Vec<String>, Vec<String>)> {
    let raw = fs::read_to_string(manifest_path)?;
    let val: Value = serde_json::from_str(&raw)?;
    let requested: Vec<String> = val
        .get("permissions")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<String> = requested
        .iter()
        .filter(|p| {
            !granted
                .iter()
                .any(|g| g == "*" || g.eq_ignore_ascii_case(p))
        })
        .cloned()
        .collect();
    Ok((requested, missing))
}

/// Git URL'den eklenti deposunu `plugins` dizinine kurar veya günceller.
pub fn install_plugin_from_git(
    git_url: &str,
    target_root: Option<&Path>,
) -> Result<(PathBuf, PluginManifest)> {
    let url = git_url.trim();
    if url.is_empty() {
        bail!("Git URL boş olamaz.");
    }
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("git@")) {
        bail!("Yalnızca https://, http:// veya git@ URL'leri desteklenir.");
    }
    let root = target_root
        .map(|p| p.to_path_buf())
        .unwrap_or_else(default_plugins_dir);
    fs::create_dir_all(&root)?;

    let repo_name = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("plugin")
        .trim_end_matches(".git");
    if repo_name.is_empty() || repo_name.contains("..") {
        bail!("URL'den güvenli klasör adı türetilemedi.");
    }
    let dest = root.join(repo_name);

    let out = if dest.join(".git").is_dir() {
        Command::new("git")
            .arg("-C")
            .arg(&dest)
            .args(["pull", "--ff-only"])
            .output()
            .context("git pull çalıştırılamadı")?
    } else {
        Command::new("git")
            .args(["clone", "--depth", "1", url])
            .arg(&dest)
            .output()
            .context("git clone çalıştırılamadı")?
    };

    if !out.status.success() {
        bail!(
            "Git işlemi başarısız: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let manifest_path = dest.join("plugin.json");
    if !manifest_path.is_file() {
        bail!("Depoda plugin.json bulunamadı: {}", manifest_path.display());
    }
    let manifest = load_plugin_manifest(&manifest_path)?;
    Ok((dest, manifest))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmRunResult {
    pub module_path: String,
    pub function: String,
    pub args: Vec<i64>,
    pub result: Option<i64>,
    pub fuel_consumed: u64,
    pub elapsed_ms: u128,
}

/// Bir `.wasm` modülünü `wasmi` sandbox ortamında yakıt (fuel) sınırı ile çalıştırır.
/// Dış ağ, dosya sistemi veya süreç erişimi sağlanmaz (tam yalıtım).
pub fn run_wasm_plugin(
    wasm_path: &Path,
    func_name: &str,
    i64_args: &[i64],
    fuel_limit: u64,
) -> Result<WasmRunResult> {
    let bytes = fs::read(wasm_path)
        .with_context(|| format!("WASM dosyası okunamadı: {}", wasm_path.display()))?;
    let started = Instant::now();

    let mut cfg = Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module =
        Module::new(&engine, &bytes).map_err(|e| anyhow!("WASM modülü derlenemedi: {}", e))?;

    let mut store = Store::new(&engine, ());
    store
        .set_fuel(fuel_limit.max(1_000))
        .map_err(|e| anyhow!("Yakıt sınırı ayarlanamadı: {}", e))?;
    let linker = <Linker<()>>::new(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| anyhow!("WASM örneği başlatılamadı: {}", e))?;

    let func = instance
        .get_func(&store, func_name)
        .ok_or_else(|| anyhow!("WASM dışa aktarılan fonksiyon bulunamadı: '{}'", func_name))?;

    let ty = func.ty(&store);
    let params_val: Vec<wasmi::Val> = ty
        .params()
        .iter()
        .enumerate()
        .map(|(i, vt)| {
            let v = i64_args.get(i).copied().unwrap_or(0);
            match vt {
                wasmi::ValType::I32 => wasmi::Val::I32(v as i32),
                wasmi::ValType::I64 => wasmi::Val::I64(v),
                _ => wasmi::Val::I32(v as i32),
            }
        })
        .collect();
    let mut results: Vec<wasmi::Val> = ty
        .results()
        .iter()
        .map(|vt| match vt {
            wasmi::ValType::I64 => wasmi::Val::I64(0),
            _ => wasmi::Val::I32(0),
        })
        .collect();

    func.call(&mut store, &params_val, &mut results)
        .map_err(|e| anyhow!("WASM çalıştırma hatası: {}", e))?;

    let remaining = store.get_fuel().unwrap_or(0);
    let result = results.first().and_then(|v| match v {
        wasmi::Val::I32(x) => Some(*x as i64),
        wasmi::Val::I64(x) => Some(*x),
        _ => None,
    });

    Ok(WasmRunResult {
        module_path: wasm_path.to_string_lossy().to_string(),
        function: func_name.to_string(),
        args: i64_args.to_vec(),
        result,
        fuel_consumed: fuel_limit.max(1_000).saturating_sub(remaining),
        elapsed_ms: started.elapsed().as_millis(),
    })
}

/// Örnek WASM eklenti şablonu: `(func (export "run") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add)`.
const SAMPLE_WASM_ADD: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic + version 1
    0x01, 0x07, 0x01, 0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7f, // type: (i32, i32) -> i32
    0x03, 0x02, 0x01, 0x00, // function section
    0x07, 0x07, 0x01, 0x03, b'r', b'u', b'n', 0x00, 0x00, // export "run"
    0x0a, 0x09, 0x01, 0x07, 0x00, 0x20, 0x00, 0x20, 0x01, 0x6a,
    0x0b, // code: local.get 0; local.get 1; i32.add
];

/// Verilen eklenti kök dizininde `wasmi` sandbox'ta çalışan örnek bir `.wasm` eklenti şablonu oluşturur.
pub fn create_sample_wasm_plugin(plugins_root: &Path) -> Result<PathBuf> {
    let dir = plugins_root.join("sample-wasm-plugin");
    fs::create_dir_all(&dir)?;
    let wasm_path = dir.join("plugin.wasm");
    fs::write(&wasm_path, SAMPLE_WASM_ADD)?;

    let manifest = serde_json::json!({
        "id": "sample-wasm-plugin",
        "name": "Örnek WASM Eklentisi",
        "name_en": "Sample WASM Plugin",
        "description": "Yakıt sınırlı wasmi sandbox içinde iki tam sayıyı toplayan örnek eklenti (run).",
        "description_en": "Sample fuel-limited wasmi sandbox plugin adding two integers (run).",
        "version": "1.0.0",
        "runtime": "wasm",
        "command": "plugin.wasm",
        "permissions": [],
        "platforms": ["windows", "linux", "macos"],
        "requires": [],
        "args": [],
        "params": [
            {
                "name": "a",
                "label": "Sayı A",
                "label_en": "Number A",
                "flag": "",
                "default": "19",
                "required": true,
                "placeholder": "19",
                "kind": "text"
            },
            {
                "name": "b",
                "label": "Sayı B",
                "label_en": "Number B",
                "flag": "",
                "default": "23",
                "required": true,
                "placeholder": "23",
                "kind": "text"
            }
        ]
    });
    fs::write(
        dir.join("plugin.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;

    let readme = "# Örnek WASM Eklentisi\n\nBu eklenti `wasmi` sandbox içinde ağ ve dosya erişimi olmadan çalışır.\n\nÇalıştırmak için:\n\n```powershell\nzez plugin run sample-wasm-plugin 19 23\n```\n";
    fs::write(dir.join("README.md"), readme)?;
    Ok(dir)
}
