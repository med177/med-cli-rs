//! Eklenti ekosistemi yol haritası:
//! - Git URL üzerinden uzaktan eklenti kurulumu (`install_plugin_from_git`)
//! - Manifest şema doğrulaması (`validate_plugin_manifest`)
//! - İzin bildirimi ve onay kontrolü (`check_plugin_permissions`)
//! - Paylaşılan `wasmi::Engine` ve `(PathBuf, SystemTime)` LRU modül önbellekli
//!   yakıt (fuel) sınırlı WASM sandbox çalıştırıcı (`run_wasm_plugin`)

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime};
use wasmi::{Config, Engine, Linker, Module, Store};

use crate::tools::plugins::{default_plugins_dir, load_plugin_manifest, PluginManifest};

/// Desteklenen eklenti izin tanımları.
pub const KNOWN_PERMISSIONS: &[&str] = &["network", "fs_read", "fs_write", "exec"];

/// Önbellekte tutulacak varsayılan en fazla derlenmiş `wasmi::Module` sayısı.
pub const DEFAULT_WASM_MODULE_CACHE_CAPACITY: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct WasmCacheKey {
    path: PathBuf,
    modified: SystemTime,
}

struct CachedWasmModule {
    module: Module,
    last_used_seq: u64,
}

struct WasmModuleCache {
    capacity: usize,
    seq: u64,
    entries: HashMap<WasmCacheKey, CachedWasmModule>,
    /// Önbellek isabetinde pahalı `fs::canonicalize` çağrısını atlamak için yol eşlemesi.
    path_aliases: HashMap<PathBuf, PathBuf>,
}

impl WasmModuleCache {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            seq: 0,
            entries: HashMap::new(),
            path_aliases: HashMap::new(),
        }
    }

    fn get(&mut self, key: &WasmCacheKey) -> Option<Module> {
        let entry = self.entries.get_mut(key)?;
        self.seq = self.seq.wrapping_add(1);
        entry.last_used_seq = self.seq;
        Some(entry.module.clone())
    }

    fn get_by_raw_path(&mut self, raw_path: &Path, modified: SystemTime) -> Option<Module> {
        let canon = self.path_aliases.get(raw_path)?;
        let key = WasmCacheKey {
            path: canon.clone(),
            modified,
        };
        let entry = self.entries.get_mut(&key)?;
        self.seq = self.seq.wrapping_add(1);
        entry.last_used_seq = self.seq;
        Some(entry.module.clone())
    }

    fn insert(&mut self, key: WasmCacheKey, module: Module) {
        if self.entries.len() >= self.capacity && !self.entries.contains_key(&key) {
            if let Some(evict_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_seq)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&evict_key);
                let still_present = self.entries.keys().any(|k| k.path == evict_key.path);
                if !still_present {
                    self.path_aliases.retain(|_, v| v != &evict_key.path);
                }
            }
        }
        self.seq = self.seq.wrapping_add(1);
        self.entries.insert(
            key,
            CachedWasmModule {
                module,
                last_used_seq: self.seq,
            },
        );
    }

    fn record_alias(&mut self, raw_path: PathBuf, canon_path: PathBuf) {
        self.path_aliases.insert(raw_path, canon_path);
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.path_aliases.clear();
        self.seq = 0;
    }
}

fn shared_wasm_engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut cfg = Config::default();
        cfg.consume_fuel(true);
        cfg.compilation_mode(wasmi::CompilationMode::Eager);
        Engine::new(&cfg)
    })
}

fn global_wasm_module_cache() -> &'static Mutex<WasmModuleCache> {
    static CACHE: OnceLock<Mutex<WasmModuleCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(WasmModuleCache::new(DEFAULT_WASM_MODULE_CACHE_CAPACITY)))
}

fn canonical_wasm_path(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn load_or_compile_wasm_module(engine: &Engine, wasm_path: &Path) -> Result<Module> {
    let meta = fs::metadata(wasm_path)
        .with_context(|| format!("WASM dosyası okunamadı: {}", wasm_path.display()))?;
    let modified = meta.modified().ok();

    if let Some(modified) = modified {
        let mut cache = global_wasm_module_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(module) = cache.get_by_raw_path(wasm_path, modified) {
            return Ok(module);
        }
    }

    let canon_path = modified.map(|_| canonical_wasm_path(wasm_path));
    if let (Some(ref canon), Some(modified)) = (&canon_path, modified) {
        let mut cache = global_wasm_module_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let key = WasmCacheKey {
            path: canon.clone(),
            modified,
        };
        if let Some(module) = cache.get(&key) {
            cache.record_alias(wasm_path.to_path_buf(), canon.clone());
            return Ok(module);
        }
    }

    let bytes = fs::read(wasm_path)
        .with_context(|| format!("WASM dosyası okunamadı: {}", wasm_path.display()))?;
    let module =
        Module::new(engine, &bytes).map_err(|e| anyhow!("WASM modülü derlenemedi: {}", e))?;

    if let (Some(canon), Some(modified)) = (canon_path, modified) {
        let mut cache = global_wasm_module_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        cache.record_alias(wasm_path.to_path_buf(), canon.clone());
        cache.insert(
            WasmCacheKey {
                path: canon,
                modified,
            },
            module.clone(),
        );
    }
    Ok(module)
}

/// Önbellekteki derlenmiş WASM modülü sayısını döner.
pub fn wasm_module_cache_len() -> usize {
    global_wasm_module_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .len()
}

/// Derlenmiş WASM modülü LRU önbelleğini temizler.
pub fn clear_wasm_module_cache() {
    global_wasm_module_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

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

/// Bir `.wasm` modülünü paylaşılan `wasmi::Engine` ve LRU modül önbelleği kullanarak
/// yakıt (fuel) sınırı ile çalıştırır. Her çağrı izole bir `Store` alır; dış ağ,
/// dosya sistemi veya süreç erişimi sağlanmaz (tam yalıtım).
pub fn run_wasm_plugin(
    wasm_path: &Path,
    func_name: &str,
    i64_args: &[i64],
    fuel_limit: u64,
) -> Result<WasmRunResult> {
    let started = Instant::now();
    let engine = shared_wasm_engine();
    let module = load_or_compile_wasm_module(engine, wasm_path)?;

    let mut store = Store::new(engine, ());
    store
        .set_fuel(fuel_limit.max(1_000))
        .map_err(|e| anyhow!("Yakıt sınırı ayarlanamadı: {}", e))?;
    let linker = <Linker<()>>::new(engine);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn wasm_lru_cache_eviction_and_mtime_invalidation() {
        let engine = shared_wasm_engine();
        let module = Module::new(engine, SAMPLE_WASM_ADD).expect("sample wasm derlenemedi");

        let mut cache = WasmModuleCache::new(2);
        let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(20);
        let ka = WasmCacheKey {
            path: PathBuf::from("a.wasm"),
            modified: t1,
        };
        let kb = WasmCacheKey {
            path: PathBuf::from("b.wasm"),
            modified: t1,
        };
        let kc = WasmCacheKey {
            path: PathBuf::from("c.wasm"),
            modified: t1,
        };
        let ka_new = WasmCacheKey {
            path: PathBuf::from("a.wasm"),
            modified: t2,
        };

        cache.insert(ka.clone(), module.clone());
        cache.insert(kb.clone(), module.clone());
        // ka yeniden kullanıldığı için en eski b olmalı.
        assert!(cache.get(&ka).is_some());
        cache.insert(kc.clone(), module.clone());
        assert_eq!(cache.len(), 2);
        assert!(cache.get(&ka).is_some());
        assert!(cache.get(&kb).is_none());
        assert!(cache.get(&kc).is_some());

        // Farklı mtime anahtarı yeni giriş olarak ele alınmalı.
        assert!(cache.get(&ka_new).is_none());
    }

    #[test]
    fn run_wasm_plugin_reuses_cache_and_isolates_store() {
        clear_wasm_module_cache();
        let dir = std::env::temp_dir().join(format!(
            "zez_wasm_cache_{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let wasm_path = dir.join("add.wasm");
        fs::write(&wasm_path, SAMPLE_WASM_ADD).unwrap();

        let r1 = run_wasm_plugin(&wasm_path, "run", &[19, 23], 200_000).expect("r1");
        let r2 = run_wasm_plugin(&wasm_path, "run", &[100, 23], 200_000).expect("r2");
        assert_eq!(r1.result, Some(42));
        assert_eq!(r2.result, Some(123));
        assert_eq!(r1.fuel_consumed, r2.fuel_consumed);
        assert_eq!(wasm_module_cache_len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
