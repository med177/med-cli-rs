//! Kod editörü için hafif Git durumu (branch, dosya rozetleri) ve diff yardımcıları.

use anyhow::{bail, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Bir Git deposunun özet durumu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitRepoStatus {
    pub branch: String,
    /// Tam dosya yolu -> kısa durum rozeti (`"M"`, `"A"`, `"D"`, `"R"`, `"U"`).
    pub files: HashMap<PathBuf, String>,
}

fn git_command(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// `git status --porcelain=v1 -b` çıktısını ayrıştırır.
pub fn parse_git_porcelain(root: &Path, output: &str) -> GitRepoStatus {
    let mut status = GitRepoStatus::default();

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let head = rest.split("...").next().unwrap_or(rest).trim();
            let branch = head.strip_prefix("No commits yet on ").unwrap_or(head);
            status.branch = branch.to_string();
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let code = &line[..2];
        let raw_path = line[3..].trim();
        let rel = raw_path
            .rsplit_once(" -> ")
            .map(|(_, new_p)| new_p)
            .unwrap_or(raw_path)
            .trim_matches('"');
        let badge = if code == "??" {
            "U"
        } else if code.contains('D') {
            "D"
        } else if code.contains('A') {
            "A"
        } else if code.contains('R') {
            "R"
        } else {
            "M"
        };
        let full = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        status.files.insert(full, badge.to_string());
    }

    status
}

/// Verilen dizin bir Git deposuysa aktif branch ve değiştirilen dosyaları döner.
pub fn detect_editor_git_status(root: &Path) -> Option<GitRepoStatus> {
    if !root.is_dir() {
        return None;
    }
    let out = git_command(root)
        .args(["status", "--porcelain=v1", "-b"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut status = parse_git_porcelain(root, &text);
    if status.branch.is_empty() {
        status.branch = "HEAD".to_string();
    }
    Some(status)
}

/// Verilen dosya için `git diff` çıktısını döner.
pub fn get_editor_git_diff(root: &Path, file: &Path) -> Result<String> {
    if !root.is_dir() {
        bail!("Klasör bulunamadı: {}", root.display());
    }
    let rel = file.strip_prefix(root).unwrap_or(file);
    let out = git_command(root)
        .args(["diff", "--no-color", "--"])
        .arg(rel)
        .output()?;
    if !out.status.success() {
        bail!(
            "git diff başarısız: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let diff = String::from_utf8_lossy(&out.stdout).to_string();
    if diff.trim().is_empty() {
        let cached = git_command(root)
            .args(["diff", "--cached", "--no-color", "--"])
            .arg(rel)
            .output()?;
        let staged = String::from_utf8_lossy(&cached.stdout).to_string();
        if !staged.trim().is_empty() {
            return Ok(staged);
        }
        return Ok("Kaydedilmemiş Git farkı yok.".to_string());
    }
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_git_porcelain() {
        let root = Path::new("D:\\proj");
        let sample = "\
## main...origin/main
 M src/main.rs
?? notes.txt
A  new.rs
D  old.rs
R  a.rs -> b.rs
";
        let st = parse_git_porcelain(root, sample);
        assert_eq!(st.branch, "main");
        assert_eq!(
            st.files.get(&root.join("src").join("main.rs")),
            Some(&"M".to_string())
        );
        assert_eq!(
            st.files.get(&root.join("notes.txt")),
            Some(&"U".to_string())
        );
        assert_eq!(st.files.get(&root.join("new.rs")), Some(&"A".to_string()));
        assert_eq!(st.files.get(&root.join("old.rs")), Some(&"D".to_string()));
        assert_eq!(st.files.get(&root.join("b.rs")), Some(&"R".to_string()));
    }
}
