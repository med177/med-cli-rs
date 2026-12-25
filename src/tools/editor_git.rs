//! Kod editörü için VS Code tarzı Git durumu (branch, upstream, ahead/behind, staged/unstaged),
//! stage/unstage/discard/commit/pull/push/sync işlemleri ve satır numaralı renkli diff ayrıştırıcı.

use anyhow::{bail, Result};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Staged veya unstaged listesindeki tek bir dosya değişikliği.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitFileChange {
    pub path: PathBuf,
    pub rel_path: String,
    pub badge: String,
    pub is_untracked: bool,
}

/// Bir Git deposunun detaylı özet durumu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitRepoStatus {
    pub branch: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<GitFileChange>,
    pub unstaged: Vec<GitFileChange>,
    /// Tam dosya yolu -> dosya ağacında gösterilecek kısa durum rozeti (`"M"`, `"A"`, `"D"`, `"R"`, `"U"`).
    pub files: HashMap<PathBuf, String>,
}

impl GitRepoStatus {
    pub fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len()
    }
}

/// Renkli unified diff satır türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Meta,
    Hunk,
    Context,
    Added,
    Removed,
}

/// Eski/yeni satır numaralı ayrıştırılmış tek bir diff satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub text: String,
}

/// Yan yana (side-by-side) diff görünümündeki tek bir taraf (sol = eski, sağ = yeni).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideBySideCell {
    pub line_no: Option<u32>,
    pub kind: DiffLineKind,
    pub text: String,
    /// Satır içi farklı bölgenin byte aralığı `(start, end)`.
    pub highlight: Option<(usize, usize)>,
}

/// Yan yana diff tablosunun tek bir hizalanmış satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideBySideDiffRow {
    pub is_meta: bool,
    pub meta_kind: DiffLineKind,
    pub meta_text: Option<String>,
    pub left: Option<SideBySideCell>,
    pub right: Option<SideBySideCell>,
}

/// Kaynak Kontrol panelinin alt kısmında listelenen özet commit kaydı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitSummary {
    pub short_hash: String,
    pub author: String,
    pub rel_time: String,
    pub refs: String,
    pub subject: String,
}

fn git_command(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    // Salt okunur sorgularda `.git/index.lock` çekişmesini önler ve performansı artırır.
    cmd.env("GIT_OPTIONAL_LOCKS", "0").arg("-C").arg(root);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn run_git_checked(root: &Path, args: &[&str], err_ctx: &str) -> Result<String> {
    let out = git_command(root).args(args).output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        if detail.is_empty() {
            bail!("{}", err_ctx);
        }
        bail!("{}: {}", err_ctx, detail);
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn parse_branch_header(rest: &str, status: &mut GitRepoStatus) {
    let (branch_part, tracking_part) = if let Some((left, right)) = rest.split_once(" [") {
        (left.trim(), Some(right.trim_end_matches(']')))
    } else {
        (rest.trim(), None)
    };

    let (head, upstream) = if let Some((b, up)) = branch_part.split_once("...") {
        (b.trim(), Some(up.trim().to_string()))
    } else {
        (branch_part, None)
    };
    let branch = head.strip_prefix("No commits yet on ").unwrap_or(head);
    status.branch = branch.to_string();
    status.upstream = upstream;

    if let Some(track) = tracking_part {
        for part in track.split(',') {
            let p = part.trim();
            if let Some(n) = p.strip_prefix("ahead ") {
                status.ahead = n.trim().parse().unwrap_or(0);
            } else if let Some(n) = p.strip_prefix("behind ") {
                status.behind = n.trim().parse().unwrap_or(0);
            }
        }
    }
}

/// `git status --porcelain=v1 -b` çıktısını staged/unstaged/ahead/behind bilgileriyle ayrıştırır.
pub fn parse_git_porcelain(root: &Path, output: &str) -> GitRepoStatus {
    let mut status = GitRepoStatus::default();

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            parse_branch_header(rest, &mut status);
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let bytes = line.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let raw_path = line[3..].trim();
        let rel = raw_path
            .rsplit_once(" -> ")
            .map(|(_, new_p)| new_p)
            .unwrap_or(raw_path)
            .trim_matches('"')
            .replace('\\', "/");
        let full = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));

        if x == '?' && y == '?' {
            status.unstaged.push(GitFileChange {
                path: full.clone(),
                rel_path: rel,
                badge: "U".to_string(),
                is_untracked: true,
            });
            status.files.insert(full, "U".to_string());
            continue;
        }

        if x != ' ' {
            let badge = match x {
                'A' => "A",
                'D' => "D",
                'R' => "R",
                'C' => "A",
                _ => "M",
            };
            status.staged.push(GitFileChange {
                path: full.clone(),
                rel_path: rel.clone(),
                badge: badge.to_string(),
                is_untracked: false,
            });
            status.files.insert(full.clone(), badge.to_string());
        }

        if y != ' ' {
            let badge = match y {
                'D' => "D",
                'A' => "A",
                _ => "M",
            };
            status.unstaged.push(GitFileChange {
                path: full.clone(),
                rel_path: rel,
                badge: badge.to_string(),
                is_untracked: false,
            });
            status
                .files
                .entry(full)
                .or_insert_with(|| badge.to_string());
        }
    }

    status.staged.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    status.unstaged.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    status
}

/// Verilen dizin bir Git deposuysa aktif branch, upstream, ahead/behind ve değişiklik listelerini döner.
pub fn detect_editor_git_status(root: &Path) -> Option<GitRepoStatus> {
    if !root.is_dir() {
        return None;
    }
    let out = git_command(root)
        .args(["status", "--porcelain=v1", "-b", "--untracked-files=normal"])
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

fn rel_str_for_git(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Tek bir dosyayı stage alanına ekler (`git add`).
pub fn git_stage_file(root: &Path, file: &Path) -> Result<()> {
    let rel = rel_str_for_git(root, file);
    run_git_checked(root, &["add", "--", &rel], "Dosya aşamalandırılamadı")?;
    Ok(())
}

/// Tüm değişiklikleri stage alanına ekler (`git add -A`).
pub fn git_stage_all(root: &Path) -> Result<()> {
    run_git_checked(root, &["add", "-A"], "Değişiklikler aşamalandırılamadı")?;
    Ok(())
}

/// Tek bir dosyayı stage alanından çıkarır.
pub fn git_unstage_file(root: &Path, file: &Path) -> Result<()> {
    let rel = rel_str_for_git(root, file);
    if run_git_checked(
        root,
        &["restore", "--staged", "--", &rel],
        "Dosya aşamadan çıkarılamadı",
    )
    .is_err()
    {
        run_git_checked(
            root,
            &["reset", "HEAD", "--", &rel],
            "Dosya aşamadan çıkarılamadı",
        )?;
    }
    Ok(())
}

/// Tüm dosyaları stage alanından çıkarır.
pub fn git_unstage_all(root: &Path) -> Result<()> {
    if run_git_checked(
        root,
        &["restore", "--staged", "."],
        "Dosyalar aşamadan çıkarılamadı",
    )
    .is_err()
    {
        run_git_checked(root, &["reset", "HEAD"], "Dosyalar aşamadan çıkarılamadı")?;
    }
    Ok(())
}

/// Dosyadaki kaydedilmemiş değişiklikleri geri alır (izlenmeyen dosyayı güvenli şekilde siler).
pub fn git_discard_file(root: &Path, file: &Path, is_untracked: bool) -> Result<()> {
    if is_untracked {
        let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let canon_file = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
        if !canon_file.starts_with(&canon_root) {
            bail!("Güvenlik engeli: dosya proje kökü dışında.");
        }
        if canon_file.is_dir() {
            fs::remove_dir_all(&canon_file)?;
        } else if canon_file.exists() {
            fs::remove_file(&canon_file)?;
        }
        return Ok(());
    }

    let rel = rel_str_for_git(root, file);
    if run_git_checked(root, &["restore", "--", &rel], "Değişiklik geri alınamadı").is_err() {
        run_git_checked(root, &["checkout", "--", &rel], "Değişiklik geri alınamadı")?;
    }
    Ok(())
}

/// Aşamalandırılmış değişiklikleri verilen mesajla commit eder.
pub fn git_commit(root: &Path, message: &str) -> Result<String> {
    let msg = message.trim();
    if msg.is_empty() {
        bail!("Commit mesajı boş olamaz.");
    }
    let out = run_git_checked(root, &["commit", "-m", msg], "Commit başarısız")?;
    if out.is_empty() {
        Ok("Commit oluşturuldu.".to_string())
    } else {
        Ok(out
            .lines()
            .next()
            .unwrap_or("Commit oluşturuldu.")
            .to_string())
    }
}

/// Uzak depodan değişiklikleri çeker (`git pull`).
pub fn git_pull(root: &Path) -> Result<String> {
    let out = run_git_checked(root, &["pull"], "Pull başarısız")?;
    Ok(if out.is_empty() {
        "Güncel (çekilecek değişiklik yok).".to_string()
    } else {
        out.lines().last().unwrap_or(&out).to_string()
    })
}

/// Yerel commit'leri uzak depoya gönderir (`git push`).
pub fn git_push(root: &Path) -> Result<String> {
    let out = run_git_checked(root, &["push"], "Push başarısız")?;
    Ok(if out.is_empty() {
        "Push tamamlandı.".to_string()
    } else {
        out.lines().last().unwrap_or(&out).to_string()
    })
}

/// Uzak depo ile senkronize eder (`git pull --rebase` ardından `git push`).
pub fn git_sync(root: &Path) -> Result<String> {
    let _ = run_git_checked(
        root,
        &["pull", "--rebase"],
        "Sync (pull --rebase) başarısız",
    )?;
    let _ = run_git_checked(root, &["push"], "Sync (push) başarısız")?;
    Ok("Senkronizasyon tamamlandı (pull + push).".to_string())
}

fn synthetic_untracked_diff(rel: &str, file: &Path) -> Result<String> {
    let bytes = fs::read(file)?;
    if bytes.iter().take(1024).any(|&b| b == 0) {
        return Ok(format!(
            "diff --git a/{rel} b/{rel}\nnew file\nİkili dosya (önizlenemiyor)."
        ));
    }
    let content = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = content.lines().collect();
    let count = lines.len();
    let mut out = format!(
        "diff --git a/{rel} b/{rel}\nnew file mode 100644\n--- /dev/null\n+++ b/{rel}\n@@ -0,0 +1,{count} @@\n"
    );
    for l in lines.iter().take(2000) {
        out.push('+');
        out.push_str(l);
        out.push('\n');
    }
    if lines.len() > 2000 {
        out.push_str("... (ilk 2000 satır gösteriliyor)\n");
    }
    Ok(out)
}

/// Verilen dosya için çalışma ağacı (`staged = false`) veya aşamalı (`staged = true`) diff döner.
pub fn get_editor_git_diff_scoped(
    root: &Path,
    file: &Path,
    staged: bool,
    is_untracked: bool,
) -> Result<String> {
    if !root.is_dir() {
        bail!("Klasör bulunamadı: {}", root.display());
    }
    let rel = rel_str_for_git(root, file);
    if is_untracked && !staged && file.is_file() {
        return synthetic_untracked_diff(&rel, file);
    }
    let args: Vec<&str> = if staged {
        vec![
            "diff",
            "--cached",
            "--no-color",
            "--no-ext-diff",
            "--",
            &rel,
        ]
    } else {
        vec!["diff", "--no-color", "--no-ext-diff", "--", &rel]
    };
    let out = git_command(root).args(&args).output()?;
    if !out.status.success() {
        bail!(
            "git diff başarısız: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let diff = String::from_utf8_lossy(&out.stdout).to_string();
    if diff.trim().is_empty() {
        return Ok(String::new());
    }
    Ok(diff)
}

/// Verilen dosya için `git diff` çıktısını döner (önce çalışma ağacı, boşsa staged).
pub fn get_editor_git_diff(root: &Path, file: &Path) -> Result<String> {
    let unstaged = get_editor_git_diff_scoped(root, file, false, false)?;
    if !unstaged.trim().is_empty() {
        return Ok(unstaged);
    }
    let staged = get_editor_git_diff_scoped(root, file, true, false)?;
    if !staged.trim().is_empty() {
        return Ok(staged);
    }
    if let Some(status) = detect_editor_git_status(root) {
        if status
            .unstaged
            .iter()
            .any(|c| c.path == file && c.is_untracked)
        {
            return get_editor_git_diff_scoped(root, file, false, true);
        }
    }
    Ok("Kaydedilmemiş Git farkı yok.".to_string())
}

fn parse_hunk_starts(line: &str) -> Option<(u32, u32)> {
    // Biçim: `@@ -old_start,old_len +new_start,new_len @@ ...`
    let inner = line.strip_prefix("@@ ")?;
    let (range_part, _) = inner.split_once(" @@")?;
    let mut parts = range_part.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;
    let old_start = old_part.split(',').next()?.parse::<u32>().unwrap_or(1);
    let new_start = new_part.split(',').next()?.parse::<u32>().unwrap_or(1);
    Some((old_start, new_start))
}

/// Unified diff metnini eski/yeni satır numaraları ve türleriyle ayrıştırır.
pub fn parse_unified_diff(raw: &str) -> Vec<ParsedDiffLine> {
    let mut out = Vec::new();
    let mut old_no: Option<u32> = None;
    let mut new_no: Option<u32> = None;

    for line in raw.lines() {
        if line.starts_with("diff --git ") {
            old_no = None;
            new_no = None;
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Header,
                old_line: None,
                new_line: None,
                text: line.to_string(),
            });
        } else if line.starts_with("index ")
            || line.starts_with("--- ")
            || line.starts_with("+++ ")
            || line.starts_with("new file mode")
            || line.starts_with("deleted file mode")
            || line.starts_with("similarity index")
            || line.starts_with("rename from")
            || line.starts_with("rename to")
        {
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Meta,
                old_line: None,
                new_line: None,
                text: line.to_string(),
            });
        } else if line.starts_with("@@ ") {
            if let Some((o, n)) = parse_hunk_starts(line) {
                old_no = Some(o);
                new_no = Some(n);
            }
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Hunk,
                old_line: None,
                new_line: None,
                text: line.to_string(),
            });
        } else if let Some(rest) = line.strip_prefix('+') {
            let n = new_no;
            if let Some(cur) = new_no.as_mut() {
                *cur += 1;
            }
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: n,
                text: rest.to_string(),
            });
        } else if let Some(rest) = line.strip_prefix('-') {
            let o = old_no;
            if let Some(cur) = old_no.as_mut() {
                *cur += 1;
            }
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Removed,
                old_line: o,
                new_line: None,
                text: rest.to_string(),
            });
        } else if let Some(rest) = line.strip_prefix(' ') {
            let o = old_no;
            let n = new_no;
            if let Some(cur) = old_no.as_mut() {
                *cur += 1;
            }
            if let Some(cur) = new_no.as_mut() {
                *cur += 1;
            }
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Context,
                old_line: o,
                new_line: n,
                text: rest.to_string(),
            });
        } else {
            out.push(ParsedDiffLine {
                kind: DiffLineKind::Meta,
                old_line: None,
                new_line: None,
                text: line.to_string(),
            });
        }
    }

    out
}

type DiffByteRange = Option<(usize, usize)>;

/// İki satır arasındaki ortak ön/son eki atarak farklı bölgenin byte aralıklarını döner.
fn inline_diff_byte_ranges(old_s: &str, new_s: &str) -> (DiffByteRange, DiffByteRange) {
    if old_s == new_s {
        return (None, None);
    }
    let old_chars: Vec<(usize, char)> = old_s.char_indices().collect();
    let new_chars: Vec<(usize, char)> = new_s.char_indices().collect();
    let mut prefix = 0usize;
    let max_prefix = old_chars.len().min(new_chars.len());
    while prefix < max_prefix && old_chars[prefix].1 == new_chars[prefix].1 {
        prefix += 1;
    }
    let mut suffix = 0usize;
    let max_suffix = (old_chars.len() - prefix).min(new_chars.len() - prefix);
    while suffix < max_suffix
        && old_chars[old_chars.len() - 1 - suffix].1 == new_chars[new_chars.len() - 1 - suffix].1
    {
        suffix += 1;
    }

    let range_for = |s: &str, chars: &[(usize, char)]| -> Option<(usize, usize)> {
        let start_idx = prefix;
        let end_idx = chars.len().saturating_sub(suffix);
        if start_idx >= end_idx {
            return None;
        }
        let start_b = chars[start_idx].0;
        let end_b = if end_idx < chars.len() {
            chars[end_idx].0
        } else {
            s.len()
        };
        (start_b < end_b).then_some((start_b, end_b))
    };

    (range_for(old_s, &old_chars), range_for(new_s, &new_chars))
}

/// Ayrıştırılmış unified diff satırlarını VS Code tarzı yan yana satır çiftlerine dönüştürür.
pub fn build_side_by_side_diff(parsed: &[ParsedDiffLine]) -> Vec<SideBySideDiffRow> {
    let mut rows = Vec::with_capacity(parsed.len());
    let mut i = 0usize;

    while i < parsed.len() {
        let line = &parsed[i];
        match line.kind {
            DiffLineKind::Header | DiffLineKind::Meta | DiffLineKind::Hunk => {
                rows.push(SideBySideDiffRow {
                    is_meta: true,
                    meta_kind: line.kind,
                    meta_text: Some(line.text.clone()),
                    left: None,
                    right: None,
                });
                i += 1;
            }
            DiffLineKind::Context => {
                rows.push(SideBySideDiffRow {
                    is_meta: false,
                    meta_kind: DiffLineKind::Context,
                    meta_text: None,
                    left: Some(SideBySideCell {
                        line_no: line.old_line,
                        kind: DiffLineKind::Context,
                        text: line.text.clone(),
                        highlight: None,
                    }),
                    right: Some(SideBySideCell {
                        line_no: line.new_line,
                        kind: DiffLineKind::Context,
                        text: line.text.clone(),
                        highlight: None,
                    }),
                });
                i += 1;
            }
            DiffLineKind::Removed | DiffLineKind::Added => {
                let mut removed = Vec::new();
                while i < parsed.len() && parsed[i].kind == DiffLineKind::Removed {
                    removed.push(&parsed[i]);
                    i += 1;
                }
                let mut added = Vec::new();
                while i < parsed.len() && parsed[i].kind == DiffLineKind::Added {
                    added.push(&parsed[i]);
                    i += 1;
                }
                let pair_len = removed.len().max(added.len());
                for k in 0..pair_len {
                    let rem = removed.get(k).copied();
                    let add = added.get(k).copied();
                    let (lh, rh) = match (rem, add) {
                        (Some(r), Some(a)) => inline_diff_byte_ranges(&r.text, &a.text),
                        _ => (None, None),
                    };
                    rows.push(SideBySideDiffRow {
                        is_meta: false,
                        meta_kind: DiffLineKind::Context,
                        meta_text: None,
                        left: rem.map(|r| SideBySideCell {
                            line_no: r.old_line,
                            kind: DiffLineKind::Removed,
                            text: r.text.clone(),
                            highlight: lh,
                        }),
                        right: add.map(|a| SideBySideCell {
                            line_no: a.new_line,
                            kind: DiffLineKind::Added,
                            text: a.text.clone(),
                            highlight: rh,
                        }),
                    });
                }
            }
        }
    }

    rows
}

/// `git log --format=%h%x1f%an%x1f%ar%x1f%D%x1f%s` çıktısını ayrıştırır.
pub fn parse_git_log(output: &str) -> Vec<GitCommitSummary> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\x1f');
            let short_hash = parts.next()?.trim().to_string();
            if short_hash.is_empty() {
                return None;
            }
            let author = parts.next().unwrap_or("").trim().to_string();
            let rel_time = parts.next().unwrap_or("").trim().to_string();
            let refs = parts.next().unwrap_or("").trim().to_string();
            let subject = parts.next().unwrap_or("").trim().to_string();
            Some(GitCommitSummary {
                short_hash,
                author,
                rel_time,
                refs,
                subject,
            })
        })
        .collect()
}

/// Depodaki son `limit` commit kaydını hafif şekilde çeker.
pub fn fetch_editor_git_log(root: &Path, limit: usize) -> Vec<GitCommitSummary> {
    if !root.is_dir() || limit == 0 {
        return Vec::new();
    }
    let lim_arg = format!("-n{}", limit);
    let Ok(out) = git_command(root)
        .args(["log", &lim_arg, "--format=%h%x1f%an%x1f%ar%x1f%D%x1f%s"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_git_log(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_git_porcelain_extended() {
        let root = Path::new("D:\\proj");
        let sample = "\
## main...origin/main [ahead 2, behind 1]
MM src/main.rs
?? notes.txt
A  new.rs
D  old.rs
R  a.rs -> b.rs
";
        let st = parse_git_porcelain(root, sample);
        assert_eq!(st.branch, "main");
        assert_eq!(st.upstream.as_deref(), Some("origin/main"));
        assert_eq!(st.ahead, 2);
        assert_eq!(st.behind, 1);
        assert_eq!(st.staged.len(), 4);
        assert_eq!(st.unstaged.len(), 2);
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

    #[test]
    fn test_parse_unified_diff_line_numbers() {
        let raw = "\
diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -10,3 +10,4 @@
 let a = 1;
-let b = 2;
+let b = 3;
+let c = 4;
 let d = 5;
";
        let parsed = parse_unified_diff(raw);
        assert_eq!(parsed[0].kind, DiffLineKind::Header);
        assert_eq!(parsed[3].kind, DiffLineKind::Hunk);
        assert_eq!(parsed[4].kind, DiffLineKind::Context);
        assert_eq!(
            (parsed[4].old_line, parsed[4].new_line),
            (Some(10), Some(10))
        );
        assert_eq!(parsed[5].kind, DiffLineKind::Removed);
        assert_eq!((parsed[5].old_line, parsed[5].new_line), (Some(11), None));
        assert_eq!(parsed[6].kind, DiffLineKind::Added);
        assert_eq!((parsed[6].old_line, parsed[6].new_line), (None, Some(11)));
        assert_eq!(parsed[7].kind, DiffLineKind::Added);
        assert_eq!((parsed[7].old_line, parsed[7].new_line), (None, Some(12)));
        assert_eq!(parsed[8].kind, DiffLineKind::Context);
        assert_eq!(
            (parsed[8].old_line, parsed[8].new_line),
            (Some(12), Some(13))
        );
    }

    #[test]
    fn test_git_stage_unstage_discard_commit_lifecycle() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("zez_git_life_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        let _ = run_git_checked(&dir, &["init"], "init").expect("git init");
        let _ = run_git_checked(&dir, &["config", "user.email", "t@example.com"], "email");
        let _ = run_git_checked(&dir, &["config", "user.name", "Test"], "name");

        let f = dir.join("hello.txt");
        fs::write(&f, "v1\n").expect("write v1");
        git_stage_file(&dir, &f).expect("stage");
        let st1 = detect_editor_git_status(&dir).expect("status");
        assert_eq!(st1.staged.len(), 1);
        git_commit(&dir, "ilk commit").expect("commit");

        fs::write(&f, "v2\n").expect("write v2");
        let diff = get_editor_git_diff_scoped(&dir, &f, false, false).expect("diff");
        assert!(diff.contains("-v1"));
        assert!(diff.contains("+v2"));

        git_stage_file(&dir, &f).expect("stage v2");
        git_unstage_file(&dir, &f).expect("unstage v2");
        let st2 = detect_editor_git_status(&dir).expect("status 2");
        assert_eq!(st2.staged.len(), 0);
        assert_eq!(st2.unstaged.len(), 1);

        git_discard_file(&dir, &f, false).expect("discard");
        assert_eq!(fs::read_to_string(&f).expect("read").trim(), "v1");

        let u = dir.join("temp.txt");
        fs::write(&u, "untracked\n").expect("write u");
        let udiff = get_editor_git_diff_scoped(&dir, &u, false, true).expect("udiff");
        assert!(udiff.contains("+untracked"));
        git_discard_file(&dir, &u, true).expect("discard u");
        assert!(!u.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_build_side_by_side_diff_and_git_log() {
        let raw = "\
@@ -10,2 +10,3 @@
 let a = 1;
-let b = old_val;
+let b = new_val;
+let c = 3;
";
        let parsed = parse_unified_diff(raw);
        let sbs = build_side_by_side_diff(&parsed);
        assert!(sbs[0].is_meta);
        assert_eq!(sbs[1].left.as_ref().map(|c| c.line_no), Some(Some(10)));
        assert_eq!(sbs[1].right.as_ref().map(|c| c.line_no), Some(Some(10)));
        // Paired modified line should have inline byte highlights on "old" / "new".
        let l2 = sbs[2].left.as_ref().expect("left");
        let r2 = sbs[2].right.as_ref().expect("right");
        assert_eq!(l2.kind, DiffLineKind::Removed);
        assert_eq!(r2.kind, DiffLineKind::Added);
        assert!(l2.highlight.is_some());
        assert!(r2.highlight.is_some());
        // Extra added line leaves left blank.
        assert!(sbs[3].left.is_none());
        assert!(sbs[3].right.is_some());

        let log_raw = "abc1234\x1fMehmet\x1f2 hours ago\x1fHEAD -> main\x1fci fix\n";
        let commits = parse_git_log(log_raw);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short_hash, "abc1234");
        assert_eq!(commits[0].subject, "ci fix");
        assert!(commits[0].refs.contains("main"));
    }
}
