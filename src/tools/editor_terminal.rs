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
