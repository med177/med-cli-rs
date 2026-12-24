//! `plugin` alt komutu (CLI arayüz katmanı).

use super::prelude::*;

#[derive(Subcommand)]
pub enum PluginAction {
    List,
    Dir,
    Info {
        id: String,
    },
    InitSample,
    /// `wasmi` sandbox'ta çalışan örnek bir `.wasm` eklenti şablonu oluşturur
    InitWasm {
        #[arg(long)]
        dir: Option<String>,
    },
    /// Git URL üzerinden eklenti kurar veya günceller
    Install {
        url: String,
        #[arg(long)]
        dir: Option<String>,
    },
    /// `plugin.json` manifest dosyasını şema kurallarına göre doğrular
    Validate {
        manifest: String,
    },
    /// WASM eklentisini `wasmi` sandbox ortamında yakıt sınırı ile çalıştırır
    RunWasm {
        wasm_file: String,
        #[arg(short, long, default_value = "run")]
        func: String,
        #[arg(long, default_value = "100000")]
        fuel: u64,
        args: Vec<i64>,
    },
    Run {
        id: String,
        /// Manifestte bildirilen izinleri onayla (ör. `--allow-perms network,fs_read` veya `*`)
        #[arg(long)]
        allow_perms: Option<String>,
        #[clap(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

pub async fn run(action: PluginAction) -> Result<()> {
    match action {
        PluginAction::List => {
            let plugins = discover_plugins();
            emit_data(&plugins.iter().map(|p| &p.manifest).collect::<Vec<_>>());
            out!("{}", format_plugins_list(&plugins));
        }
        PluginAction::Dir => {
            out!("{}", default_plugins_dir().display());
        }
        PluginAction::Info { id } => {
            let plugin = find_plugin(&id)?;
            out!("{}", format_vector_pretty(&plugin.manifest)?);
        }
        PluginAction::InitSample => {
            let dir = create_sample_plugin(&default_plugins_dir())?;
            out!("Örnek eklenti oluşturuldu: {}", dir.display());
        }
        PluginAction::InitWasm { dir } => {
            let root = dir.map(PathBuf::from).unwrap_or_else(default_plugins_dir);
            let created = create_sample_wasm_plugin(&root)?;
            emit_data(&serde_json::json!({ "dir": created.to_string_lossy() }));
            out!("Örnek WASM eklentisi oluşturuldu: {}", created.display());
        }
        PluginAction::Install { url, dir } => {
            let target = dir.as_deref().map(Path::new);
            let (dest, manifest) = install_plugin_from_git(&url, target)?;
            emit_data(&manifest);
            out!(
                "✓ Eklenti kuruldu: {} v{} -> {}",
                manifest.id,
                manifest.version,
                dest.display()
            );
        }
        PluginAction::Validate { manifest } => {
            let report = validate_plugin_manifest(Path::new(&manifest))?;
            emit_data(&report);
            if report.valid {
                out!("✓ Manifest geçerli: {}", report.path);
            } else {
                out!("✗ Manifest geçersiz: {}", report.path);
                for e in &report.errors {
                    out!("  Hata: {}", e);
                }
            }
            for w in &report.warnings {
                out!("  Uyarı: {}", w);
            }
            if !report.valid {
                bail!("Manifest doğrulaması başarısız.");
            }
        }
        PluginAction::RunWasm {
            wasm_file,
            func,
            fuel,
            args,
        } => {
            let res = run_wasm_plugin(Path::new(&wasm_file), &func, &args, fuel)?;
            emit_data(&res);
            out!(
                "WASM {}::{} -> {:?} (yakıt: {}, {} ms)",
                res.module_path,
                res.function,
                res.result,
                res.fuel_consumed,
                res.elapsed_ms
            );
        }
        PluginAction::Run {
            id,
            allow_perms,
            args,
        } => {
            let plugin = find_plugin(&id)?;
            let granted: Vec<String> = allow_perms
                .unwrap_or_default()
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let (requested, missing) =
                check_plugin_permissions(&plugin.dir.join("plugin.json"), &granted)?;
            if !requested.is_empty() && !missing.is_empty() {
                bail!(
                    "Eklenti '{}' şu izinleri gerektiriyor: {:?}. Onaylamak için --allow-perms {} ekleyin.",
                    plugin.manifest.id,
                    missing,
                    missing.join(",")
                );
            }
            if plugin.manifest.runtime.eq_ignore_ascii_case("wasm") {
                let wasm_path = plugin.dir.join(&plugin.manifest.command);
                let i_args: Vec<i64> = args.iter().filter_map(|s| s.parse().ok()).collect();
                let res = run_wasm_plugin(&wasm_path, "run", &i_args, 200_000)?;
                emit_data(&res);
                out!(
                    "WASM {} -> {:?} (yakıt: {}, {} ms)",
                    plugin.manifest.id,
                    res.result,
                    res.fuel_consumed,
                    res.elapsed_ms
                );
                return Ok(());
            }
            let res = run_plugin(&plugin, &args)?;
            if !res.stdout.is_empty() {
                outp!("{}", res.stdout);
            }
            if !res.stderr.is_empty() {
                eprint!("{}", res.stderr);
            }
            if res.exit_code != 0 {
                bail!(
                    "Eklenti hata koduyla sonlandı: {} ({} ms)",
                    res.exit_code,
                    res.elapsed_ms
                );
            }
        }
    }
    Ok(())
}
