use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".cache",
];

const MAX_SCAN_FILE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct SecretFinding {
    pub file: String,
    pub line: usize,
    pub rule: String,
    pub severity: String,
    pub masked_match: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SecretScanReport {
    pub root: String,
    pub scanned_files: usize,
    pub skipped_files: usize,
    pub findings: Vec<SecretFinding>,
}

struct SecretRule {
    name: &'static str,
    severity: &'static str,
    regex: Regex,
}

fn secret_rules() -> &'static [SecretRule] {
    static RULES: OnceLock<Vec<SecretRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        let defs = [
            (
                "AWS Access Key",
                "KRİTİK",
                r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
            ),
            (
                "GitHub Token",
                "KRİTİK",
                r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})\b",
            ),
            (
                "Private Key Header",
                "KRİTİK",
                r"-----BEGIN (?:RSA |DSA |EC |OPENSSH |PGP )?PRIVATE KEY-----",
            ),
            (
                "OpenAI / Anthropic API Key",
                "KRİTİK",
                r"\bsk-(?:ant-)?[A-Za-z0-9_-]{20,}\b",
            ),
            (
                "Slack Token",
                "YÜKSEK",
                r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b",
            ),
            (
                "Google API Key",
                "YÜKSEK",
                r"\bAIza[0-9A-Za-z_-]{35}\b",
            ),
            (
                "JWT Token Literal",
                "ORTA",
                r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b",
            ),
            (
                "Hardcoded Credential Assignment",
                "ORTA",
                r#"(?i)\b(?:api_?key|secret|password|passwd|access_?token|auth_?token)\b\s*[:=]\s*["']([^"'\r\n]{8,})["']"#,
            ),
        ];
        defs.iter()
            .filter_map(|(name, sev, pat)| {
                Regex::new(pat).ok().map(|regex| SecretRule {
                    name,
                    severity: sev,
                    regex,
                })
            })
            .collect()
    })
}

fn mask_secret(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 8 {
        return "*".repeat(chars.len().max(4));
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().rev().take(4).rev().collect();
    format!("{}...{}", prefix, suffix)
}

fn looks_like_placeholder(val: &str) -> bool {
    let lower = val.trim().to_lowercase();
    lower.is_empty()
        || lower.contains("example")
        || lower.contains("your_")
        || lower.contains("your-")
        || lower.contains("placeholder")
        || lower.contains("changeme")
        || lower.contains("replace_me")
        || lower.contains("xxxx")
        || lower.contains("dummy")
        || lower.contains("test_key")
        || lower.starts_with("${")
        || lower.starts_with("{{")
        || lower.starts_with('<')
}

fn scan_file_for_secrets(path: &Path, findings: &mut Vec<SecretFinding>, limit: usize) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > MAX_SCAN_FILE_BYTES {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    // İkili dosyaları atla
    if bytes.iter().take(1024).any(|&b| b == 0) {
        return false;
    }
    let Ok(content) = String::from_utf8(bytes) else {
        return false;
    };

    let file_str = path.to_string_lossy().into_owned();
    let rules = secret_rules();
    for (idx, line) in content.lines().enumerate() {
        for rule in rules {
            if findings.len() >= limit {
                return true;
            }
            if let Some(caps) = rule.regex.captures(line) {
                let target = caps
                    .get(1)
                    .or_else(|| caps.get(0))
                    .map(|m| m.as_str())
                    .unwrap_or("");
                if rule.name == "Hardcoded Credential Assignment" && looks_like_placeholder(target)
                {
                    continue;
                }
                findings.push(SecretFinding {
                    file: file_str.clone(),
                    line: idx + 1,
                    rule: rule.name.to_string(),
                    severity: rule.severity.to_string(),
                    masked_match: mask_secret(target),
                });
            }
        }
    }
    true
}

fn walk_secrets(
    dir: &Path,
    scanned: &mut usize,
    skipped: &mut usize,
    findings: &mut Vec<SecretFinding>,
    limit: usize,
) {
    if findings.len() >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if findings.len() >= limit {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk_secrets(&path, scanned, skipped, findings, limit);
        } else if scan_file_for_secrets(&path, findings, limit) {
            *scanned += 1;
        } else {
            *skipped += 1;
        }
    }
}

/// Dosya veya klasör içinde unutulmuş API anahtarı, token, private key veya parolaları tarar.
/// Değerler ekranda maskelenmiş (`abcd...wxyz`) olarak döndürülür.
pub fn run_secrets_scan(root: &Path, max_findings: usize) -> Result<SecretScanReport> {
    if !root.exists() {
        bail!("Yol bulunamadı: {}", root.display());
    }
    let limit = max_findings.clamp(1, 1000);
    let mut scanned = 0usize;
    let mut skipped = 0usize;
    let mut findings = Vec::new();

    if root.is_file() {
        if scan_file_for_secrets(root, &mut findings, limit) {
            scanned = 1;
        } else {
            skipped = 1;
        }
    } else {
        walk_secrets(root, &mut scanned, &mut skipped, &mut findings, limit);
    }

    Ok(SecretScanReport {
        root: root.display().to_string(),
        scanned_files: scanned,
        skipped_files: skipped,
        findings,
    })
}

pub fn format_secrets_report(report: &SecretScanReport) -> String {
    let mut out = format!(
        "Secret Tarama Özeti — {}\nTaranan dosya: {} | Atlanan: {} | Bulgu: {}\n",
        report.root,
        report.scanned_files,
        report.skipped_files,
        report.findings.len()
    );
    if report.findings.is_empty() {
        out.push_str("\nTemiz: Bilinen bir gizli bilgi / API anahtarı kalıbı bulunamadı.");
        return out;
    }
    out.push('\n');
    out.push_str(
        "SEVİYE    KURAL                            KONUM                               DEĞER\n",
    );
    for f in &report.findings {
        let loc = format!("{}:{}", f.file, f.line);
        out.push_str(&format!(
            "{:<9} {:<32} {:<35} {}\n",
            f.severity, f.rule, loc, f.masked_match
        ));
    }
    out
}

#[derive(Clone, Debug, Serialize)]
pub struct PortProcessEntry {
    pub protocol: String,
    pub local_addr: String,
    pub state: String,
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
}

/// Verilen porta bağlı/dinleyen süreçleri bulur.
pub fn run_port_proc_find(port: u16) -> Result<Vec<PortProcessEntry>> {
    if port == 0 {
        bail!("Geçerli bir port numarası (1-65535) girin.");
    }
    let raw_entries = query_port_pids(port)?;

    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        ProcessRefreshKind::new().with_memory(),
    );

    let mut seen = BTreeSet::new();
    let mut results = Vec::new();
    for (proto, local_addr, state, pid) in raw_entries {
        if !seen.insert((proto.clone(), local_addr.clone(), pid)) {
            continue;
        }
        let (name, mem) = sys
            .process(Pid::from_u32(pid))
            .map(|p| (p.name().to_string_lossy().into_owned(), p.memory()))
            .unwrap_or_else(|| ("(bilinmiyor)".to_string(), 0));
        results.push(PortProcessEntry {
            protocol: proto,
            local_addr,
            state,
            pid,
            name,
            memory_bytes: mem,
        });
    }
    results.sort_by_key(|e| (e.pid, e.protocol.clone()));
    Ok(results)
}

#[cfg(target_os = "windows")]
fn query_port_pids(port: u16) -> Result<Vec<(String, String, String, u32)>> {
    let output = Command::new("netstat")
        .args(["-ano"])
        .output()
        .context("`netstat -ano` çalıştırılamadı")?;
    if !output.status.success() {
        bail!("`netstat -ano` başarısız oldu");
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let suffix = format!(":{}", port);
    let mut out = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 {
            continue;
        }
        let proto = cols[0].to_uppercase();
        if proto != "TCP" && proto != "UDP" {
            continue;
        }
        let local_addr = cols[1];
        if !local_addr.ends_with(&suffix) {
            continue;
        }
        let (state, pid_str) = if proto == "TCP" && cols.len() >= 5 {
            (cols[3], cols[4])
        } else {
            ("-", cols[cols.len() - 1])
        };
        if let Ok(pid) = pid_str.parse::<u32>() {
            if pid > 0 {
                out.push((proto, local_addr.to_string(), state.to_string(), pid));
            }
        }
    }
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn query_port_pids(port: u16) -> Result<Vec<(String, String, String, u32)>> {
    let arg = format!(":{}", port);
    let output = Command::new("lsof")
        .args(["-nP", "-i", &arg])
        .output()
        .context("`lsof` çalıştırılamadı (lütfen lsof kurulu olduğundan emin olun)")?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let Ok(pid) = cols[1].parse::<u32>() else {
            continue;
        };
        let proto = cols[7].to_uppercase();
        let addr = cols[8].to_string();
        let state = cols
            .get(9)
            .map(|s| s.trim_matches(&['(', ')'][..]).to_string())
            .unwrap_or_else(|| "-".to_string());
        out.push((proto, addr, state, pid));
    }
    Ok(out)
}

/// Verilen PID'i sonlandırır. Varsayılan olarak güvenli dry-run raporu döndürür (`apply = false`).
pub fn run_kill_pid(pid: u32, apply: bool) -> Result<String> {
    if pid == 0 {
        bail!("PID 0 sonlandırılamaz.");
    }
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    let Some(proc_info) = sys.process(Pid::from_u32(pid)) else {
        bail!("PID {} bulunamadı.", pid);
    };
    let name = proc_info.name().to_string_lossy().into_owned();
    if !apply {
        return Ok(format!(
            "[Önizleme / Dry-Run] Sonlandırılacak süreç: PID {} ({}).\nGerçekten kapatmak için --apply ekleyin.",
            pid, name
        ));
    }
    if proc_info.kill() {
        Ok(format!("Süreç sonlandırıldı: PID {} ({}).", pid, name))
    } else {
        bail!(
            "Süreç sonlandırılamadı: PID {} ({}) — yetki gerekebilir.",
            pid,
            name
        )
    }
}

pub fn format_port_proc_report(port: u16, entries: &[PortProcessEntry]) -> String {
    if entries.is_empty() {
        return format!("Port {} üzerinde aktif/dinleyen süreç bulunamadı.", port);
    }
    let mut out = format!(
        "Port {} üzerinde {} kayıt bulundu:\n\nPROTO  PID     SÜREÇ                      BELLEK      DURUM       ADRES\n",
        port,
        entries.len()
    );
    for e in entries {
        let mem_mb = e.memory_bytes as f64 / (1024.0 * 1024.0);
        out.push_str(&format!(
            "{:<6} {:<7} {:<26} {:>7.1} MB  {:<11} {}\n",
            e.protocol, e.pid, e.name, mem_mb, e.state, e.local_addr
        ));
    }
    out
}

/// Log okuyucu / izleyici (`tail`) ayarları.
#[derive(Clone, Debug)]
pub struct TailOptions {
    pub path: std::path::PathBuf,
    pub lines: usize,
    pub filter: Option<String>,
    pub ignore_case: bool,
}

fn compile_tail_filter(filter: Option<&str>, ignore_case: bool) -> Result<Option<Regex>> {
    let Some(pat) = filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let final_pat = if ignore_case {
        format!("(?i){}", pat)
    } else {
        pat.to_string()
    };
    let re = Regex::new(&final_pat)
        .map_err(|e| anyhow::anyhow!("Geçersiz log filtresi (regex): {}", e))?;
    Ok(Some(re))
}

/// Dosyanın son `lines` satırını okur ve varsa regex/metin filtresini uygular.
pub fn run_tail_snapshot(opts: &TailOptions) -> Result<String> {
    if !opts.path.exists() {
        bail!("Log dosyası bulunamadı: {}", opts.path.display());
    }
    let content = fs::read_to_string(&opts.path)
        .with_context(|| format!("Log dosyası okunamadı: {}", opts.path.display()))?;
    let re = compile_tail_filter(opts.filter.as_deref(), opts.ignore_case)?;
    let limit = opts.lines.clamp(1, 5000);

    let all_lines: Vec<(usize, &str)> = content.lines().enumerate().collect();
    let matched: Vec<(usize, &str)> = all_lines
        .into_iter()
        .filter(|(_, line)| re.as_ref().is_none_or(|r| r.is_match(line)))
        .collect();
    let start = matched.len().saturating_sub(limit);
    let slice = &matched[start..];

    if slice.is_empty() {
        return Ok(format!(
            "Eşleşen log satırı bulunamadı ({}).",
            opts.path.display()
        ));
    }

    let mut out = format!(
        "Log: {} (gösterilen: {} / eşleşen: {})\n\n",
        opts.path.display(),
        slice.len(),
        matched.len()
    );
    for (idx, line) in slice {
        out.push_str(&format!("[L{}] {}\n", idx + 1, line));
    }
    Ok(out)
}

/// Dosyaya yeni eklenen satırları yoklayarak canlı izler (`tail -f`).
/// `max_events == 0` ise Ctrl+C gelene kadar sürer.
pub fn run_tail_follow<F>(
    opts: &TailOptions,
    interval_ms: u64,
    max_events: usize,
    mut on_line: F,
) -> Result<usize>
where
    F: FnMut(&str),
{
    use std::io::{Read, Seek, SeekFrom};
    if !opts.path.exists() {
        bail!("Log dosyası bulunamadı: {}", opts.path.display());
    }
    let re = compile_tail_filter(opts.filter.as_deref(), opts.ignore_case)?;
    let mut offset = fs::metadata(&opts.path)?.len();
    let mut events = 0usize;
    let sleep_dur = std::time::Duration::from_millis(interval_ms.clamp(100, 10_000));

    loop {
        std::thread::sleep(sleep_dur);
        let Ok(meta) = fs::metadata(&opts.path) else {
            continue;
        };
        let len = meta.len();
        if len < offset {
            // Dosya küçüldü / rotate edildi
            offset = 0;
        }
        if len > offset {
            if let Ok(mut file) = fs::File::open(&opts.path) {
                if file.seek(SeekFrom::Start(offset)).is_ok() {
                    let mut buf = String::new();
                    if file.read_to_string(&mut buf).is_ok() {
                        offset = len;
                        for line in buf.lines() {
                            if re.as_ref().is_none_or(|r| r.is_match(line)) {
                                on_line(line);
                                events += 1;
                                if max_events > 0 && events >= max_events {
                                    return Ok(events);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
