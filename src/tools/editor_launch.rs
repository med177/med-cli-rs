//! VS Code `.vscode/launch.json` (JSONC) ayrıştırma ve komut çözümleme çekirdeği.
//!
//! `//` tek satır, `/* ... */` blok yorumlarını ve sondaki virgülleri (trailing comma)
//! destekler; `go`, `rust`/`lldb`/`cargo`, `node`, `python` ve genel yapılandırmaları
//! entegre terminalde çalıştırılabilir komutlara dönüştürür.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Çalıştırma eylemi türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchAction {
    Run,
    Build,
    Test,
}

/// `.vscode/launch.json` veya otomatik algılamadan elde edilen tek bir yapılandırma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub name: String,
    pub kind: String,
    pub request: String,
    pub mode: Option<String>,
    pub program: Option<String>,
    pub module: Option<String>,
    pub runtime_executable: Option<String>,
    pub runtime_args: Vec<String>,
    pub args: Vec<String>,
    pub cargo_args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub is_auto: bool,
}

/// Çözümlenmiş, entegre terminalde çalıştırılmaya hazır komut planı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub label: String,
    pub command: String,
    pub cwd: PathBuf,
}

/// JSONC metninden `//`, `/* ... */` yorumlarını ve nesne/dizi sonundaki virgülleri temizler.
/// String sabitleri (`"..."`) içindeki karakterlere dokunmaz.
pub fn strip_jsonc(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut no_comments = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < bytes.len() {
        let ch = bytes[i];
        if in_string {
            no_comments.push(ch as char);
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if ch == b'"' {
            in_string = true;
            no_comments.push('"');
            i += 1;
            continue;
        }

        if ch == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    if bytes[i] == b'\n' {
                        no_comments.push('\n');
                    }
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                continue;
            }
        }

        // UTF-8 çok baytlı karakterleri koru.
        let rest = &input[i..];
        if let Some(c) = rest.chars().next() {
            no_comments.push(c);
            i += c.len_utf8();
        } else {
            break;
        }
    }

    // Trailing comma temizliği (`, ]` veya `, }`) — string dışı alanlarda.
    let nb = no_comments.as_bytes();
    let mut cleaned = String::with_capacity(no_comments.len());
    let mut j = 0;
    in_string = false;
    escaped = false;

    while j < nb.len() {
        let ch = nb[j];
        if in_string {
            cleaned.push(ch as char);
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_string = false;
            }
            j += 1;
            continue;
        }
        if ch == b'"' {
            in_string = true;
            cleaned.push('"');
            j += 1;
            continue;
        }
        if ch == b',' {
            let mut k = j + 1;
            while k < nb.len() && matches!(nb[k], b' ' | b'\t' | b'\r' | b'\n') {
                k += 1;
            }
            if k < nb.len() && (nb[k] == b']' || nb[k] == b'}') {
                j += 1;
                continue;
            }
        }
        let rest = &no_comments[j..];
        if let Some(c) = rest.chars().next() {
            cleaned.push(c);
            j += c.len_utf8();
        } else {
            break;
        }
    }

    cleaned
}

fn json_string_array(val: Option<&Value>) -> Vec<String> {
    val.and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn json_env_pairs(val: Option<&Value>) -> Vec<(String, String)> {
    val.and_then(|v| v.as_object())
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| {
                    let s = match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => return None,
                    };
                    Some((k.clone(), s))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Proje kökündeki `.vscode/launch.json` dosyasını okuyup ayrıştırır.
/// Dosya yoksa boş liste döner.
pub fn load_vscode_launch_configs(project_root: &Path) -> Result<Vec<LaunchConfig>> {
    let launch_path = project_root.join(".vscode").join("launch.json");
    if !launch_path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&launch_path)
        .with_context(|| format!("launch.json okunamadı: {}", launch_path.display()))?;
    parse_vscode_launch_json(&raw)
}

/// JSONC biçimindeki `launch.json` metnini `LaunchConfig` listesine dönüştürür.
pub fn parse_vscode_launch_json(raw: &str) -> Result<Vec<LaunchConfig>> {
    let stripped = strip_jsonc(raw);
    let root: Value = serde_json::from_str(&stripped)
        .map_err(|e| anyhow::anyhow!("launch.json ayrıştırılamadı: {}", e))?;
    let Some(configs) = root.get("configurations").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for item in configs {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Launch")
            .to_string();
        let kind = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let request = obj
            .get("request")
            .and_then(|v| v.as_str())
            .unwrap_or("launch")
            .to_string();
        let mode = obj
            .get("mode")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let program = obj
            .get("program")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let module = obj
            .get("module")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let runtime_executable = obj
            .get("runtimeExecutable")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let runtime_args = json_string_array(obj.get("runtimeArgs"));
        let args = json_string_array(obj.get("args"));
        let cargo_args = obj
            .get("cargo")
            .and_then(|c| c.get("args"))
            .map(|v| json_string_array(Some(v)))
            .unwrap_or_default();
        let cwd = obj
            .get("cwd")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let env = json_env_pairs(obj.get("env"));

        out.push(LaunchConfig {
            name,
            kind,
            request,
            mode,
            program,
            module,
            runtime_executable,
            runtime_args,
            args,
            cargo_args,
            cwd,
            env,
            is_auto: false,
        });
    }

    Ok(out)
}

/// `.vscode/launch.json` boşsa proje dosyalarına göre (`go.mod`, `Cargo.toml`, `package.json`)
/// varsayılan çalıştırma yapılandırmalarını üretir.
pub fn detect_default_launch_configs(project_root: &Path) -> Vec<LaunchConfig> {
    let mut defaults = Vec::new();
    if project_root.join("go.mod").is_file() {
        defaults.push(LaunchConfig {
            name: "Go Project".to_string(),
            kind: "go".to_string(),
            request: "launch".to_string(),
            mode: Some("auto".to_string()),
            program: Some(".".to_string()),
            module: None,
            runtime_executable: None,
            runtime_args: Vec::new(),
            args: Vec::new(),
            cargo_args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            is_auto: true,
        });
    }
    if project_root.join("Cargo.toml").is_file() {
        defaults.push(LaunchConfig {
            name: "Cargo Project".to_string(),
            kind: "rust".to_string(),
            request: "launch".to_string(),
            mode: None,
            program: None,
            module: None,
            runtime_executable: None,
            runtime_args: Vec::new(),
            args: Vec::new(),
            cargo_args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            is_auto: true,
        });
    }
    if project_root.join("package.json").is_file() {
        defaults.push(LaunchConfig {
            name: "Node / npm".to_string(),
            kind: "node".to_string(),
            request: "launch".to_string(),
            mode: None,
            program: None,
            module: None,
            runtime_executable: Some("npm".to_string()),
            runtime_args: vec!["start".to_string()],
            args: Vec::new(),
            cargo_args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            is_auto: true,
        });
    }
    defaults
}

fn expand_vars(s: &str, project_root: &Path, active_file: Option<&Path>) -> String {
    let root_str = project_root.display().to_string();
    let mut out = s
        .replace("${workspaceFolder}", &root_str)
        .replace("${workspaceRoot}", &root_str);
    if let Some(file) = active_file {
        out = out.replace("${file}", &file.display().to_string());
    }
    out
}

fn quote_arg_if_needed(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }
    if arg.contains(' ') || arg.contains('\t') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn format_go_target(raw: &str) -> String {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "." {
        return ".".to_string();
    }
    if trimmed.starts_with("./")
        || trimmed.starts_with('/')
        || trimmed.ends_with(".go")
        || trimmed.contains(':')
    {
        return quote_arg_if_needed(&trimmed);
    }
    quote_arg_if_needed(&format!("./{}", trimmed))
}

fn join_args(args: &[String], project_root: &Path, active_file: Option<&Path>) -> String {
    args.iter()
        .map(|a| quote_arg_if_needed(&expand_vars(a, project_root, active_file)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bir `LaunchConfig` yapılandırmasını verilen eylem (`Run`, `Build`, `Test`) için
/// entegre terminalde çalıştırılacak komuta ve çalışma dizinine dönüştürür.
pub fn resolve_launch_plan(
    config: &LaunchConfig,
    action: LaunchAction,
    project_root: &Path,
    active_file: Option<&Path>,
) -> Result<LaunchPlan> {
    let cwd = if let Some(raw_cwd) = &config.cwd {
        let expanded = expand_vars(raw_cwd, project_root, active_file);
        let p = PathBuf::from(&expanded);
        if p.is_absolute() || p.starts_with(project_root) {
            p
        } else {
            project_root.join(p)
        }
    } else {
        project_root.to_path_buf()
    };

    let program_expanded = config
        .program
        .as_deref()
        .map(|p| expand_vars(p, project_root, active_file));
    let extra_args = join_args(&config.args, project_root, active_file);

    let command = match config.kind.as_str() {
        "go" => {
            let target = program_expanded
                .as_deref()
                .map(format_go_target)
                .unwrap_or_else(|| ".".to_string());
            let is_test =
                action == LaunchAction::Test || config.mode.as_deref().is_some_and(|m| m == "test");
            match action {
                LaunchAction::Build => format!("go build {}", target),
                LaunchAction::Test => {
                    if target == "." {
                        "go test ./...".to_string()
                    } else {
                        format!("go test {}", target)
                    }
                }
                LaunchAction::Run if is_test => format!("go test -v {}", target),
                LaunchAction::Run => {
                    if extra_args.is_empty() {
                        format!("go run {}", target)
                    } else {
                        format!("go run {} {}", target, extra_args)
                    }
                }
            }
        }
        "rust" | "lldb" | "cppdbg" | "cppvsdbg" if !config.cargo_args.is_empty() => {
            let mut cargo_parts: Vec<String> = config
                .cargo_args
                .iter()
                .map(|a| quote_arg_if_needed(&expand_vars(a, project_root, active_file)))
                .collect();
            match action {
                LaunchAction::Build => {
                    if !cargo_parts.is_empty() && cargo_parts[0] == "run" {
                        cargo_parts[0] = "build".to_string();
                    }
                    format!("cargo {}", cargo_parts.join(" "))
                }
                LaunchAction::Test => {
                    if !cargo_parts.is_empty()
                        && (cargo_parts[0] == "build" || cargo_parts[0] == "run")
                    {
                        cargo_parts[0] = "test".to_string();
                    }
                    format!("cargo {}", cargo_parts.join(" "))
                }
                LaunchAction::Run => {
                    if !cargo_parts.is_empty() && cargo_parts[0] == "build" {
                        cargo_parts[0] = "run".to_string();
                    }
                    if extra_args.is_empty() {
                        format!("cargo {}", cargo_parts.join(" "))
                    } else {
                        format!("cargo {} -- {}", cargo_parts.join(" "), extra_args)
                    }
                }
            }
        }
        "rust" => match action {
            LaunchAction::Build => "cargo build".to_string(),
            LaunchAction::Test => "cargo test".to_string(),
            LaunchAction::Run => {
                if extra_args.is_empty() {
                    "cargo run".to_string()
                } else {
                    format!("cargo run -- {}", extra_args)
                }
            }
        },
        "node" | "pwa-node" | "javascript" | "typescript" => {
            if let Some(rt) = &config.runtime_executable {
                let rt_args = join_args(&config.runtime_args, project_root, active_file);
                match action {
                    LaunchAction::Build if rt == "npm" => "npm run build".to_string(),
                    LaunchAction::Test if rt == "npm" => "npm test".to_string(),
                    _ => {
                        let mut parts = vec![quote_arg_if_needed(rt)];
                        if !rt_args.is_empty() {
                            parts.push(rt_args);
                        }
                        if !extra_args.is_empty() {
                            parts.push(extra_args);
                        }
                        parts.join(" ")
                    }
                }
            } else if let Some(prog) = program_expanded {
                if extra_args.is_empty() {
                    format!("node {}", quote_arg_if_needed(&prog))
                } else {
                    format!("node {} {}", quote_arg_if_needed(&prog), extra_args)
                }
            } else {
                bail!("Node yapılandırmasında 'program' veya 'runtimeExecutable' eksik.");
            }
        }
        "python" | "debugpy" => {
            if let Some(module) = &config.module {
                if extra_args.is_empty() {
                    format!("python -m {}", quote_arg_if_needed(module))
                } else {
                    format!("python -m {} {}", quote_arg_if_needed(module), extra_args)
                }
            } else if let Some(prog) = program_expanded {
                match action {
                    LaunchAction::Build => {
                        format!("python -m py_compile {}", quote_arg_if_needed(&prog))
                    }
                    LaunchAction::Test => "pytest".to_string(),
                    LaunchAction::Run => {
                        if extra_args.is_empty() {
                            format!("python {}", quote_arg_if_needed(&prog))
                        } else {
                            format!("python {} {}", quote_arg_if_needed(&prog), extra_args)
                        }
                    }
                }
            } else {
                bail!("Python yapılandırmasında 'program' veya 'module' eksik.");
            }
        }
        _ => {
            let Some(prog) = program_expanded else {
                bail!(
                    "'{}' yapılandırması için çalıştırılabilir bir 'program' bulunamadı.",
                    config.name
                );
            };
            if extra_args.is_empty() {
                quote_arg_if_needed(&prog)
            } else {
                format!("{} {}", quote_arg_if_needed(&prog), extra_args)
            }
        }
    };

    let action_label = match action {
        LaunchAction::Run => "Run",
        LaunchAction::Build => "Build",
        LaunchAction::Test => "Test",
    };

    Ok(LaunchPlan {
        label: format!("{} ({})", config.name, action_label),
        command,
        cwd,
    })
}
