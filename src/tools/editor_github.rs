//! Kod editörü için GitHub Actions iş akışı keşfi (`.github/workflows/*.yml`),
//! `workflow_dispatch` tetikleme ve `gh` CLI tabanlı son çalıştırma yönetimi.

use anyhow::{bail, Result};
use serde::Deserialize;
use serde_yaml_ng::Value as YamlValue;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `workflow_dispatch.inputs` altında tanımlanan tek bir girdi alanı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowInput {
    pub name: String,
    pub description: String,
    pub required: bool,
    pub default: String,
    pub input_type: String,
    pub options: Vec<String>,
}

/// `.github/workflows/*.yml|*.yaml` dosyasından çıkarılan iş akışı özeti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubWorkflow {
    pub name: String,
    pub file_name: String,
    pub path: PathBuf,
    pub triggers: Vec<String>,
    pub supports_dispatch: bool,
    pub inputs: Vec<WorkflowInput>,
}

/// `gh run list --json ...` çıktısından ayrıştırılan tek bir çalıştırma kaydı.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubWorkflowRun {
    #[serde(rename = "databaseId")]
    pub id: u64,
    #[serde(rename = "workflowName", default)]
    pub workflow_name: String,
    #[serde(rename = "displayTitle", default)]
    pub display_title: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub conclusion: Option<String>,
    #[serde(rename = "headBranch", default)]
    pub head_branch: String,
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub url: String,
    #[serde(rename = "createdAt", default)]
    pub created_at: String,
}

/// Renkli GitHub Actions log satır türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLineKind {
    Group,
    Command,
    Error,
    Warning,
    Notice,
    Success,
    Muted,
    Normal,
}

/// Ayrıştırılmış tek bir GitHub Actions log satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedActionsLogLine {
    pub job: String,
    pub step: String,
    pub timestamp: String,
    pub message: String,
    pub kind: LogLineKind,
}

fn short_iso_time(token: &str) -> Option<(String, &str)> {
    // Ör: `2026-12-24T21:05:36.6497599Z mesaj...`
    let (ts, rest) = token.split_once(' ').unwrap_or((token, ""));
    if ts.len() >= 20 && ts.as_bytes().get(4) == Some(&b'-') && ts.as_bytes().get(10) == Some(&b'T')
    {
        return Some((ts[11..19].to_string(), rest));
    }
    None
}

fn classify_log_message(raw_msg: &str) -> (LogLineKind, String) {
    let trimmed = raw_msg.trim_start();
    if let Some(rest) = trimmed.strip_prefix("##[group]") {
        return (LogLineKind::Group, rest.trim().to_string());
    }
    if trimmed.starts_with("##[endgroup]") {
        return (LogLineKind::Muted, String::new());
    }
    if let Some(rest) = trimmed.strip_prefix("##[command]") {
        return (LogLineKind::Command, format!("$ {}", rest.trim()));
    }
    if let Some(rest) = trimmed.strip_prefix("##[error]") {
        return (LogLineKind::Error, rest.trim().to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("##[warning]") {
        return (LogLineKind::Warning, rest.trim().to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("##[notice]") {
        return (LogLineKind::Notice, rest.trim().to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("error")
        || lower.contains("error[e")
        || lower.contains("fatal:")
        || lower.contains("panicked at")
        || lower.contains("... failed")
        || (lower.contains("exit code") && !lower.contains("exit code 0"))
        || lower.contains("assertion failed")
        || lower.contains("could not compile")
    {
        (LogLineKind::Error, raw_msg.to_string())
    } else if lower.starts_with("warning")
        || lower.contains("warn:")
        || lower.contains("deprecated")
    {
        (LogLineKind::Warning, raw_msg.to_string())
    } else if lower.ends_with("... ok")
        || lower.contains("test result: ok.")
        || lower.contains("finished ")
        || lower.contains("successfully")
        || lower.contains("complete job")
    {
        (LogLineKind::Success, raw_msg.to_string())
    } else {
        (LogLineKind::Normal, raw_msg.to_string())
    }
}

/// `gh run view <id> --log` çıktısını sütunlarına (`job`, `step`, `timestamp`, `message`)
/// ve renk türlerine ayırır.
pub fn parse_github_actions_log(raw: &str) -> Vec<ParsedActionsLogLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let (job, step, body) = {
            let mut parts = line.splitn(3, '\t');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(j), Some(s), Some(b)) => (j.trim().to_string(), s.trim().to_string(), b),
                _ => (String::new(), String::new(), line),
            }
        };
        let (timestamp, msg_part) = short_iso_time(body).unwrap_or((String::new(), body));
        let (kind, message) = classify_log_message(msg_part);
        if kind == LogLineKind::Muted && message.is_empty() {
            continue;
        }
        out.push(ParsedActionsLogLine {
            job,
            step,
            timestamp,
            message,
            kind,
        });
    }
    out
}

/// `fetch_github_workflow_runs` dönüş paketi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRunsResult {
    pub gh_available: bool,
    pub error: Option<String>,
    pub runs: Vec<GitHubWorkflowRun>,
}

fn gh_command(root: &Path) -> Command {
    let mut cmd = Command::new("gh");
    cmd.current_dir(root);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Sistemde `gh` (GitHub CLI) aracının kurulu olup olmadığını kontrol eder.
pub fn is_gh_cli_available() -> bool {
    let mut cmd = Command::new("gh");
    cmd.arg("--version");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

fn yaml_scalar_to_string(v: &YamlValue) -> String {
    match v {
        YamlValue::String(s) => s.clone(),
        YamlValue::Bool(b) => b.to_string(),
        YamlValue::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn yaml_get<'a>(map: &'a serde_yaml_ng::Mapping, key: &str) -> Option<&'a YamlValue> {
    map.get(YamlValue::String(key.to_string()))
}

/// Tek bir GitHub Actions YAML dosyasının içeriğini ayrıştırır.
pub fn parse_workflow_yaml(file_name: &str, path: PathBuf, content: &str) -> GitHubWorkflow {
    let fallback_name = Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());

    let Ok(doc) = serde_yaml_ng::from_str::<YamlValue>(content) else {
        return GitHubWorkflow {
            name: fallback_name,
            file_name: file_name.to_string(),
            path,
            triggers: Vec::new(),
            supports_dispatch: false,
            inputs: Vec::new(),
        };
    };

    let Some(root_map) = doc.as_mapping() else {
        return GitHubWorkflow {
            name: fallback_name,
            file_name: file_name.to_string(),
            path,
            triggers: Vec::new(),
            supports_dispatch: false,
            inputs: Vec::new(),
        };
    };

    let name = yaml_get(root_map, "name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(fallback_name);

    // YAML 1.1'de `on` bazen `true` boolean anahtarına dönüşebilir.
    let on_val = yaml_get(root_map, "on").or_else(|| root_map.get(YamlValue::Bool(true)));

    let mut triggers = Vec::new();
    let mut supports_dispatch = false;
    let mut inputs = Vec::new();

    if let Some(on_v) = on_val {
        match on_v {
            YamlValue::String(s) => {
                let t = s.trim();
                if !t.is_empty() {
                    if t == "workflow_dispatch" {
                        supports_dispatch = true;
                    }
                    triggers.push(t.to_string());
                }
            }
            YamlValue::Sequence(seq) => {
                for item in seq {
                    if let Some(s) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                        if s == "workflow_dispatch" {
                            supports_dispatch = true;
                        }
                        triggers.push(s.to_string());
                    }
                }
            }
            YamlValue::Mapping(on_map) => {
                for (k, v) in on_map {
                    let Some(t) = k.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    triggers.push(t.to_string());
                    if t == "workflow_dispatch" {
                        supports_dispatch = true;
                        if let Some(disp_map) = v.as_mapping() {
                            if let Some(inputs_map) =
                                yaml_get(disp_map, "inputs").and_then(|iv| iv.as_mapping())
                            {
                                for (ik, iv) in inputs_map {
                                    let Some(in_name) =
                                        ik.as_str().map(str::trim).filter(|s| !s.is_empty())
                                    else {
                                        continue;
                                    };
                                    let mut inp = WorkflowInput {
                                        name: in_name.to_string(),
                                        description: String::new(),
                                        required: false,
                                        default: String::new(),
                                        input_type: "string".to_string(),
                                        options: Vec::new(),
                                    };
                                    if let Some(im) = iv.as_mapping() {
                                        if let Some(d) =
                                            yaml_get(im, "description").and_then(|x| x.as_str())
                                        {
                                            inp.description = d.trim().to_string();
                                        }
                                        if let Some(r) =
                                            yaml_get(im, "required").and_then(|x| x.as_bool())
                                        {
                                            inp.required = r;
                                        }
                                        if let Some(def) = yaml_get(im, "default") {
                                            inp.default = yaml_scalar_to_string(def);
                                        }
                                        if let Some(ty) =
                                            yaml_get(im, "type").and_then(|x| x.as_str())
                                        {
                                            inp.input_type = ty.trim().to_string();
                                        }
                                        if let Some(opts) =
                                            yaml_get(im, "options").and_then(|x| x.as_sequence())
                                        {
                                            inp.options = opts
                                                .iter()
                                                .map(yaml_scalar_to_string)
                                                .filter(|s| !s.is_empty())
                                                .collect();
                                        }
                                    }
                                    inputs.push(inp);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    GitHubWorkflow {
        name,
        file_name: file_name.to_string(),
        path,
        triggers,
        supports_dispatch,
        inputs,
    }
}

/// Proje kökündeki `.github/workflows/*.yml|*.yaml` dosyalarını listeler.
pub fn discover_github_workflows(root: &Path) -> Vec<GitHubWorkflow> {
    let wf_dir = root.join(".github").join("workflows");
    let Ok(entries) = fs::read_dir(&wf_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase());
        if !matches!(ext.as_deref(), Some("yml") | Some("yaml")) {
            continue;
        }
        let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let content = fs::read_to_string(&path).unwrap_or_default();
        out.push(parse_workflow_yaml(&file_name, path, &content));
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// `gh run list --json ...` çıktısını ayrıştırır.
pub fn parse_gh_runs_json(json: &str) -> Result<Vec<GitHubWorkflowRun>> {
    let runs: Vec<GitHubWorkflowRun> = serde_json::from_str(json)
        .map_err(|e| anyhow::anyhow!("GitHub Actions JSON yanıtı ayrıştırılamadı: {}", e))?;
    Ok(runs)
}

/// `gh` CLI kullanarak son `limit` workflow çalıştırmasını getirir.
pub fn fetch_github_workflow_runs(root: &Path, limit: usize) -> GitHubRunsResult {
    if !is_gh_cli_available() {
        return GitHubRunsResult {
            gh_available: false,
            error: Some(
                "GitHub CLI (gh) bulunamadı. Kurulum ve giriş için: gh auth login".to_string(),
            ),
            runs: Vec::new(),
        };
    }
    let lim = limit.clamp(1, 50).to_string();
    let out = match gh_command(root)
        .args([
            "run",
            "list",
            "--limit",
            &lim,
            "--json",
            "databaseId,workflowName,displayTitle,status,conclusion,headBranch,event,url,createdAt",
        ])
        .output()
    {
        Ok(o) => o,
        Err(err) => {
            return GitHubRunsResult {
                gh_available: false,
                error: Some(format!("gh çalıştırılamadı: {}", err)),
                runs: Vec::new(),
            };
        }
    };
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return GitHubRunsResult {
            gh_available: true,
            error: Some(if detail.is_empty() {
                "Çalıştırma geçmişi alınamadı (gh auth login gerekebilir).".to_string()
            } else {
                detail
            }),
            runs: Vec::new(),
        };
    }
    match parse_gh_runs_json(&String::from_utf8_lossy(&out.stdout)) {
        Ok(runs) => GitHubRunsResult {
            gh_available: true,
            error: None,
            runs,
        },
        Err(err) => GitHubRunsResult {
            gh_available: true,
            error: Some(err.to_string()),
            runs: Vec::new(),
        },
    }
}

/// `gh workflow run` argüman listesini oluşturur.
pub fn build_workflow_dispatch_args(
    file_name: &str,
    branch: Option<&str>,
    inputs: &[(String, String)],
) -> Vec<String> {
    let mut args = vec![
        "workflow".to_string(),
        "run".to_string(),
        file_name.to_string(),
    ];
    if let Some(b) = branch.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--ref".to_string());
        args.push(b.to_string());
    }
    for (k, v) in inputs {
        let key = k.trim();
        let val = v.trim();
        if !key.is_empty() && !val.is_empty() {
            args.push("-f".to_string());
            args.push(format!("{}={}", key, val));
        }
    }
    args
}

/// `workflow_dispatch` destekleyen bir iş akışını `gh workflow run` ile tetikler.
pub fn trigger_github_workflow(
    root: &Path,
    file_name: &str,
    branch: Option<&str>,
    inputs: &[(String, String)],
) -> Result<String> {
    if !is_gh_cli_available() {
        bail!("GitHub CLI (gh) bulunamadı. Önce kurup `gh auth login` yapın.");
    }
    let args = build_workflow_dispatch_args(file_name, branch, inputs);
    let out = gh_command(root).args(&args).output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        bail!(
            "Workflow tetiklenemedi: {}",
            if detail.is_empty() {
                "bilinmeyen hata".to_string()
            } else {
                detail
            }
        );
    }
    let ref_part = branch
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|b| format!(" ({})", b))
        .unwrap_or_default();
    Ok(format!("Workflow tetiklendi: {}{}", file_name, ref_part))
}

/// Seçili bir çalıştırmayı `gh run rerun` ile yeniden başlatır.
pub fn rerun_github_workflow(root: &Path, run_id: u64) -> Result<String> {
    if !is_gh_cli_available() {
        bail!("GitHub CLI (gh) bulunamadı.");
    }
    let id_s = run_id.to_string();
    let out = gh_command(root).args(["run", "rerun", &id_s]).output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!(
            "Yeniden çalıştırılamadı: {}",
            if stderr.is_empty() {
                "bilinmeyen hata".to_string()
            } else {
                stderr
            }
        );
    }
    Ok(format!("Çalıştırma #{} yeniden başlatıldı.", run_id))
}

/// Çalıştırma logunu çeker (`failed_only = true` ise yalnızca hatalı adımları).
pub fn fetch_github_run_log(root: &Path, run_id: u64, failed_only: bool) -> Result<String> {
    if !is_gh_cli_available() {
        bail!("GitHub CLI (gh) bulunamadı.");
    }
    let id_s = run_id.to_string();
    let flag = if failed_only { "--log-failed" } else { "--log" };
    let out = gh_command(root)
        .args(["run", "view", &id_s, flag])
        .output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!(
            "Log alınamadı: {}",
            if stderr.is_empty() {
                "bilinmeyen hata".to_string()
            } else {
                stderr
            }
        );
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if text.trim().is_empty() && failed_only {
        // Hatalı adım yoksa tam logu dene.
        return fetch_github_run_log(root, run_id, false);
    }
    Ok(text)
}

/// Güvenli (`http://` veya `https://`) bir URL'yi sistem varsayılan tarayıcısında açar.
pub fn open_url_in_browser(url: &str) -> Result<()> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        bail!("Güvenlik engeli: yalnızca http/https URL'leri açılabilir.");
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .creation_flags(0x0800_0000)
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(trimmed).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(trimmed).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_workflow_yaml_triggers_and_inputs() {
        let yaml = r#"
name: Deploy Prod
on:
  push:
    branches: ["main"]
  workflow_dispatch:
    inputs:
      env:
        description: "Hedef ortam"
        required: true
        type: choice
        default: staging
        options:
          - staging
          - production
      dry_run:
        description: "Deneme koşusu"
        type: boolean
        default: true
jobs:
  deploy:
    runs-on: ubuntu-latest
    steps: []
"#;
        let wf = parse_workflow_yaml("deploy.yml", PathBuf::from("deploy.yml"), yaml);
        assert_eq!(wf.name, "Deploy Prod");
        assert!(wf.supports_dispatch);
        assert!(wf.triggers.contains(&"push".to_string()));
        assert!(wf.triggers.contains(&"workflow_dispatch".to_string()));
        assert_eq!(wf.inputs.len(), 2);
        assert_eq!(wf.inputs[0].name, "env");
        assert_eq!(wf.inputs[0].default, "staging");
        assert_eq!(wf.inputs[0].options, vec!["staging", "production"]);
        assert!(wf.inputs[0].required);
        assert_eq!(wf.inputs[1].name, "dry_run");
        assert_eq!(wf.inputs[1].default, "true");

        let seq_yaml = "name: Quick\non: [push, workflow_dispatch]\njobs: {}\n";
        let wf2 = parse_workflow_yaml("quick.yml", PathBuf::from("quick.yml"), seq_yaml);
        assert_eq!(wf2.name, "Quick");
        assert!(wf2.supports_dispatch);
        assert!(wf2.inputs.is_empty());

        let no_dispatch = "name: CI\non:\n  push:\n  pull_request:\n";
        let wf3 = parse_workflow_yaml("ci.yml", PathBuf::from("ci.yml"), no_dispatch);
        assert_eq!(wf3.name, "CI");
        assert!(!wf3.supports_dispatch);
    }

    #[test]
    fn test_parse_gh_runs_json_and_dispatch_args() {
        let json = r#"[
            {
                "databaseId": 123456,
                "workflowName": "CI",
                "displayTitle": "feat: add panel",
                "status": "completed",
                "conclusion": "success",
                "headBranch": "main",
                "event": "push",
                "url": "https://github.com/org/repo/actions/runs/123456",
                "createdAt": "2026-12-25T10:00:00Z"
            }
        ]"#;
        let runs = parse_gh_runs_json(json).expect("parse runs");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, 123456);
        assert_eq!(runs[0].conclusion.as_deref(), Some("success"));
        assert_eq!(runs[0].head_branch, "main");

        let args = build_workflow_dispatch_args(
            "release.yml",
            Some("main"),
            &[
                ("env".to_string(), "staging".to_string()),
                ("empty".to_string(), "   ".to_string()),
            ],
        );
        assert_eq!(
            args,
            vec![
                "workflow",
                "run",
                "release.yml",
                "--ref",
                "main",
                "-f",
                "env=staging"
            ]
        );
    }

    #[test]
    fn test_parse_github_actions_log_color_kinds() {
        let raw = "\
verify\tUNKNOWN STEP\t2026-12-24T21:05:36.6497599Z ##[group]Run cargo test
verify\tTest\t2026-12-24T21:05:37.1000000Z ##[command]cargo test -p zez
verify\tTest\t2026-12-24T21:05:38.2000000Z warning: unused variable
verify\tTest\t2026-12-24T21:05:39.3000000Z ##[error]Process completed with exit code 101.
verify\tTest\t2026-12-24T21:05:40.4000000Z test result: ok. 70 passed; 0 failed
verify\tTest\t2026-12-24T21:05:41.5000000Z ##[endgroup]
";
        let lines = parse_github_actions_log(raw);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].kind, LogLineKind::Group);
        assert_eq!(lines[0].timestamp, "21:05:36");
        assert_eq!(lines[0].message, "Run cargo test");
        assert_eq!(lines[1].kind, LogLineKind::Command);
        assert!(lines[1].message.starts_with("$ "));
        assert_eq!(lines[2].kind, LogLineKind::Warning);
        assert_eq!(lines[3].kind, LogLineKind::Error);
        assert_eq!(lines[4].kind, LogLineKind::Success);
    }
}
