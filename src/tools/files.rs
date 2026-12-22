use anyhow::Result;
use clap::ValueEnum;
use md5::Md5;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

// ---------- Kopyalama ----------

pub fn run_copy(source: &str, destination: &str, recursive: bool) -> Result<String> {
    let src = Path::new(source);
    if !src.exists() {
        anyhow::bail!("Kaynak bulunamadı: {}", source);
    }
    fs::create_dir_all(destination)?;

    if src.is_file() {
        let file_name = src.file_name().unwrap_or_default();
        let dest_path = Path::new(destination).join(file_name);
        fs::copy(src, &dest_path)?;
        Ok(format!(
            "✓ Kopyalandı: {} -> {}",
            source,
            dest_path.display()
        ))
    } else if recursive {
        copy_dir_recursive(src, Path::new(destination))?;
        Ok(format!("✓ Dizin kopyalandı: {} -> {}", source, destination))
    } else {
        anyhow::bail!("Kaynak bir dizin. --recursive kullanın.");
    }
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let dest_path = dest.join(entry.file_name());
        if ft.is_dir() {
            fs::create_dir_all(&dest_path)?;
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            fs::copy(entry.path(), &dest_path)?;
        }
    }
    Ok(())
}

// ---------- Hash / Checksum ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HashAlgorithm {
    Sha256,
    Md5,
}

impl HashAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            HashAlgorithm::Sha256 => "SHA-256",
            HashAlgorithm::Md5 => "MD5",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HashResult {
    pub algorithm: HashAlgorithm,
    pub digest: String,
    pub matches: Option<bool>,
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

pub fn run_hash_text(
    text: &str,
    algorithm: HashAlgorithm,
    expected: Option<&str>,
) -> HashResult {
    let digest = match algorithm {
        HashAlgorithm::Sha256 => bytes_to_hex(&Sha256::digest(text.as_bytes())),
        HashAlgorithm::Md5 => bytes_to_hex(&Md5::digest(text.as_bytes())),
    };
    let matches = expected
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(|e| digest.eq_ignore_ascii_case(e));
    HashResult {
        algorithm,
        digest,
        matches,
    }
}

pub fn run_hash_file(
    path: &str,
    algorithm: HashAlgorithm,
    expected: Option<&str>,
) -> Result<HashResult> {
    let p = Path::new(path);
    if !p.exists() {
        anyhow::bail!("Dosya bulunamadı: {}", path);
    }
    if !p.is_file() {
        anyhow::bail!("Belirtilen yol bir dosya değil: {}", path);
    }

    let mut file = File::open(p)?;
    let mut buf = [0u8; 8192];
    let digest = match algorithm {
        HashAlgorithm::Sha256 => {
            let mut hasher = Sha256::new();
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            bytes_to_hex(&hasher.finalize())
        }
        HashAlgorithm::Md5 => {
            let mut hasher = Md5::new();
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            bytes_to_hex(&hasher.finalize())
        }
    };

    let matches = expected
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(|e| digest.eq_ignore_ascii_case(e));

    Ok(HashResult {
        algorithm,
        digest,
        matches,
    })
}

// ---------- Dosya / Metin Arama ----------

#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub root: String,
    pub name_query: Option<String>,
    pub content_query: Option<String>,
    pub case_sensitive: bool,
    pub max_results: usize,
}

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub line_number: Option<usize>,
    pub line_text: Option<String>,
}

pub fn run_search(opts: &SearchOptions) -> Result<Vec<SearchMatch>> {
    let root = Path::new(&opts.root);
    if !root.exists() {
        anyhow::bail!("Arama dizini bulunamadı: {}", opts.root);
    }

    let name_q = opts
        .name_query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let content_q = opts
        .content_query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if name_q.is_none() && content_q.is_none() {
        anyhow::bail!("Dosya adı veya içerik için en az bir arama terimi girin.");
    }

    let name_needle = name_q.map(|q| {
        if opts.case_sensitive {
            q.to_string()
        } else {
            q.to_lowercase()
        }
    });
    let content_needle = content_q.map(|q| {
        if opts.case_sensitive {
            q.to_string()
        } else {
            q.to_lowercase()
        }
    });

    let limit = opts.max_results.max(1);
    let mut matches = Vec::new();
    search_recursive(
        root,
        name_needle.as_deref(),
        content_needle.as_deref(),
        opts.case_sensitive,
        limit,
        &mut matches,
    );
    Ok(matches)
}

fn search_recursive(
    dir: &Path,
    name_needle: Option<&str>,
    content_needle: Option<&str>,
    case_sensitive: bool,
    limit: usize,
    matches: &mut Vec<SearchMatch>,
) {
    if matches.len() >= limit {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        if matches.len() >= limit {
            break;
        }
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            let dir_name = entry.file_name();
            if dir_name == ".git" || dir_name == "target" || dir_name == "node_modules" {
                continue;
            }
            search_recursive(
                &path,
                name_needle,
                content_needle,
                case_sensitive,
                limit,
                matches,
            );
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        if let Some(needle) = name_needle {
            let fname = entry.file_name().to_string_lossy().into_owned();
            let hay = if case_sensitive {
                fname
            } else {
                fname.to_lowercase()
            };
            if !hay.contains(needle) {
                continue;
            }
        }

        if let Some(needle) = content_needle {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            // Çok büyük dosyaları bellek için atla (5 MB)
            if meta.len() > 5 * 1024 * 1024 {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            for (idx, line) in content.lines().enumerate() {
                let matched = if case_sensitive {
                    line.contains(needle)
                } else {
                    line.to_lowercase().contains(needle)
                };
                if matched {
                    let snippet = line.trim();
                    let truncated = if snippet.chars().count() > 140 {
                        let s: String = snippet.chars().take(140).collect();
                        format!("{}…", s)
                    } else {
                        snippet.to_string()
                    };
                    matches.push(SearchMatch {
                        path: path.clone(),
                        line_number: Some(idx + 1),
                        line_text: Some(truncated),
                    });
                    if matches.len() >= limit {
                        break;
                    }
                }
            }
        } else {
            matches.push(SearchMatch {
                path,
                line_number: None,
                line_text: None,
            });
        }
    }
}

// ---------- Dizin Boyutu Özeti (du) ----------

#[derive(Debug, Clone)]
pub struct DuEntry {
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub struct DuReport {
    pub root: PathBuf,
    pub total_bytes: u64,
    pub entries: Vec<DuEntry>,
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.2} {}", size, UNITS[unit])
    }
}

pub fn run_du(path: &str, max_items: usize) -> Result<DuReport> {
    let root = Path::new(path);
    if !root.exists() {
        anyhow::bail!("Yol bulunamadı: {}", path);
    }

    if root.is_file() {
        let size = root.metadata()?.len();
        return Ok(DuReport {
            root: root.to_path_buf(),
            total_bytes: size,
            entries: vec![DuEntry {
                name: root
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string()),
                is_dir: false,
                bytes: size,
            }],
        });
    }

    let mut entries = Vec::new();
    let mut total_bytes = 0u64;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if ft.is_symlink() {
            continue;
        }
        let child_path = entry.path();
        let bytes = if ft.is_dir() {
            dir_size_recursive(&child_path)
        } else {
            entry.metadata().map(|m| m.len()).unwrap_or(0)
        };
        total_bytes = total_bytes.saturating_add(bytes);
        entries.push(DuEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_dir: ft.is_dir(),
            bytes,
        });
    }

    entries.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    if max_items > 0 && entries.len() > max_items {
        entries.truncate(max_items);
    }

    Ok(DuReport {
        root: root.to_path_buf(),
        total_bytes,
        entries,
    })
}

fn dir_size_recursive(dir: &Path) -> u64 {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            total = total.saturating_add(dir_size_recursive(&entry.path()));
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}
