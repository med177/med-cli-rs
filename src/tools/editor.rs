//! Yerleşik kod editörü için ortak dosya ve dizin ağacı çekirdeği.
//!
//! Bu modül hiçbir GUI/CLI bağımlılığı içermez; dizin listeleme, dosya arama,
//! dil tespiti, güvenli okuma, atomik kaydetme ve temel dosya/klasör işlemlerini sağlar.

use anyhow::{bail, Context, Result};
use ignore::{WalkBuilder, WalkState};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Editörde tek seferde açılabilecek varsayılan maksimum dosya boyutu (5 MB).
pub const DEFAULT_MAX_EDITOR_FILE_BYTES: u64 = 5 * 1024 * 1024;

/// Ağaç taramasında varsayılan olarak atlanan gürültülü dizinler.
pub const DEFAULT_IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".next",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    ".idea",
];

/// Dosya ağacında gösterilen tek bir dosya veya klasör girdisi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

/// Desteklenen metin kodlamaları (harici bağımlılık olmadan).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Windows1254,
}

impl EditorEncoding {
    pub const ALL: &'static [EditorEncoding] = &[
        EditorEncoding::Utf8,
        EditorEncoding::Utf8Bom,
        EditorEncoding::Utf16Le,
        EditorEncoding::Windows1254,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Windows1254 => "Windows-1254",
        }
    }
}

/// Satır sonu biçimi (`LF` veya `CRLF`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Lf => Self::Crlf,
            Self::Crlf => Self::Lf,
        }
    }
}

/// Windows-1254 (Türkçe) 0x80..=0xFF byte → Unicode eşleme tablosu.
const WIN1254_HIGH: [char; 128] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{008E}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{009E}', '\u{0178}',
    '\u{00A0}', '\u{00A1}', '\u{00A2}', '\u{00A3}', '\u{00A4}', '\u{00A5}', '\u{00A6}', '\u{00A7}',
    '\u{00A8}', '\u{00A9}', '\u{00AA}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{00AF}',
    '\u{00B0}', '\u{00B1}', '\u{00B2}', '\u{00B3}', '\u{00B4}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
    '\u{00B8}', '\u{00B9}', '\u{00BA}', '\u{00BB}', '\u{00BC}', '\u{00BD}', '\u{00BE}', '\u{00BF}',
    '\u{00C0}', '\u{00C1}', '\u{00C2}', '\u{00C3}', '\u{00C4}', '\u{00C5}', '\u{00C6}', '\u{00C7}',
    '\u{00C8}', '\u{00C9}', '\u{00CA}', '\u{00CB}', '\u{00CC}', '\u{00CD}', '\u{00CE}', '\u{00CF}',
    '\u{011E}', '\u{00D1}', '\u{00D2}', '\u{00D3}', '\u{00D4}', '\u{00D5}', '\u{00D6}', '\u{00D7}',
    '\u{00D8}', '\u{00D9}', '\u{00DA}', '\u{00DB}', '\u{00DC}', '\u{0130}', '\u{015E}', '\u{00DF}',
    '\u{00E0}', '\u{00E1}', '\u{00E2}', '\u{00E3}', '\u{00E4}', '\u{00E5}', '\u{00E6}', '\u{00E7}',
    '\u{00E8}', '\u{00E9}', '\u{00EA}', '\u{00EB}', '\u{00EC}', '\u{00ED}', '\u{00EE}', '\u{00EF}',
    '\u{011F}', '\u{00F1}', '\u{00F2}', '\u{00F3}', '\u{00F4}', '\u{00F5}', '\u{00F6}', '\u{00F7}',
    '\u{00F8}', '\u{00F9}', '\u{00FA}', '\u{00FB}', '\u{00FC}', '\u{0131}', '\u{015F}', '\u{00FF}',
];

/// Ham bayt dizisinden metin kodlamasını algılayıp UTF-8 `String`e çözer.
pub fn decode_editor_bytes(bytes: &[u8]) -> Result<(String, EditorEncoding)> {
    // UTF-8 BOM (EF BB BF)
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let s = std::str::from_utf8(&bytes[3..])
            .map_err(|_| anyhow::anyhow!("Dosya geçerli UTF-8 BOM kodlamasında değil."))?;
        return Ok((s.to_string(), EditorEncoding::Utf8Bom));
    }
    // UTF-16 LE BOM (FF FE)
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len().is_multiple_of(2) {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let s = String::from_utf16(&units)
            .map_err(|_| anyhow::anyhow!("Dosya geçerli UTF-16 LE kodlamasında değil."))?;
        return Ok((s, EditorEncoding::Utf16Le));
    }
    // İkili (binary) dosya koruması (BOM'suz NUL baytı)
    let probe_len = bytes.len().min(8192);
    if bytes[..probe_len].contains(&0) {
        bail!("İkili (binary) dosya metin olarak açılamıyor.");
    }
    // Standart UTF-8
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok((s.to_string(), EditorEncoding::Utf8));
    }
    // Geçerli UTF-8 değilse Windows-1254 (Türkçe ANSI) olarak çöz.
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            out.push(WIN1254_HIGH[(b - 0x80) as usize]);
        }
    }
    Ok((out, EditorEncoding::Windows1254))
}

/// Metni seçili kodlamaya göre bayt dizisine dönüştürür.
pub fn encode_editor_text(text: &str, encoding: EditorEncoding) -> Vec<u8> {
    match encoding {
        EditorEncoding::Utf8 => text.as_bytes().to_vec(),
        EditorEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + text.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        EditorEncoding::Utf16Le => {
            let mut out = Vec::with_capacity(2 + text.len() * 2);
            out.extend_from_slice(&[0xFF, 0xFE]);
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out
        }
        EditorEncoding::Windows1254 => {
            let mut out = Vec::with_capacity(text.len());
            for ch in text.chars() {
                let code = ch as u32;
                if code < 0x80 {
                    out.push(code as u8);
                } else if let Some(idx) = WIN1254_HIGH.iter().position(|&c| c == ch) {
                    out.push(0x80 + idx as u8);
                } else {
                    out.push(b'?');
                }
            }
            out
        }
    }
}

/// Metnin mevcut satır sonu biçimini algılar.
pub fn detect_line_ending(text: &str) -> LineEnding {
    let crlf = text.matches("\r\n").count();
    let total_lf = text.matches('\n').count();
    let lf_only = total_lf.saturating_sub(crlf);
    if crlf > lf_only {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    }
}

/// Metindeki tüm satır sonlarını (`\r\n`, `\r`, `\n`) hedef biçime çevirir.
pub fn convert_line_endings(text: &str, ending: LineEnding) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    match ending {
        LineEnding::Lf => normalized,
        LineEnding::Crlf => normalized.replace('\n', "\r\n"),
    }
}

/// Basit ve güvenli HTML/XML girintileme biçimlendiricisi (2 boşluk).
fn format_html_basic(input: &str) -> String {
    let mut out = String::new();
    let mut indent: usize = 0;
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let Some(rel_end) = input[i..].find('>') else {
                out.push_str(&input[i..]);
                break;
            };
            let tag = input[i..=i + rel_end].trim();
            let is_closing = tag.starts_with("</");
            let is_self_closing = tag.ends_with("/>")
                || tag.starts_with("<!")
                || tag.starts_with("<?")
                || matches!(
                    tag.split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_start_matches('<')
                        .trim_end_matches('>')
                        .to_lowercase()
                        .as_str(),
                    "br" | "hr" | "img" | "input" | "meta" | "link" | "area" | "base" | "col"
                );
            if is_closing {
                indent = indent.saturating_sub(1);
            }
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            for _ in 0..indent {
                out.push_str("  ");
            }
            out.push_str(tag);
            out.push('\n');
            if !is_closing && !is_self_closing {
                indent += 1;
            }
            i += rel_end + 1;
        } else {
            let next_tag = input[i..].find('<').map(|p| i + p).unwrap_or(input.len());
            let text = input[i..next_tag].trim();
            if !text.is_empty() {
                for _ in 0..indent {
                    out.push_str("  ");
                }
                out.push_str(text);
                out.push('\n');
            }
            i = next_tag;
        }
    }
    out
}

/// Genel kod dilleri için güvenli boşluk normalizasyonu (satır sonu boşluğu + EOF newline).
fn normalize_whitespace_safe(text: &str) -> String {
    let mut out = Vec::new();
    let mut blank_run = 0usize;
    for line in text.lines() {
        let trimmed = line.trim_end_matches([' ', '\t']);
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 2 {
                out.push(String::new());
            }
        } else {
            blank_run = 0;
            out.push(trimmed.to_string());
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{}\n", out.join("\n"))
    }
}

/// Editör içeriğini dile göre biçimlendirir ve hedef satır sonunu uygular.
/// Başarıda `(yeni_içerik, kısa_bilgi_etiketi)` döner.
pub fn format_editor_content(
    content: &str,
    language: &str,
    line_ending: LineEnding,
) -> Result<(String, &'static str)> {
    format_editor_content_ex(content, language, line_ending, None)
}

/// Sistemde yüklü bir harici formatter komutunu (`stdin → stdout`) çalıştırır.
/// Araç yüklü değilse `None`, çalıştıysa `Some(Ok(çıktı))` veya `Some(Err(hata))` döner.
fn try_external_formatter(
    program: &str,
    args: &[&str],
    input: &str,
) -> Option<std::result::Result<String, String>> {
    use std::process::{Command, Stdio};

    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    if output.status.success() {
        String::from_utf8(output.stdout).ok().map(Ok)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            Some(Err(format!("{} hata koduyla döndü", program)))
        } else {
            let first = stderr.lines().next().unwrap_or(&stderr).to_string();
            Some(Err(format!("{}: {}", program, first)))
        }
    }
}

/// Editör içeriğini önce varsa harici formatter (`rustfmt`, `gofmt`, `ruff`/`black`, `prettier`),
/// yoksa yerleşik biçimlendirici veya güvenli boşluk normalizasyonu ile biçimlendirir.
pub fn format_editor_content_ex(
    content: &str,
    language: &str,
    line_ending: LineEnding,
    file_name: Option<&str>,
) -> Result<(String, &'static str)> {
    let normalized_in = convert_line_endings(content, LineEnding::Lf);

    let ext_attempt: Option<(&'static str, std::result::Result<String, String>)> = match language {
        "rust" => try_external_formatter("rustfmt", &["--edition", "2021"], &normalized_in)
            .map(|r| ("rustfmt ile biçimlendirildi", r)),
        "go" => try_external_formatter("gofmt", &[], &normalized_in)
            .map(|r| ("gofmt ile biçimlendirildi", r)),
        "python" => try_external_formatter("ruff", &["format", "-"], &normalized_in)
            .map(|r| ("ruff format ile biçimlendirildi", r))
            .or_else(|| {
                try_external_formatter("black", &["-q", "-"], &normalized_in)
                    .map(|r| ("black ile biçimlendirildi", r))
            }),
        "javascript" | "typescript" | "tsx" | "css" | "html" | "json" | "yaml" | "markdown" => {
            let fallback_name = match language {
                "javascript" => "file.js",
                "typescript" => "file.ts",
                "tsx" => "file.tsx",
                "css" => "file.css",
                "html" => "file.html",
                "json" => "file.json",
                "yaml" => "file.yaml",
                "markdown" => "file.md",
                _ => "file.txt",
            };
            let stdin_path = file_name.unwrap_or(fallback_name);
            let prog = if cfg!(target_os = "windows") {
                "prettier.cmd"
            } else {
                "prettier"
            };
            try_external_formatter(prog, &["--stdin-filepath", stdin_path], &normalized_in)
                .map(|r| ("prettier ile biçimlendirildi", r))
        }
        _ => None,
    };

    if let Some((ok_label, Ok(formatted))) = ext_attempt {
        return Ok((convert_line_endings(&formatted, line_ending), ok_label));
    }

    let (formatted_lf, label) = match language {
        "json" => {
            let val: serde_json::Value = serde_json::from_str(&normalized_in)
                .map_err(|e| anyhow::anyhow!("JSON ayrıştırılamadı: {}", e))?;
            let pretty = serde_json::to_string_pretty(&val)
                .map_err(|e| anyhow::anyhow!("JSON biçimlendirilemedi: {}", e))?;
            (format!("{}\n", pretty), "JSON biçimlendirildi")
        }
        "toml" => {
            let val: toml::Value = toml::from_str(&normalized_in)
                .map_err(|e| anyhow::anyhow!("TOML ayrıştırılamadı: {}", e))?;
            let pretty = toml::to_string_pretty(&val)
                .map_err(|e| anyhow::anyhow!("TOML biçimlendirilemedi: {}", e))?;
            (pretty, "TOML biçimlendirildi")
        }
        "yaml" => {
            let val: serde_yaml_ng::Value = serde_yaml_ng::from_str(&normalized_in)
                .map_err(|e| anyhow::anyhow!("YAML ayrıştırılamadı: {}", e))?;
            let pretty = serde_yaml_ng::to_string(&val)
                .map_err(|e| anyhow::anyhow!("YAML biçimlendirilemedi: {}", e))?;
            (pretty, "YAML biçimlendirildi")
        }
        "sql" => (
            format!(
                "{}\n",
                crate::tools::devtools_more::run_sql_format(&normalized_in, false)
            ),
            "SQL biçimlendirildi",
        ),
        "html" => (
            format_html_basic(&normalized_in),
            "HTML/XML biçimlendirildi",
        ),
        _ => (
            normalize_whitespace_safe(&normalized_in),
            "Boşluk ve satır sonları temizlendi",
        ),
    };
    Ok((convert_line_endings(&formatted_lf, line_ending), label))
}

/// Editöre yüklenmiş metin dosyasının içeriği ve üst verisi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorFileContent {
    pub path: PathBuf,
    pub content: String,
    pub language: &'static str,
    pub encoding: EditorEncoding,
    pub line_ending: LineEnding,
    pub size: u64,
    pub line_count: usize,
}

/// Verilen dosya veya klasör adının güvenli ve tek bileşenli olup olmadığını doğrular.
pub fn validate_entry_name(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        bail!("Dosya veya klasör adı boş olamaz.");
    }
    if trimmed == "." || trimmed == ".." {
        bail!("Geçersiz ad: '{}'.", trimmed);
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        bail!("Ad yol ayracı içeremez: '{}'.", trimmed);
    }
    Ok(trimmed)
}

/// Verilen dizin adının gürültü filtresine takılıp takılmadığını döner.
pub fn is_ignored_editor_dir(name: &str) -> bool {
    DEFAULT_IGNORED_DIRS.contains(&name)
}

/// Verilen dizinin yalnızca bir alt seviyesini listeler (klasörler üstte, alfabetik).
pub fn list_editor_dir(
    dir: &Path,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
) -> Result<Vec<EditorEntry>> {
    if !dir.exists() {
        bail!("Dizin bulunamadı: {}", dir.display());
    }
    if !dir.is_dir() {
        bail!("Belirtilen yol bir dizin değil: {}", dir.display());
    }

    let read = fs::read_dir(dir).with_context(|| format!("Dizin okunamadı: {}", dir.display()))?;
    let mut entries = Vec::new();

    for item in read {
        let Ok(entry) = item else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let is_dir = meta.is_dir();
        if is_dir && ignore_noisy_dirs && is_ignored_editor_dir(&name) {
            continue;
        }
        entries.push(EditorEntry {
            name,
            path,
            is_dir,
            size: if is_dir { 0 } else { meta.len() },
        });
    }

    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(entries)
}

/// Kök dizin altında ada/yola göre hızlı dosya araması yapar.
pub fn search_editor_files(
    root: &Path,
    query: &str,
    max_results: usize,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
) -> Result<Vec<EditorEntry>> {
    if !root.is_dir() {
        bail!("Arama kökü bir dizin değil: {}", root.display());
    }
    let needle = query.trim().to_lowercase();
    if needle.is_empty() || max_results == 0 {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(current) = stack.pop() {
        if results.len() >= max_results {
            break;
        }
        let Ok(read) = fs::read_dir(&current) else {
            continue;
        };
        let mut children: Vec<EditorEntry> = Vec::new();
        for item in read.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            if is_dir && ignore_noisy_dirs && is_ignored_editor_dir(&name) {
                continue;
            }
            children.push(EditorEntry {
                name,
                path,
                is_dir,
                size: if is_dir { 0 } else { meta.len() },
            });
        }
        children.sort_by_key(|a| a.name.to_lowercase());

        for entry in children {
            if results.len() >= max_results {
                break;
            }
            let rel = entry
                .path
                .strip_prefix(root)
                .unwrap_or(&entry.path)
                .to_string_lossy()
                .replace('\\', "/");
            if entry.is_dir {
                stack.push(entry.path);
            } else if rel.to_lowercase().contains(&needle) {
                results.push(entry);
            }
        }
    }

    results.sort_by_key(|a| a.name.to_lowercase());
    Ok(results)
}

/// Proje kökündeki tüm dosyaları (gürültü/gizli filtrelerine uyarak) çok çekirdekli paralel listeler.
pub fn list_editor_files_recursive(
    root: &Path,
    max_files: usize,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
) -> Result<Vec<EditorEntry>> {
    if !root.is_dir() {
        bail!("Dizin bulunamadı: {}", root.display());
    }
    if max_files == 0 {
        return Ok(Vec::new());
    }

    let files = Mutex::new(Vec::<EditorEntry>::new());
    let file_count = AtomicUsize::new(0);

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(move |entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if !show_hidden && name.starts_with('.') {
                return false;
            }
            if entry.file_type().is_some_and(|ft| ft.is_dir())
                && ignore_noisy_dirs
                && is_ignored_editor_dir(&name)
            {
                return false;
            }
            true
        })
        .build_parallel();

    walker.run(|| {
        Box::new(|entry_res| {
            if file_count.load(Ordering::Relaxed) >= max_files {
                return WalkState::Quit;
            }
            let Ok(entry) = entry_res else {
                return WalkState::Continue;
            };
            if !entry.file_type().is_some_and(|ft| ft.is_file()) {
                return WalkState::Continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.into_path();
            if let Ok(mut guard) = files.lock() {
                if guard.len() >= max_files {
                    file_count.store(max_files, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                guard.push(EditorEntry {
                    name,
                    path,
                    is_dir: false,
                    size,
                });
                let len = guard.len();
                file_count.store(len, Ordering::Relaxed);
                if len >= max_files {
                    return WalkState::Quit;
                }
            }
            WalkState::Continue
        })
    });

    let mut out = files.into_inner().unwrap_or_default();
    out.sort_by(|a, b| {
        let ra = a
            .path
            .strip_prefix(root)
            .unwrap_or(&a.path)
            .to_string_lossy()
            .to_lowercase();
        let rb = b
            .path
            .strip_prefix(root)
            .unwrap_or(&b.path)
            .to_string_lossy()
            .to_lowercase();
        ra.cmp(&rb)
    });
    out.truncate(max_files);
    Ok(out)
}

/// Küçük harf duyarsız basit fuzzy eşleştirme skoru (yüksek skor = daha iyi eşleşme).
pub fn fuzzy_match_score(query: &str, candidate: &str) -> Option<i32> {
    let q: Vec<char> = query
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if q.is_empty() {
        return Some(0);
    }
    let c_lower = candidate.replace('\\', "/").to_lowercase();
    let chars: Vec<char> = c_lower.chars().collect();
    let file_start = c_lower.rfind('/').map(|i| i + 1).unwrap_or(0);

    let mut qi = 0usize;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;

    for (ci, &ch) in chars.iter().enumerate() {
        if qi < q.len() && ch == q[qi] {
            score += 10;
            if ci >= file_start {
                score += 8;
            }
            if ci == 0 || matches!(chars[ci - 1], '/' | '_' | '-' | '.') {
                score += 12;
            }
            if let Some(prev) = prev_match {
                if ci == prev + 1 {
                    score += 15;
                } else {
                    score -= ((ci - prev - 1) as i32).min(8);
                }
            }
            prev_match = Some(ci);
            qi += 1;
        }
    }

    if qi == q.len() {
        // Kısa dosya yollarını hafifçe öne al
        let len_penalty = (chars.len() as i32 / 8).min(12);
        Some(score - len_penalty)
    } else {
        None
    }
}

/// Önbelleğe alınmış dosya listesinde fuzzy arama yapar ve en iyi eşleşmeleri sıralar.
pub fn fuzzy_search_editor_files(
    files: &[EditorEntry],
    root: &Path,
    query: &str,
    max_results: usize,
) -> Vec<EditorEntry> {
    if max_results == 0 {
        return Vec::new();
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return files.iter().take(max_results).cloned().collect();
    }

    let mut scored: Vec<(i32, &EditorEntry)> = files
        .iter()
        .filter_map(|entry| {
            let rel = entry
                .path
                .strip_prefix(root)
                .unwrap_or(&entry.path)
                .to_string_lossy()
                .replace('\\', "/");
            let score = fuzzy_match_score(trimmed, &rel)?;
            Some((score, entry))
        })
        .collect();

    scored.sort_by(|(sa, ea), (sb, eb)| {
        sb.cmp(sa)
            .then_with(|| ea.name.to_lowercase().cmp(&eb.name.to_lowercase()))
    });
    scored
        .into_iter()
        .take(max_results)
        .map(|(_, e)| e.clone())
        .collect()
}

/// Gelişmiş proje içi arama/değiştirme seçenekleri (VS Code uyumlu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EditorSearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    pub preserve_case: bool,
}

/// Proje içi içerik araması sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalSearchHit {
    pub path: PathBuf,
    pub line: u32,
    pub col: u32,
    pub preview: String,
    /// `preview` içindeki eşleşen alt metinlerin UTF-8 byte aralıkları `(start, end)`.
    pub match_ranges: Vec<(usize, usize)>,
}

fn build_search_regex(query: &str, opts: EditorSearchOptions) -> Result<regex::Regex> {
    let base = if opts.use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let pattern = if opts.whole_word {
        format!(r"\b(?:{})\b", base)
    } else {
        base
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!opts.case_sensitive)
        .build()
        .map_err(|e| anyhow::anyhow!("Geçersiz arama ifadesi (regex): {}", e))
}

fn apply_preserve_case(matched: &str, replacement: &str) -> String {
    let has_alpha = matched.chars().any(|c| c.is_alphabetic());
    if !has_alpha {
        return replacement.to_string();
    }
    let all_upper = matched
        .chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_uppercase());
    if all_upper {
        return replacement.to_uppercase();
    }
    let all_lower = matched
        .chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_lowercase());
    if all_lower {
        return replacement.to_lowercase();
    }
    let mut m_chars = matched.chars();
    let first_upper = m_chars.next().is_some_and(|c| c.is_uppercase());
    let rest_lower = m_chars
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_lowercase());
    if first_upper && rest_lower {
        let mut r_chars = replacement.chars();
        if let Some(first) = r_chars.next() {
            let mut out = String::with_capacity(replacement.len());
            out.extend(first.to_uppercase());
            out.push_str(&r_chars.as_str().to_lowercase());
            return out;
        }
    }
    replacement.to_string()
}

/// Proje kökündeki metin dosyalarında gelişmiş içerik araması yapar (`max_hits` sınırlı).
pub fn search_editor_content_ex(
    root: &Path,
    query: &str,
    opts: EditorSearchOptions,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
    max_hits: usize,
) -> Result<Vec<GlobalSearchHit>> {
    if !root.is_dir() {
        bail!("Arama kökü bir dizin değil: {}", root.display());
    }
    if query.is_empty() || max_hits == 0 {
        return Ok(Vec::new());
    }
    let re = build_search_regex(query, opts)?;
    let hits = Mutex::new(Vec::<GlobalSearchHit>::new());
    let hit_count = AtomicUsize::new(0);
    let seen_files = AtomicUsize::new(0);
    const MAX_SCANNED_FILES: usize = 4000;

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(move |entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if !show_hidden && name.starts_with('.') {
                return false;
            }
            if entry.file_type().is_some_and(|ft| ft.is_dir())
                && ignore_noisy_dirs
                && is_ignored_editor_dir(&name)
            {
                return false;
            }
            true
        })
        .build_parallel();

    walker.run(|| {
        Box::new(|entry_res| {
            if hit_count.load(Ordering::Relaxed) >= max_hits {
                return WalkState::Quit;
            }
            let Ok(entry) = entry_res else {
                return WalkState::Continue;
            };
            if !entry.file_type().is_some_and(|ft| ft.is_file()) {
                return WalkState::Continue;
            }
            if seen_files.fetch_add(1, Ordering::Relaxed) >= MAX_SCANNED_FILES {
                return WalkState::Quit;
            }
            // Büyük veya ikili dosyaları hızlıca atla
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size > 2 * 1024 * 1024 {
                return WalkState::Continue;
            }
            let path = entry.into_path();
            let Ok(bytes) = fs::read(&path) else {
                return WalkState::Continue;
            };
            if bytes.iter().take(1024).any(|&b| b == 0) {
                return WalkState::Continue;
            }
            let Ok(text) = std::str::from_utf8(&bytes) else {
                return WalkState::Continue;
            };

            let mut local_hits = Vec::new();
            for (line_idx, line) in text.lines().enumerate() {
                if local_hits.len() >= max_hits {
                    break;
                }
                let Some(first_match) = re.find(line) else {
                    continue;
                };
                let col = line[..first_match.start()].chars().count() as u32 + 1;
                let trimmed = line.trim();
                let char_count = trimmed.chars().count();
                let preview = if char_count > 140 {
                    // Eşleşme önizleme penceresinde mutlaka görünsün.
                    let lead_ws = line.len() - line.trim_start().len();
                    let rel_b = first_match.start().saturating_sub(lead_ws);
                    let match_char = trimmed
                        .char_indices()
                        .take_while(|(bi, _)| *bi < rel_b)
                        .count();
                    let start_c = match_char.saturating_sub(40);
                    let end_c = (start_c + 120).min(char_count);
                    let slice: String = trimmed
                        .chars()
                        .skip(start_c)
                        .take(end_c - start_c)
                        .collect();
                    let prefix = if start_c > 0 { "…" } else { "" };
                    let suffix = if end_c < char_count { "…" } else { "" };
                    format!("{}{}{}", prefix, slice, suffix)
                } else {
                    trimmed.to_string()
                };
                let match_ranges: Vec<(usize, usize)> = re
                    .find_iter(&preview)
                    .filter(|m| m.start() < m.end())
                    .map(|m| (m.start(), m.end()))
                    .collect();
                local_hits.push(GlobalSearchHit {
                    path: path.clone(),
                    line: line_idx as u32 + 1,
                    col,
                    preview,
                    match_ranges,
                });
            }

            if !local_hits.is_empty() {
                if let Ok(mut guard) = hits.lock() {
                    for h in local_hits {
                        if guard.len() >= max_hits {
                            hit_count.store(max_hits, Ordering::Relaxed);
                            return WalkState::Quit;
                        }
                        guard.push(h);
                    }
                    let len = guard.len();
                    hit_count.store(len, Ordering::Relaxed);
                    if len >= max_hits {
                        return WalkState::Quit;
                    }
                }
            }
            WalkState::Continue
        })
    });

    let mut out = hits.into_inner().unwrap_or_default();
    out.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.line.cmp(&b.line)));
    out.truncate(max_hits);
    Ok(out)
}

/// Proje kökündeki metin dosyalarında içerik araması yapar (`max_hits` sınırlı).
pub fn search_editor_content(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
    max_hits: usize,
) -> Result<Vec<GlobalSearchHit>> {
    search_editor_content_ex(
        root,
        query,
        EditorSearchOptions {
            case_sensitive,
            ..Default::default()
        },
        show_hidden,
        ignore_noisy_dirs,
        max_hits,
    )
}

/// Proje kökündeki metin dosyalarında gelişmiş toplu değiştirme yapar.
/// `(değişen_dosya_sayısı, toplam_değişiklik_sayısı)` döner.
pub fn replace_in_editor_files_ex(
    root: &Path,
    query: &str,
    replacement: &str,
    opts: EditorSearchOptions,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
) -> Result<(usize, usize)> {
    if !root.is_dir() {
        bail!("Klasör bulunamadı: {}", root.display());
    }
    if query.is_empty() {
        bail!("Aranacak metin boş olamaz.");
    }
    let re = build_search_regex(query, opts)?;
    let files = list_editor_files_recursive(root, 4000, show_hidden, ignore_noisy_dirs)?;
    let mut files_changed = 0usize;
    let mut total_replaced = 0usize;

    for entry in files {
        if entry.size > 2 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = fs::read(&entry.path) else {
            continue;
        };
        if bytes.iter().take(1024).any(|&b| b == 0) {
            continue;
        }
        let Ok(content) = String::from_utf8(bytes) else {
            continue;
        };

        let mut count = 0usize;
        let updated = re.replace_all(&content, |caps: &regex::Captures| {
            count += 1;
            let matched = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            if opts.preserve_case {
                apply_preserve_case(matched, replacement)
            } else if opts.use_regex {
                let mut dst = String::new();
                caps.expand(replacement, &mut dst);
                dst
            } else {
                replacement.to_string()
            }
        });
        if count == 0 {
            continue;
        }

        write_editor_file_atomic(&entry.path, &updated)?;
        files_changed += 1;
        total_replaced += count;
    }

    Ok((files_changed, total_replaced))
}

/// Proje kökündeki metin dosyalarında düz metin toplu değiştirme yapar.
/// `(değişen_dosya_sayısı, toplam_değişiklik_sayısı)` döner.
pub fn replace_in_editor_files(
    root: &Path,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    show_hidden: bool,
    ignore_noisy_dirs: bool,
) -> Result<(usize, usize)> {
    replace_in_editor_files_ex(
        root,
        query,
        replacement,
        EditorSearchOptions {
            case_sensitive,
            ..Default::default()
        },
        show_hidden,
        ignore_noisy_dirs,
    )
}

/// Dosya uzantısı veya adına göre `tree-sitter` / `gpui-kit` uyumlu dil kimliğini belirler.
pub fn detect_editor_language(path: &Path) -> &'static str {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();

    match file_name.as_str() {
        "dockerfile" | "makefile" | "gnumakefile" => return "bash",
        "cargo.lock" => return "toml",
        ".gitignore" | ".env" | ".env.example" | ".editorconfig" => return "bash",
        _ => {}
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "rs" => "rust",
        "toml" => "toml",
        "json" | "jsonc" => "json",
        "yaml" | "yml" => "yaml",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "py" | "pyi" => "python",
        "go" => "go",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "html" | "htm" | "svg" | "xml" => "html",
        "css" | "scss" | "sass" | "less" => "css",
        "sql" => "sql",
        "md" | "markdown" | "mdx" => "markdown",
        "sh" | "bash" | "zsh" | "fish" | "env" => "bash",
        "diff" | "patch" => "diff",
        _ => "text",
    }
}

/// Dil kimliğinin durum çubuğunda gösterilecek okunabilir adını döner.
pub fn detect_editor_language_label(lang_id: &str) -> &'static str {
    match lang_id {
        "rust" => "Rust",
        "toml" => "TOML",
        "json" => "JSON",
        "yaml" => "YAML",
        "javascript" => "JavaScript",
        "typescript" => "TypeScript",
        "tsx" => "TSX",
        "python" => "Python",
        "go" => "Go",
        "c" => "C",
        "cpp" => "C++",
        "html" => "HTML/XML",
        "css" => "CSS",
        "sql" => "SQL",
        "markdown" => "Markdown",
        "bash" => "Shell",
        "diff" => "Diff",
        _ => "Düz Metin",
    }
}

/// Bir dosyayı boyut ve ikili (binary) kontrolü yaparak UTF-8 olarak okur.
pub fn read_editor_file(path: &Path, max_bytes: u64) -> Result<EditorFileContent> {
    if !path.exists() {
        bail!("Dosya bulunamadı: {}", path.display());
    }
    if path.is_dir() {
        bail!("Bu bir dizin, dosya olarak açılamaz: {}", path.display());
    }
    let meta = fs::metadata(path)
        .with_context(|| format!("Dosya bilgisi okunamadı: {}", path.display()))?;
    let size = meta.len();
    if size > max_bytes {
        bail!(
            "Dosya editör limitini aşıyor ({} bayt > {} bayt): {}",
            size,
            max_bytes,
            path.display()
        );
    }
    let bytes = fs::read(path).with_context(|| format!("Dosya okunamadı: {}", path.display()))?;
    let (content, encoding) =
        decode_editor_bytes(&bytes).map_err(|e| anyhow::anyhow!("{} ({})", e, path.display()))?;
    let line_ending = detect_line_ending(&content);
    let language = detect_editor_language(path);
    let line_count = if content.is_empty() {
        1
    } else {
        content.lines().count()
    };

    Ok(EditorFileContent {
        path: path.to_path_buf(),
        content,
        language,
        encoding,
        line_ending,
        size,
        line_count,
    })
}

/// Metin içeriğini seçili kodlama ve satır sonuyla atomik olarak kaydeder; yazılan bayt sayısını döner.
pub fn write_editor_file_with_options(
    path: &Path,
    content: &str,
    encoding: EditorEncoding,
    line_ending: LineEnding,
) -> Result<u64> {
    let prepared = convert_line_endings(content, line_ending);
    let encoded = encode_editor_text(&prepared, encoding);
    let byte_len = encoded.len() as u64;
    write_editor_bytes_atomic(path, &encoded)?;
    Ok(byte_len)
}

/// Metin içeriğini aynı dizinde geçici bir dosyaya yazıp atomik olarak hedefe taşır.
pub fn write_editor_file_atomic(path: &Path, content: &str) -> Result<()> {
    write_editor_bytes_atomic(path, content.as_bytes())
}

fn write_editor_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(dir) = parent {
        fs::create_dir_all(dir)
            .with_context(|| format!("Üst dizin oluşturulamadı: {}", dir.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("editor_file");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_name = format!(".{}.{}.{}.zez_tmp", file_name, pid, nanos);
    let tmp_path = match parent {
        Some(dir) => dir.join(tmp_name),
        None => PathBuf::from(tmp_name),
    };

    let write_res = (|| -> Result<()> {
        let mut file = fs::File::create(&tmp_path)
            .with_context(|| format!("Geçici dosya oluşturulamadı: {}", tmp_path.display()))?;
        file.write_all(bytes)
            .with_context(|| format!("Geçici dosyaya yazılamadı: {}", tmp_path.display()))?;
        file.sync_all()
            .with_context(|| format!("Dosya diske senkronize edilemedi: {}", tmp_path.display()))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        // Windows üzerinde hedef dosya kilitli veya var olduğunda yedekli yerine koyma dene.
        #[cfg(target_os = "windows")]
        {
            if path.exists() {
                let _ = fs::remove_file(path);
                if fs::rename(&tmp_path, path).is_ok() {
                    return Ok(());
                }
            }
        }
        let _ = fs::remove_file(&tmp_path);
        return Err(rename_err).with_context(|| format!("Dosya kaydedilemedi: {}", path.display()));
    }

    Ok(())
}

/// Yeni boş bir dosya oluşturur; dosya zaten varsa hata döner.
pub fn create_editor_file(path: &Path) -> Result<()> {
    if path.exists() {
        bail!("Hedef zaten mevcut: {}", path.display());
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("Üst dizin oluşturulamadı: {}", parent.display()))?;
    }
    fs::File::create(path).with_context(|| format!("Dosya oluşturulamadı: {}", path.display()))?;
    Ok(())
}

/// Yeni bir klasör oluşturur; hedef zaten varsa hata döner.
pub fn create_editor_dir(path: &Path) -> Result<()> {
    if path.exists() {
        bail!("Hedef zaten mevcut: {}", path.display());
    }
    fs::create_dir_all(path)
        .with_context(|| format!("Klasör oluşturulamadı: {}", path.display()))?;
    Ok(())
}

/// Dosya veya klasörü yeniden adlandırır / taşır; hedef zaten varsa hata döner.
pub fn rename_editor_entry(from: &Path, to: &Path) -> Result<()> {
    if !from.exists() {
        bail!("Kaynak bulunamadı: {}", from.display());
    }
    if to.exists() {
        bail!("Hedef zaten mevcut: {}", to.display());
    }
    if let Some(parent) = to.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("Hedef üst dizin oluşturulamadı: {}", parent.display()))?;
    }
    fs::rename(from, to).with_context(|| {
        format!(
            "Yeniden adlandırılamadı: {} -> {}",
            from.display(),
            to.display()
        )
    })?;
    Ok(())
}

/// Dosya veya klasörü siler (kök dizinlere karşı temel güvenlik korumasıyla).
pub fn delete_editor_entry(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("Silinecek yol bulunamadı: {}", path.display());
    }
    if path.parent().is_none() {
        bail!("Kök dizin silinemez: {}", path.display());
    }
    if path.is_dir() {
        fs::remove_dir_all(path)
            .with_context(|| format!("Klasör silinemedi: {}", path.display()))?;
    } else {
        fs::remove_file(path).with_context(|| format!("Dosya silinemedi: {}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_options_whole_word_regex_and_highlights() {
        let dir = std::env::temp_dir().join(format!("zez_srch_ex_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        let f = dir.join("sample.txt");
        fs::write(&f, "Regular expression\nreg and REG\nfoo42 bar\n").expect("write");

        // Whole word
        let ww = search_editor_content_ex(
            &dir,
            "reg",
            EditorSearchOptions {
                whole_word: true,
                ..Default::default()
            },
            false,
            true,
            50,
        )
        .expect("whole word");
        assert_eq!(ww.len(), 1);
        assert_eq!(ww[0].line, 2);
        assert_eq!(ww[0].match_ranges.len(), 2);
        assert_eq!(
            &ww[0].preview[ww[0].match_ranges[0].0..ww[0].match_ranges[0].1],
            "reg"
        );
        assert_eq!(
            &ww[0].preview[ww[0].match_ranges[1].0..ww[0].match_ranges[1].1],
            "REG"
        );

        // Regex
        let rx = search_editor_content_ex(
            &dir,
            r"foo\d+",
            EditorSearchOptions {
                use_regex: true,
                ..Default::default()
            },
            false,
            true,
            50,
        )
        .expect("regex");
        assert_eq!(rx.len(), 1);
        assert_eq!(rx[0].line, 3);
        assert_eq!(
            &rx[0].preview[rx[0].match_ranges[0].0..rx[0].match_ranges[0].1],
            "foo42"
        );

        // Preserve case replace
        let (files, count) = replace_in_editor_files_ex(
            &dir,
            "reg",
            "sim",
            EditorSearchOptions {
                whole_word: true,
                preserve_case: true,
                ..Default::default()
            },
            false,
            true,
        )
        .expect("replace");
        assert_eq!((files, count), (1, 2));
        let updated = fs::read_to_string(&f).expect("read");
        assert!(updated.contains("sim and SIM"));
        assert!(updated.contains("Regular expression"));

        assert_eq!(apply_preserve_case("Regular", "simple"), "Simple");
        let _ = fs::remove_dir_all(&dir);
    }
}
