//! Kod editörü entegre terminal paneli için shell algılama,
//! canlı çıktı akışlı komut çalıştırma ve harici terminal başlatma çekirdeği.

use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Desteklenen/algılanan bir kabuk (shell) tanımı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalShell {
    pub id: String,
    pub label: String,
    pub program: String,
}

/// Çalışan komutun canlı çıktı veya bitiş olayı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalStreamEvent {
    Stdout(String),
    Stderr(String),
    Finished {
        exit_code: Option<i32>,
        elapsed_ms: u128,
        cancelled: bool,
    },
}

fn command_exists(program: &str) -> bool {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        if program.eq_ignore_ascii_case("wsl.exe") {
            return Command::new("where")
                .arg("wsl.exe")
                .creation_flags(0x0800_0000)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
        }
        Command::new("where")
            .arg(program)
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        cmd.arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    }
}

#[cfg(target_os = "windows")]
fn find_git_bash() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\Git\bin\bash.exe",
        r"C:\Program Files (x86)\Git\bin\bash.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local).join(r"Programs\Git\bin\bash.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Sistemde kullanılabilir shell'leri algılayıp sıralı liste olarak döner.
pub fn detect_available_shells() -> Vec<TerminalShell> {
    let mut shells = Vec::new();

    #[cfg(target_os = "windows")]
    {
        shells.push(TerminalShell {
            id: "powershell".to_string(),
            label: "PowerShell".to_string(),
            program: "powershell.exe".to_string(),
        });
        if command_exists("pwsh.exe") {
            shells.push(TerminalShell {
                id: "pwsh".to_string(),
                label: "PS 7".to_string(),
                program: "pwsh.exe".to_string(),
            });
        }
        shells.push(TerminalShell {
            id: "cmd".to_string(),
            label: "CMD".to_string(),
            program: "cmd.exe".to_string(),
        });
        if let Some(git_bash) = find_git_bash() {
            shells.push(TerminalShell {
                id: "git-bash".to_string(),
                label: "Git Bash".to_string(),
                program: git_bash.to_string_lossy().into_owned(),
            });
        }
        if command_exists("wsl.exe") {
            shells.push(TerminalShell {
                id: "wsl".to_string(),
                label: "WSL".to_string(),
                program: "wsl.exe".to_string(),
            });
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if command_exists("bash") {
            shells.push(TerminalShell {
                id: "bash".to_string(),
                label: "Bash".to_string(),
                program: "bash".to_string(),
            });
        }
        if command_exists("zsh") {
            shells.push(TerminalShell {
                id: "zsh".to_string(),
                label: "Zsh".to_string(),
                program: "zsh".to_string(),
            });
        }
        shells.push(TerminalShell {
            id: "sh".to_string(),
            label: "sh".to_string(),
            program: "/bin/sh".to_string(),
        });
    }

    shells
}

/// Tek başına girilen `cd <hedef>` komutunu çözümler; `cd` değilse `None` döner.
pub fn resolve_cd_command(current_cwd: &Path, command: &str) -> Option<Result<PathBuf>> {
    let trimmed = command.trim();
    let rest = if trimmed.eq_ignore_ascii_case("cd") {
        return Some(Ok(current_cwd.to_path_buf()));
    } else if let Some(r) = trimmed.strip_prefix("cd ") {
        r
    } else {
        trimmed.strip_prefix("CD ")?
    };

    // Birleşik komut (`cd src && cargo check` vb.) ise shell'e bırak.
    if rest.contains(';') || rest.contains("&&") || rest.contains("||") || rest.contains('|') {
        return None;
    }

    let target_raw = rest.trim().trim_matches('"').trim_matches('\'');
    let candidate = if target_raw == "~" {
        if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
            PathBuf::from(home)
        } else {
            return Some(Err(anyhow::anyhow!("Kullanıcı ev dizini bulunamadı.")));
        }
    } else {
        let p = Path::new(target_raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            current_cwd.join(p)
        }
    };

    if !candidate.exists() {
        return Some(Err(anyhow::anyhow!(
            "Dizin bulunamadı: {}",
            candidate.display()
        )));
    }
    if !candidate.is_dir() {
        return Some(Err(anyhow::anyhow!(
            "Belirtilen yol bir dizin değil: {}",
            candidate.display()
        )));
    }
    Some(Ok(crate::tools::resolve_absolute_path(&candidate)))
}

fn build_shell_command(shell: &TerminalShell, cwd: &Path, command: &str) -> Command {
    let mut cmd = Command::new(&shell.program);
    cmd.current_dir(cwd);

    match shell.id.as_str() {
        "powershell" | "pwsh" => {
            // UTF-8 çıktı garantisi (Türkçe karakterlerin bozulmaması için).
            let wrapped = format!(
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; {}",
                command
            );
            cmd.args(["-NoLogo", "-NoProfile", "-Command", &wrapped]);
        }
        "cmd" => {
            cmd.args(["/C", &format!("chcp 65001 >nul && {}", command)]);
        }
        "git-bash" | "bash" | "zsh" => {
            cmd.args(["-lc", command]);
        }
        "wsl" => {
            cmd.args(["bash", "-lc", command]);
        }
        _ => {
            cmd.args(["-c", command]);
        }
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    cmd
}

/// Bir komutu seçili shell ve proje dizininde çalıştırır; satırları canlı olarak callback'e aktarır.
pub fn run_terminal_command_streaming<F>(
    shell: &TerminalShell,
    cwd: &Path,
    command: &str,
    cancel: Arc<AtomicBool>,
    on_event: F,
) -> Result<()>
where
    F: Fn(TerminalStreamEvent) + Send + Sync + 'static,
{
    if command.trim().is_empty() {
        bail!("Çalıştırılacak komut boş olamaz.");
    }
    if !cwd.is_dir() {
        bail!("Çalışma dizini bulunamadı: {}", cwd.display());
    }

    let started = Instant::now();
    let mut child = build_shell_command(shell, cwd, command)
        .spawn()
        .with_context(|| format!("Terminal başlatılamadı ({})", shell.program))?;

    let cb = Arc::new(on_event);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let cb_out = cb.clone();
    let out_handle = std::thread::spawn(move || {
        if let Some(stream) = stdout {
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                cb_out(TerminalStreamEvent::Stdout(line));
            }
        }
    });

    let cb_err = cb.clone();
    let err_handle = std::thread::spawn(move || {
        if let Some(stream) = stderr {
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                cb_err(TerminalStreamEvent::Stderr(line));
            }
        }
    });

    let mut cancelled = false;
    let exit_code = loop {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => std::thread::sleep(Duration::from_millis(35)),
            Err(_) => break None,
        }
    };

    let _ = out_handle.join();
    let _ = err_handle.join();

    cb(TerminalStreamEvent::Finished {
        exit_code,
        elapsed_ms: started.elapsed().as_millis(),
        cancelled,
    });
    Ok(())
}

/// Seçili shell'i verilen proje dizininde harici bir terminal penceresinde açar.
pub fn open_external_terminal(shell: &TerminalShell, cwd: &Path) -> Result<()> {
    if !cwd.is_dir() {
        bail!("Dizin bulunamadı: {}", cwd.display());
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd.exe");
        let dir_str = cwd.display().to_string();
        match shell.id.as_str() {
            "powershell" => {
                cmd.args([
                    "/C",
                    "start",
                    "",
                    "powershell.exe",
                    "-NoExit",
                    "-Command",
                    &format!(
                        "Set-Location -LiteralPath '{}'",
                        dir_str.replace('\'', "''")
                    ),
                ]);
            }
            "pwsh" => {
                cmd.args([
                    "/C",
                    "start",
                    "",
                    "pwsh.exe",
                    "-NoExit",
                    "-Command",
                    &format!(
                        "Set-Location -LiteralPath '{}'",
                        dir_str.replace('\'', "''")
                    ),
                ]);
            }
            "git-bash" => {
                cmd.args([
                    "/C",
                    "start",
                    "",
                    &shell.program,
                    &format!("--cd={}", dir_str),
                ]);
            }
            "wsl" => {
                cmd.args(["/C", "start", "", "wsl.exe", "--cd", &dir_str]);
            }
            _ => {
                cmd.args([
                    "/C",
                    "start",
                    "",
                    "cmd.exe",
                    "/K",
                    &format!("cd /d \"{}\"", dir_str),
                ]);
            }
        }
        cmd.spawn()
            .with_context(|| format!("Harici terminal açılamadı ({})", shell.label))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = shell;
        Command::new("x-terminal-emulator")
            .current_dir(cwd)
            .spawn()
            .or_else(|_| {
                Command::new("open")
                    .args(["-a", "Terminal", &cwd.display().to_string()])
                    .spawn()
            })
            .with_context(|| "Harici terminal açılamadı.")?;
        Ok(())
    }
}

/// Terminal çıktısından ayrıştırılan tıklanabilir `dosya:satır[:sütun]` konumu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalFileLocation {
    pub path: PathBuf,
    pub line: u32,
    pub col: Option<u32>,
    pub display: String,
}

fn try_resolve_existing_file(raw: &str, cwd: &Path, root: Option<&Path>) -> Option<PathBuf> {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';'));
    if cleaned.is_empty() || cleaned.contains("://") {
        return None;
    }
    let p = Path::new(cleaned);
    if p.is_absolute() && p.is_file() {
        return Some(p.to_path_buf());
    }
    let cand_cwd = cwd.join(cleaned);
    if cand_cwd.is_file() {
        return Some(cand_cwd);
    }
    if let Some(r) = root {
        let cand_root = r.join(cleaned);
        if cand_root.is_file() {
            return Some(cand_root);
        }
    }
    None
}

fn parse_line_col_suffix(token: &str) -> Option<(&str, u32, Option<u32>)> {
    let trimmed = token.trim().trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';' | '>' | '<'
        )
    });
    if trimmed.is_empty() || trimmed.contains("://") {
        return None;
    }

    // Sağdan `path:line:col` veya `path:line` ayrıştır (Windows `C:\...` sürücü harfini korur).
    let (head, last) = trimmed.rsplit_once(':')?;
    let last_digits = last.trim_end_matches(|c: char| !c.is_ascii_digit());
    let n1 = last_digits.parse::<u32>().ok()?;
    if n1 == 0 {
        return None;
    }

    if let Some((head2, mid)) = head.rsplit_once(':') {
        if let Ok(n2) = mid.parse::<u32>() {
            if n2 > 0 && !head2.is_empty() {
                return Some((head2, n2, Some(n1)));
            }
        }
    }

    if head.len() <= 1 {
        return None;
    }
    Some((head, n1, None))
}

/// Bir terminal çıktı satırından diskte gerçekten var olan `dosya:satır[:sütun]` referanslarını çıkarır.
pub fn extract_terminal_file_locations(
    line: &str,
    cwd: &Path,
    root: Option<&Path>,
) -> Vec<TerminalFileLocation> {
    let mut found = Vec::new();
    for raw_tok in line.split_whitespace() {
        let Some((path_part, line_no, col_no)) = parse_line_col_suffix(raw_tok) else {
            continue;
        };
        let Some(resolved) = try_resolve_existing_file(path_part, cwd, root) else {
            continue;
        };
        let display_path = root
            .and_then(|r| resolved.strip_prefix(r).ok())
            .or_else(|| resolved.strip_prefix(cwd).ok())
            .unwrap_or(&resolved)
            .to_string_lossy()
            .replace('\\', "/");
        let display = match col_no {
            Some(c) => format!("{}:{}:{}", display_path, line_no, c),
            None => format!("{}:{}", display_path, line_no),
        };
        let loc = TerminalFileLocation {
            path: resolved,
            line: line_no,
            col: col_no,
            display,
        };
        if !found
            .iter()
            .any(|f: &TerminalFileLocation| f.path == loc.path && f.line == loc.line)
        {
            found.push(loc);
        }
    }

    // Python biçimi: `File "path/to/file.py", line 42`
    if let Some(pos) = line.find("File \"") {
        let rest = &line[pos + 6..];
        if let Some(end_q) = rest.find('"') {
            let file_part = &rest[..end_q];
            let after = &rest[end_q + 1..];
            if let Some(lp) = after.find("line ") {
                let num_str: String = after[lp + 5..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(line_no) = num_str.parse::<u32>() {
                    if line_no > 0 {
                        if let Some(resolved) = try_resolve_existing_file(file_part, cwd, root) {
                            let display_path = root
                                .and_then(|r| resolved.strip_prefix(r).ok())
                                .or_else(|| resolved.strip_prefix(cwd).ok())
                                .unwrap_or(&resolved)
                                .to_string_lossy()
                                .replace('\\', "/");
                            let loc = TerminalFileLocation {
                                path: resolved,
                                line: line_no,
                                col: None,
                                display: format!("{}:{}", display_path, line_no),
                            };
                            if !found
                                .iter()
                                .any(|f| f.path == loc.path && f.line == loc.line)
                            {
                                found.push(loc);
                            }
                        }
                    }
                }
            }
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_extract_terminal_file_locations_rust_go_python() {
        let dir = std::env::temp_dir().join(format!("zez_term_loc_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).expect("mkdir");
        let file = dir.join("src").join("main.rs");
        fs::write(&file, "fn main() {}\n").expect("write");

        let rust_line = "  --> src/main.rs:12:5";
        let r = extract_terminal_file_locations(rust_line, &dir, Some(&dir));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].line, 12);
        assert_eq!(r[0].col, Some(5));
        assert_eq!(r[0].display, "src/main.rs:12:5");

        let py_line = format!("  File \"{}\", line 7, in <module>", file.display());
        let p = extract_terminal_file_locations(&py_line, &dir, Some(&dir));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].line, 7);

        let url_line = "see https://example.com:8080/foo";
        let u = extract_terminal_file_locations(url_line, &dir, Some(&dir));
        assert!(u.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
