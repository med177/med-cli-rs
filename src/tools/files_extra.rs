use anyhow::Result;
use clap::ValueEnum;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use zip::write::SimpleFileOptions;

use crate::tools::files::{format_bytes, hash_file_prefix_sha256, run_hash_file, HashAlgorithm};

const DEDUP_PARTIAL_HASH_BYTES: usize = 4096;

// ---------- Arşiv Oluştur / Çıkar (.zip ve .tar.gz) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ArchiveAction {
    Create,
    Extract,
}

impl ArchiveAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            ArchiveAction::Create => "Oluştur",
            ArchiveAction::Extract => "Çıkar",
        }
    }
}

pub fn run_archive(action: ArchiveAction, source: &str, destination: &str) -> Result<String> {
    match action {
        ArchiveAction::Create => create_archive(source, destination),
        ArchiveAction::Extract => extract_archive(source, destination),
    }
}

fn create_archive(source: &str, archive_path: &str) -> Result<String> {
    let src = Path::new(source);
    if !src.exists() {
        anyhow::bail!("Kaynak bulunamadı: {}", source);
    }
    let out = Path::new(archive_path);
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let lower = archive_path.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        let file = File::create(out)?;
        let mut writer = zip::ZipWriter::new(file);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut count = 0usize;
        if src.is_file() {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "dosya".to_string());
            writer.start_file(name, opts)?;
            let mut f = File::open(src)?;
            io::copy(&mut f, &mut writer)?;
            count = 1;
        } else {
            add_dir_to_zip(&mut writer, src, src, opts, &mut count)?;
        }
        writer.finish()?;
        let size = fs::metadata(out).map(|m| m.len()).unwrap_or(0);
        Ok(format!(
            "✓ ZIP arşivi oluşturuldu: {} ({} dosya, {})",
            out.display(),
            count,
            format_bytes(size)
        ))
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let file = File::create(out)?;
        let enc = GzEncoder::new(file, Compression::default());
        let mut builder = tar::Builder::new(enc);
        if src.is_file() {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "dosya".to_string());
            builder.append_path_with_name(src, name)?;
        } else {
            builder.append_dir_all(".", src)?;
        }
        let enc = builder.into_inner()?;
        enc.finish()?;
        let size = fs::metadata(out).map(|m| m.len()).unwrap_or(0);
        Ok(format!(
            "✓ tar.gz arşivi oluşturuldu: {} ({})",
            out.display(),
            format_bytes(size)
        ))
    } else {
        anyhow::bail!("Desteklenen arşiv uzantıları: .zip, .tar.gz, .tgz");
    }
}

fn add_dir_to_zip(
    writer: &mut zip::ZipWriter<File>,
    root: &Path,
    dir: &Path,
    opts: SimpleFileOptions,
    count: &mut usize,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if ft.is_dir() {
            writer.add_directory(format!("{}/", rel), opts)?;
            add_dir_to_zip(writer, root, &path, opts, count)?;
        } else if ft.is_file() {
            writer.start_file(rel, opts)?;
            let mut f = File::open(&path)?;
            io::copy(&mut f, writer)?;
            *count += 1;
        }
    }
    Ok(())
}

fn extract_archive(archive_path: &str, dest_dir: &str) -> Result<String> {
    let src = Path::new(archive_path);
    if !src.is_file() {
        anyhow::bail!("Arşiv dosyası bulunamadı: {}", archive_path);
    }
    let dest = Path::new(dest_dir);
    fs::create_dir_all(dest)?;

    let lower = archive_path.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        let file = File::open(src)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut count = 0usize;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };
            let out_path = dest.join(enclosed);
            if entry.is_dir() {
                fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut out_file = File::create(&out_path)?;
                io::copy(&mut entry, &mut out_file)?;
                count += 1;
            }
        }
        Ok(format!(
            "✓ ZIP arşivi çıkarıldı: {} -> {} ({} dosya)",
            src.display(),
            dest.display(),
            count
        ))
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let file = File::open(src)?;
        let dec = GzDecoder::new(file);
        let mut archive = tar::Archive::new(dec);
        archive.unpack(dest)?;
        Ok(format!(
            "✓ tar.gz arşivi çıkarıldı: {} -> {}",
            src.display(),
            dest.display()
        ))
    } else {
        anyhow::bail!("Desteklenen arşiv uzantıları: .zip, .tar.gz, .tgz");
    }
}

// ---------- Tekrarlayan Dosya Bulucu (dedup) ----------

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub hash: String,
    pub file_size: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DedupReport {
    pub groups: Vec<DuplicateGroup>,
    pub reclaimable_bytes: u64,
    pub scanned_files: usize,
}

pub fn run_dedup(root_dir: &str) -> Result<DedupReport> {
    let root = Path::new(root_dir);
    if !root.is_dir() {
        anyhow::bail!("Dizin bulunamadı: {}", root_dir);
    }

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned = 0usize;
    collect_files_by_size(root, &mut by_size, &mut scanned);

    let mut groups = Vec::new();
    let mut reclaimable = 0u64;

    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        // Büyük eş-boyutlu dosyalarda tam SHA-256 öncesi ilk 4 KiB kısmi ön-hash ile ele.
        let candidate_buckets: Vec<Vec<PathBuf>> = if size > DEDUP_PARTIAL_HASH_BYTES as u64 {
            let mut by_prefix: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
            for p in paths {
                if let Ok(prefix_hash) = hash_file_prefix_sha256(&p, DEDUP_PARTIAL_HASH_BYTES) {
                    by_prefix.entry(prefix_hash).or_default().push(p);
                }
            }
            by_prefix
                .into_values()
                .filter(|bucket| bucket.len() >= 2)
                .collect()
        } else {
            vec![paths]
        };

        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for bucket in candidate_buckets {
            for p in bucket {
                if let Ok(res) = run_hash_file(&p.to_string_lossy(), HashAlgorithm::Sha256, None) {
                    by_hash.entry(res.digest).or_default().push(p);
                }
            }
        }
        for (hash, dup_paths) in by_hash {
            if dup_paths.len() >= 2 {
                reclaimable = reclaimable.saturating_add(size * (dup_paths.len() as u64 - 1));
                groups.push(DuplicateGroup {
                    hash,
                    file_size: size,
                    paths: dup_paths,
                });
            }
        }
    }

    groups.sort_by_key(|g| std::cmp::Reverse(g.file_size * (g.paths.len() as u64 - 1)));
    Ok(DedupReport {
        groups,
        reclaimable_bytes: reclaimable,
        scanned_files: scanned,
    })
}

fn collect_files_by_size(
    dir: &Path,
    by_size: &mut HashMap<u64, Vec<PathBuf>>,
    scanned: &mut usize,
) {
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
            collect_files_by_size(&path, by_size, scanned);
        } else if ft.is_file() {
            if let Ok(meta) = entry.metadata() {
                *scanned += 1;
                by_size.entry(meta.len()).or_default().push(path);
            }
        }
    }
}

pub fn format_dedup_report(report: &DedupReport) -> String {
    if report.groups.is_empty() {
        return format!(
            "Taranan dosya: {}\nTekrarlayan dosya bulunamadı.",
            report.scanned_files
        );
    }
    let mut lines = vec![format!(
        "Taranan dosya: {} | Tekrarlayan grup: {} | Kazanılabilir alan: {}\n",
        report.scanned_files,
        report.groups.len(),
        format_bytes(report.reclaimable_bytes)
    )];
    for (i, group) in report.groups.iter().enumerate() {
        let short_hash = if group.hash.len() > 12 {
            &group.hash[..12]
        } else {
            &group.hash
        };
        lines.push(format!(
            "Grup #{} ({}, sha256: {}…):",
            i + 1,
            format_bytes(group.file_size),
            short_hash
        ));
        for p in &group.paths {
            lines.push(format!("  - {}", p.display()));
        }
    }
    lines.join("\n")
}

// ---------- Toplu Yeniden Adlandırma (rename) ----------

#[derive(Debug, Clone)]
pub struct RenameOptions {
    pub dir: String,
    pub prefix: String,
    pub suffix: String,
    pub find: String,
    pub replace: String,
    pub numbered: bool,
    pub apply: bool,
}

#[derive(Debug, Clone)]
pub struct RenamePlanItem {
    pub from: PathBuf,
    pub to: PathBuf,
}

pub fn run_batch_rename(opts: &RenameOptions) -> Result<Vec<RenamePlanItem>> {
    let dir = Path::new(&opts.dir);
    if !dir.is_dir() {
        anyhow::bail!("Dizin bulunamadı: {}", opts.dir);
    }

    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| e.path())
        .collect();
    files.sort();

    let mut plan = Vec::new();
    for (idx, path) in files.into_iter().enumerate() {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();

        let mut new_stem = if !opts.find.is_empty() {
            stem.replace(&opts.find, &opts.replace)
        } else {
            stem
        };
        if opts.numbered {
            new_stem = format!("{:03}_{}", idx + 1, new_stem);
        }
        let new_name = format!("{}{}{}{}", opts.prefix, new_stem, opts.suffix, ext);
        let to = dir.join(new_name);
        if to != path {
            plan.push(RenamePlanItem { from: path, to });
        }
    }

    if opts.apply {
        for item in &plan {
            if item.to.exists() {
                anyhow::bail!(
                    "Hedef dosya zaten mevcut, işlem durduruldu: {}",
                    item.to.display()
                );
            }
        }
        for item in &plan {
            fs::rename(&item.from, &item.to)?;
        }
    }

    Ok(plan)
}

pub fn format_rename_plan(items: &[RenamePlanItem], applied: bool) -> String {
    if items.is_empty() {
        return "Yeniden adlandırılacak dosya değişikliği yok.".to_string();
    }
    let header = if applied {
        format!("✓ {} dosya yeniden adlandırıldı:\n", items.len())
    } else {
        format!(
            "Önizleme (dry-run) — {} dosya değişecek (uygulamak için '--apply' seçin):\n",
            items.len()
        )
    };
    let mut lines = vec![header];
    for item in items {
        let from_name = item
            .from
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let to_name = item
            .to
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        lines.push(format!("  {}  ->  {}", from_name, to_name));
    }
    lines.join("\n")
}

// ---------- Dosya İzleyici (polling, cross-platform) ----------

type FileSnapshot = HashMap<PathBuf, (u64, Option<SystemTime>)>;

fn snapshot_path(root: &Path) -> FileSnapshot {
    let mut map = HashMap::new();
    if root.is_file() {
        if let Ok(meta) = root.metadata() {
            map.insert(root.to_path_buf(), (meta.len(), meta.modified().ok()));
        }
        return map;
    }
    snapshot_dir(root, &mut map);
    map
}

fn snapshot_dir(dir: &Path, map: &mut FileSnapshot) {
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
            snapshot_dir(&path, map);
        } else if ft.is_file() {
            if let Ok(meta) = entry.metadata() {
                map.insert(path, (meta.len(), meta.modified().ok()));
            }
        }
    }
}

pub fn run_watch_polling(
    path: &str,
    interval_ms: u64,
    max_events: usize,
    mut on_event: impl FnMut(String),
) -> Result<()> {
    let root = Path::new(path);
    if !root.exists() {
        anyhow::bail!("İzlenecek yol bulunamadı: {}", path);
    }
    let interval = Duration::from_millis(interval_ms.max(200));
    let mut prev = snapshot_path(root);
    on_event(format!(
        "İzleniyor: {} ({} dosya, {} ms aralık)",
        path,
        prev.len(),
        interval.as_millis()
    ));

    let mut emitted = 0usize;
    loop {
        std::thread::sleep(interval);
        let curr = snapshot_path(root);
        let mut events = Vec::new();

        for (p, info) in &curr {
            match prev.get(p) {
                None => events.push(format!("[OLUŞTURULDU] {}", p.display())),
                Some(old) if old != info => events.push(format!("[DEĞİŞTİRİLDİ] {}", p.display())),
                _ => {}
            }
        }
        for p in prev.keys() {
            if !curr.contains_key(p) {
                events.push(format!("[SİLİNDİ] {}", p.display()));
            }
        }
        events.sort();
        for ev in events {
            on_event(ev);
            emitted += 1;
            if max_events > 0 && emitted >= max_events {
                return Ok(());
            }
        }
        prev = curr;
    }
}

// ---------- Sistem Bilgisi (sysinfo) ----------

pub fn run_sysinfo() -> String {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    std::thread::sleep(Duration::from_millis(120));
    sys.refresh_cpu_all();

    let os_name = sysinfo::System::long_os_version().unwrap_or_else(|| "Bilinmiyor".to_string());
    let kernel = sysinfo::System::kernel_version().unwrap_or_else(|| "-".to_string());
    let host = sysinfo::System::host_name().unwrap_or_else(|| "-".to_string());
    let uptime_s = sysinfo::System::uptime();
    let hours = uptime_s / 3600;
    let mins = (uptime_s % 3600) / 60;

    let cpu_count = sys.cpus().len();
    let cpu_usage: f32 = if cpu_count > 0 {
        sys.cpus().iter().map(|c| c.cpu_usage()).sum::<f32>() / cpu_count as f32
    } else {
        0.0
    };
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "-".to_string());

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();

    let mut lines = vec![
        format!("Bilgisayar Adı : {}", host),
        format!("İşletim Sistemi: {} (çekirdek: {})", os_name, kernel),
        format!("Mimari         : {}", std::env::consts::ARCH),
        format!("Çalışma Süresi : {} sa {} dk", hours, mins),
        format!(
            "CPU            : {} ({} çekirdek, kullanım %{:.1})",
            cpu_brand, cpu_count, cpu_usage
        ),
        format!(
            "Bellek (RAM)   : {} / {}",
            format_bytes(used_mem),
            format_bytes(total_mem)
        ),
        "\nDiskler:".to_string(),
    ];

    let disks = sysinfo::Disks::new_with_refreshed_list();
    for disk in &disks {
        let total = disk.total_space();
        let avail = disk.available_space();
        let used = total.saturating_sub(avail);
        lines.push(format!(
            "  - {} ({}) : {} / {} kullanımda",
            disk.mount_point().display(),
            disk.file_system().to_string_lossy(),
            format_bytes(used),
            format_bytes(total)
        ));
    }

    lines.join("\n")
}
