use anyhow::Result;
use clap::ValueEnum;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::tools::files::format_bytes;

// ---------- 1. .env Karşılaştırıcı & Doğrulayıcı ----------

pub fn run_env_check(env_path: &str, example_path: Option<&str>) -> Result<String> {
    let (env_keys, env_empty, env_dups) = parse_env_file(env_path)?;
    let mut lines = vec![format!(
        "Dosya: {} ({} benzersiz anahtar)",
        env_path,
        env_keys.len()
    )];
    if !env_dups.is_empty() {
        lines.push(format!("⚠ Tekrarlanan anahtarlar: {}", env_dups.join(", ")));
    }
    if !env_empty.is_empty() {
        lines.push(format!(
            "– Boş değerli anahtarlar: {}",
            env_empty.join(", ")
        ));
    }

    if let Some(ex_path) = example_path.map(str::trim).filter(|s| !s.is_empty()) {
        let (ex_keys, _, _) = parse_env_file(ex_path)?;
        let missing: Vec<&String> = ex_keys.difference(&env_keys).collect();
        let extra: Vec<&String> = env_keys.difference(&ex_keys).collect();
        lines.push(format!("\nKarşılaştırma: {}", ex_path));
        if missing.is_empty() {
            lines.push("  ✓ Eksik anahtar yok.".to_string());
        } else {
            lines.push(format!(
                "  ✗ Eksik anahtarlar ({}): {}",
                missing.len(),
                missing
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !extra.is_empty() {
            lines.push(format!(
                "  + Örnekte olmayan anahtarlar ({}): {}",
                extra.len(),
                extra
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(lines.join("\n"))
}

fn parse_env_file(path: &str) -> Result<(BTreeSet<String>, Vec<String>, Vec<String>)> {
    let content = fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!(".env dosyası okunamadı ({}): {}", path, e))?;
    let mut keys = BTreeSet::new();
    let mut empty = Vec::new();
    let mut dups = Vec::new();

    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let t = t.strip_prefix("export ").unwrap_or(t);
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().to_string();
            let val = v.trim();
            if !keys.insert(key.clone()) {
                dups.push(key.clone());
            }
            if val.is_empty() || val == "\"\"" || val == "''" {
                empty.push(key);
            }
        }
    }
    Ok((keys, empty, dups))
}

// ---------- 2. Satır Sonu Dönüştürücü (CRLF ↔ LF) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum EolMode {
    Detect,
    Lf,
    Crlf,
}

impl EolMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            EolMode::Detect => "Tespit",
            EolMode::Lf => "LF (Unix)",
            EolMode::Crlf => "CRLF (Windows)",
        }
    }
}

pub fn run_eol(path: &str, mode: EolMode) -> Result<String> {
    let p = Path::new(path);
    if !p.is_file() {
        anyhow::bail!("Dosya bulunamadı: {}", path);
    }
    let content = fs::read_to_string(p)?;
    let crlf_count = content.matches("\r\n").count();
    let lf_only_count = content.matches('\n').count().saturating_sub(crlf_count);

    match mode {
        EolMode::Detect => {
            let kind = match (crlf_count > 0, lf_only_count > 0) {
                (true, true) => "Karışık (CRLF + LF)",
                (true, false) => "CRLF (Windows)",
                (false, true) => "LF (Unix/macOS)",
                (false, false) => "Satır sonu yok",
            };
            Ok(format!(
                "Dosya : {}\nTür   : {}\nCRLF  : {}\nLF    : {}",
                path, kind, crlf_count, lf_only_count
            ))
        }
        EolMode::Lf => {
            let converted = content.replace("\r\n", "\n");
            fs::write(p, &converted)?;
            Ok(format!("✓ LF biçimine dönüştürüldü: {}", path))
        }
        EolMode::Crlf => {
            let converted = content.replace("\r\n", "\n").replace('\n', "\r\n");
            fs::write(p, &converted)?;
            Ok(format!("✓ CRLF biçimine dönüştürüldü: {}", path))
        }
    }
}

// ---------- 3. Kod Satır Sayacı (loc) ----------

#[derive(Default)]
struct LangStats {
    files: usize,
    code: usize,
    comment: usize,
    blank: usize,
}

pub fn run_loc(root_dir: &str) -> Result<String> {
    let root = Path::new(root_dir);
    if !root.is_dir() {
        anyhow::bail!("Dizin bulunamadı: {}", root_dir);
    }
    let mut stats: BTreeMap<&'static str, LangStats> = BTreeMap::new();
    collect_loc(root, &mut stats);

    let mut lines = vec![format!(
        "{:<14} {:>6} {:>8} {:>8} {:>8}",
        "Dil", "Dosya", "Kod", "Yorum", "Boş"
    )];
    lines.push("-".repeat(48));

    let (mut t_files, mut t_code, mut t_comment, mut t_blank) = (0, 0, 0, 0);
    for (lang, st) in &stats {
        t_files += st.files;
        t_code += st.code;
        t_comment += st.comment;
        t_blank += st.blank;
        lines.push(format!(
            "{:<14} {:>6} {:>8} {:>8} {:>8}",
            lang, st.files, st.code, st.comment, st.blank
        ));
    }
    lines.push("-".repeat(48));
    lines.push(format!(
        "{:<14} {:>6} {:>8} {:>8} {:>8}",
        "TOPLAM", t_files, t_code, t_comment, t_blank
    ));
    Ok(lines.join("\n"))
}

fn collect_loc(dir: &Path, stats: &mut BTreeMap<&'static str, LangStats>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            let name = entry.file_name();
            if name == ".git" || name == "target" || name == "node_modules" {
                continue;
            }
            collect_loc(&path, stats);
        } else if ft.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase());
            let (lang, comment_prefix) = match ext.as_deref() {
                Some("rs") => ("Rust", "//"),
                Some("js" | "jsx" | "mjs") => ("JavaScript", "//"),
                Some("ts" | "tsx") => ("TypeScript", "//"),
                Some("py") => ("Python", "#"),
                Some("go") => ("Go", "//"),
                Some("c" | "h" | "cpp" | "cs" | "java") => ("C/C++/Java", "//"),
                Some("toml" | "yaml" | "yml" | "sh" | "ps1") => ("Config/Shell", "#"),
                Some("md") => ("Markdown", "<!--"),
                Some("json") => ("JSON", ""),
                Some("html" | "xml" | "svg") => ("HTML/XML", "<!--"),
                Some("css" | "scss") => ("CSS", "/*"),
                _ => continue,
            };
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let entry_stat = stats.entry(lang).or_default();
            entry_stat.files += 1;
            for line in content.lines() {
                let t = line.trim();
                if t.is_empty() {
                    entry_stat.blank += 1;
                } else if !comment_prefix.is_empty() && t.starts_with(comment_prefix) {
                    entry_stat.comment += 1;
                } else {
                    entry_stat.code += 1;
                }
            }
        }
    }
}

// ---------- 4. Büyük Dosya Böl / Birleştir ----------

pub fn run_split_file(path: &str, chunk_kb: u64, output_dir: &str) -> Result<String> {
    let src = Path::new(path);
    if !src.is_file() {
        anyhow::bail!("Dosya bulunamadı: {}", path);
    }
    let chunk_size = (chunk_kb.max(1)) * 1024;
    let out_dir = Path::new(output_dir);
    fs::create_dir_all(out_dir)?;

    let fname = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "parca".to_string());
    let mut reader = File::open(src)?;
    let mut part_idx = 0usize;
    let mut total_written = 0u64;
    let mut buf = vec![0u8; chunk_size.min(4 * 1024 * 1024) as usize];

    loop {
        let mut written_in_part = 0u64;
        let part_path = out_dir.join(format!("{}.part{:03}", fname, part_idx + 1));
        let mut part_file: Option<File> = None;

        while written_in_part < chunk_size {
            let remain = (chunk_size - written_in_part) as usize;
            let to_read = remain.min(buf.len());
            let n = reader.read(&mut buf[..to_read])?;
            if n == 0 {
                break;
            }
            let f = match &mut part_file {
                Some(f) => f,
                None => part_file.insert(File::create(&part_path)?),
            };
            f.write_all(&buf[..n])?;
            written_in_part += n as u64;
            total_written += n as u64;
        }
        if written_in_part == 0 {
            break;
        }
        part_idx += 1;
    }

    Ok(format!(
        "✓ Bölündü: {} -> {} parça ({}, klasör: {})",
        path,
        part_idx,
        format_bytes(total_written),
        out_dir.display()
    ))
}

pub fn run_join_files(first_part: &str, output_file: &str) -> Result<String> {
    let first = Path::new(first_part);
    let first_name = first
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base_name = first_name
        .split_once(".part")
        .map(|(base, _)| base.to_string())
        .ok_or_else(|| anyhow::anyhow!("Beklenen biçim: dosya.ext.part001"))?;
    let parent = first.parent().unwrap_or_else(|| Path::new("."));

    let mut parts: Vec<PathBuf> = fs::read_dir(parent)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| {
                    n.to_string_lossy()
                        .starts_with(&format!("{}.part", base_name))
                })
                .unwrap_or(false)
        })
        .collect();
    parts.sort();
    if parts.is_empty() {
        anyhow::bail!("Birleştirilecek parça bulunamadı.");
    }

    let mut out = File::create(output_file)?;
    let mut total = 0u64;
    for p in &parts {
        let mut f = File::open(p)?;
        total += std::io::copy(&mut f, &mut out)?;
    }

    Ok(format!(
        "✓ {} parça birleştirildi -> {} ({})",
        parts.len(),
        output_file,
        format_bytes(total)
    ))
}

// ---------- 5. Çalışan Süreçler (ps) ----------

pub fn run_ps(filter: Option<&str>, limit: usize) -> String {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All);
    let q = filter.unwrap_or("").trim().to_lowercase();

    let mut procs: Vec<(u32, String, u64, f32)> = sys
        .processes()
        .iter()
        .map(|(pid, p)| {
            (
                pid.as_u32(),
                p.name().to_string_lossy().into_owned(),
                p.memory(),
                p.cpu_usage(),
            )
        })
        .filter(|(_, name, _, _)| q.is_empty() || name.to_lowercase().contains(&q))
        .collect();

    procs.sort_by_key(|p| std::cmp::Reverse(p.2));
    procs.truncate(limit.clamp(1, 200));

    let mut lines = vec![format!(
        "{:>8} {:>11} {:>7}  {}",
        "PID", "RAM", "CPU%", "Süreç Adı"
    )];
    lines.push("-".repeat(52));
    for (pid, name, mem, cpu) in procs {
        lines.push(format!(
            "{:>8} {:>11} {:>6.1}%  {}",
            pid,
            format_bytes(mem),
            cpu,
            name
        ));
    }
    lines.join("\n")
}

// ---------- 6. Proje Artık Temizlik Önerici (clean) ----------

pub fn run_clean_scan(root_dir: &str, apply: bool) -> Result<String> {
    let root = Path::new(root_dir);
    if !root.is_dir() {
        anyhow::bail!("Dizin bulunamadı: {}", root_dir);
    }
    let mut found = Vec::new();
    find_artifact_dirs(root, &mut found);
    found.sort_by_key(|(_, sz)| std::cmp::Reverse(*sz));

    if found.is_empty() {
        return Ok("Temizlenecek bilinen artık klasör bulunamadı.".to_string());
    }

    let total: u64 = found.iter().map(|(_, s)| *s).sum();
    let mut lines = vec![format!(
        "{} ({} klasör, toplam {}):\n",
        if apply {
            "Silinen artık klasörler"
        } else {
            "Önizleme (dry-run) — bulunacak artık klasörler"
        },
        found.len(),
        format_bytes(total)
    )];

    for (dir, sz) in &found {
        if apply {
            match fs::remove_dir_all(dir) {
                Ok(()) => lines.push(format!(
                    "  [SİLİNDİ] {:>10}  {}",
                    format_bytes(*sz),
                    dir.display()
                )),
                Err(e) => lines.push(format!(
                    "  [HATA]    {:>10}  {} ({})",
                    format_bytes(*sz),
                    dir.display(),
                    e
                )),
            }
        } else {
            lines.push(format!("  {:>10}  {}", format_bytes(*sz), dir.display()));
        }
    }
    Ok(lines.join("\n"))
}

fn find_artifact_dirs(dir: &Path, found: &mut Vec<(PathBuf, u64)>) {
    const TARGETS: [&str; 7] = [
        "node_modules",
        "target",
        "__pycache__",
        "dist",
        "build",
        ".next",
        ".cache",
    ];
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() || !ft.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" {
            continue;
        }
        let path = entry.path();
        if TARGETS.contains(&name.as_str()) {
            let size = dir_size(&path);
            found.push((path, size));
        } else {
            find_artifact_dirs(&path, found);
        }
    }
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            sum = sum.saturating_add(dir_size(&entry.path()));
        } else if let Ok(m) = entry.metadata() {
            sum = sum.saturating_add(m.len());
        }
    }
    sum
}

// ---------- 7. Pano (Clipboard) Okuma / Yazma ----------

pub fn run_clip_read() -> Result<String> {
    let mut cb =
        arboard::Clipboard::new().map_err(|e| anyhow::anyhow!("Panoya erişilemedi: {}", e))?;
    cb.get_text()
        .map_err(|e| anyhow::anyhow!("Panodan metin okunamadı: {}", e))
}

pub fn run_clip_write(text: &str) -> Result<String> {
    let mut cb =
        arboard::Clipboard::new().map_err(|e| anyhow::anyhow!("Panoya erişilemedi: {}", e))?;
    cb.set_text(text.to_string())
        .map_err(|e| anyhow::anyhow!("Panoya yazılamadı: {}", e))?;
    Ok(format!(
        "✓ {} karakter panoya kopyalandı.",
        text.chars().count()
    ))
}
