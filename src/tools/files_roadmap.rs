//! Dosya & Sistem yol haritası araçları:
//! `sync`, `encrypt` / `decrypt`, `image`, `pdf`, `tree`, `replace` (bulk-find-replace).

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, bail, Context, Result};
use argon2::Argon2;
use ignore::WalkBuilder;
use image::{imageops::FilterType, ImageFormat};
use lopdf::{Dictionary, Document, Object, ObjectId};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use crate::tools::files::{format_bytes, run_hash_file, HashAlgorithm};

// =========================================================================
// 1. SYNC (Tek yönlü dizin senkronizasyonu)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncAction {
    pub kind: String, // "copy" | "update" | "delete" | "skip"
    pub rel_path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub source: String,
    pub destination: String,
    pub applied: bool,
    pub copied: usize,
    pub updated: usize,
    pub deleted: usize,
    pub skipped: usize,
    pub actions: Vec<SyncAction>,
}

/// İki dizini tek yönlü senkronize eder (SHA-256 içerik karşılaştırmalı).
/// Varsayılan olarak dry-run modundadır; `apply = true` verilmedikçe diskte değişiklik yapmaz.
pub fn run_sync(
    source: &Path,
    destination: &Path,
    delete_extra: bool,
    apply: bool,
) -> Result<SyncReport> {
    if !source.is_dir() {
        bail!(
            "Kaynak dizin bulunamadı veya dizin değil: {}",
            source.display()
        );
    }
    let mut actions = Vec::new();
    let mut src_files = BTreeMap::<PathBuf, PathBuf>::new();
    collect_files_rel(source, source, &mut src_files)?;

    let mut dst_files = BTreeMap::<PathBuf, PathBuf>::new();
    if destination.is_dir() {
        collect_files_rel(destination, destination, &mut dst_files)?;
    }

    let (mut copied, mut updated, mut deleted, mut skipped) = (0, 0, 0, 0);

    for (rel, src_abs) in &src_files {
        let dst_abs = destination.join(rel);
        let src_len = fs::metadata(src_abs)?.len();
        if !dst_abs.exists() {
            copied += 1;
            actions.push(SyncAction {
                kind: "copy".to_string(),
                rel_path: rel.to_string_lossy().replace('\\', "/"),
                bytes: src_len,
            });
            if apply {
                if let Some(parent) = dst_abs.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(src_abs, &dst_abs)?;
            }
        } else {
            let dst_len = fs::metadata(&dst_abs)?.len();
            let same = if src_len != dst_len {
                false
            } else {
                let h1 =
                    run_hash_file(&src_abs.to_string_lossy(), HashAlgorithm::Sha256, None)?.digest;
                let h2 =
                    run_hash_file(&dst_abs.to_string_lossy(), HashAlgorithm::Sha256, None)?.digest;
                h1 == h2
            };
            if same {
                skipped += 1;
            } else {
                updated += 1;
                actions.push(SyncAction {
                    kind: "update".to_string(),
                    rel_path: rel.to_string_lossy().replace('\\', "/"),
                    bytes: src_len,
                });
                if apply {
                    if let Some(parent) = dst_abs.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(src_abs, &dst_abs)?;
                }
            }
        }
    }

    if delete_extra {
        for (rel, dst_abs) in &dst_files {
            if !src_files.contains_key(rel) {
                let len = fs::metadata(dst_abs).map(|m| m.len()).unwrap_or(0);
                deleted += 1;
                actions.push(SyncAction {
                    kind: "delete".to_string(),
                    rel_path: rel.to_string_lossy().replace('\\', "/"),
                    bytes: len,
                });
                if apply {
                    let _ = fs::remove_file(dst_abs);
                }
            }
        }
    }

    Ok(SyncReport {
        source: source.to_string_lossy().to_string(),
        destination: destination.to_string_lossy().to_string(),
        applied: apply,
        copied,
        updated,
        deleted,
        skipped,
        actions,
    })
}

fn collect_files_rel(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files_rel(root, &path, out)?;
        } else if path.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.insert(rel, path);
        }
    }
    Ok(())
}

pub fn format_sync_report(r: &SyncReport) -> String {
    let mode = if r.applied {
        "UYGULANDI"
    } else {
        "ÖNİZLEME (dry-run)"
    };
    let mut out = format!(
        "Sync [{}]: {} -> {}\nKopyalanacak: {} | Güncellenecek: {} | Silinecek: {} | Aynı (atlanan): {}\n",
        mode, r.source, r.destination, r.copied, r.updated, r.deleted, r.skipped
    );
    for a in r.actions.iter().take(100) {
        out.push_str(&format!(
            "  [{}] {} ({})\n",
            a.kind,
            a.rel_path,
            format_bytes(a.bytes)
        ));
    }
    if r.actions.len() > 100 {
        out.push_str(&format!("  ... ve {} işlem daha\n", r.actions.len() - 100));
    }
    out.trim_end().to_string()
}

// =========================================================================
// 2. ENCRYPT / DECRYPT (AES-256-GCM + Argon2id)
// =========================================================================

const ENC_MAGIC: &[u8; 4] = b"ZEZ1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

fn derive_aes_key(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow!("Anahtar türetme (Argon2id) hatası: {}", e))?;
    Ok(key)
}

fn fill_random(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|e| anyhow!("Rastgele bayt üretilemedi: {}", e))?;
    Ok(())
}

/// Dosyayı AES-256-GCM + Argon2id ile şifreler (`ZEZ1 || salt[16] || nonce[12] || ciphertext+tag`).
pub fn run_encrypt_file(input: &Path, output: &Path, password: &str) -> Result<u64> {
    if password.is_empty() {
        bail!("Şifreleme parolası boş olamaz.");
    }
    let plaintext =
        fs::read(input).with_context(|| format!("Kaynak dosya okunamadı: {}", input.display()))?;
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    fill_random(&mut salt)?;
    fill_random(&mut nonce_bytes)?;

    let key = derive_aes_key(password, &salt)?;
    let cipher = Aes256Gcm::new(&key.into());
    let nonce = Nonce::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_ref())
        .map_err(|e| anyhow!("Şifreleme hatası: {}", e))?;

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut file = File::create(output)?;
    file.write_all(ENC_MAGIC)?;
    file.write_all(&salt)?;
    file.write_all(&nonce_bytes)?;
    file.write_all(&ciphertext)?;
    Ok((ENC_MAGIC.len() + SALT_LEN + NONCE_LEN + ciphertext.len()) as u64)
}

/// `run_encrypt_file` ile şifrelenmiş dosyayı çözer.
pub fn run_decrypt_file(input: &Path, output: &Path, password: &str) -> Result<u64> {
    if password.is_empty() {
        bail!("Şifre çözme parolası boş olamaz.");
    }
    let data =
        fs::read(input).with_context(|| format!("Şifreli dosya okunamadı: {}", input.display()))?;
    let header_len = ENC_MAGIC.len() + SALT_LEN + NONCE_LEN;
    if data.len() < header_len || &data[..4] != ENC_MAGIC {
        bail!("Geçersiz şifreli dosya biçimi (ZEZ1 başlığı bulunamadı).");
    }
    let salt = &data[4..4 + SALT_LEN];
    let nonce_bytes = &data[4 + SALT_LEN..header_len];
    let ciphertext = &data[header_len..];

    let nonce_arr: [u8; NONCE_LEN] = nonce_bytes
        .try_into()
        .map_err(|_| anyhow!("Geçersiz nonce uzunluğu."))?;
    let key = derive_aes_key(password, salt)?;
    let cipher = Aes256Gcm::new(&key.into());
    let nonce = Nonce::from(nonce_arr);
    let plaintext = cipher
        .decrypt(&nonce, ciphertext)
        .map_err(|_| anyhow!("Şifre çözülemedi: parola hatalı veya dosya bozuk."))?;

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(output, &plaintext)?;
    Ok(plaintext.len() as u64)
}

// =========================================================================
// 3. IMAGE (info/exif, strip-exif, resize, convert)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfoReport {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub size_bytes: u64,
    pub exif: Vec<(String, String)>,
}

pub fn run_image_info(path: &Path) -> Result<ImageInfoReport> {
    let meta =
        fs::metadata(path).with_context(|| format!("Görsel bulunamadı: {}", path.display()))?;
    let reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let format = reader
        .format()
        .map(|f| format!("{:?}", f))
        .unwrap_or_else(|| "Unknown".to_string());
    let (width, height) = reader.into_dimensions()?;

    let mut exif_fields = Vec::new();
    if let Ok(file) = File::open(path) {
        let mut bufreader = BufReader::new(file);
        if let Ok(exif) = exif::Reader::new().read_from_container(&mut bufreader) {
            for field in exif.fields() {
                exif_fields.push((
                    field.tag.to_string(),
                    field.display_value().with_unit(&exif).to_string(),
                ));
            }
        }
    }

    Ok(ImageInfoReport {
        path: path.to_string_lossy().to_string(),
        width,
        height,
        format,
        size_bytes: meta.len(),
        exif: exif_fields,
    })
}

pub fn format_image_info(r: &ImageInfoReport) -> String {
    let mut out = format!(
        "Görsel: {}\nBoyut: {}x{} | Format: {} | Dosya: {}\n",
        r.path,
        r.width,
        r.height,
        r.format,
        format_bytes(r.size_bytes)
    );
    if r.exif.is_empty() {
        out.push_str("EXIF: veri bulunamadı.");
    } else {
        out.push_str(&format!("EXIF ({} alan):\n", r.exif.len()));
        for (k, v) in &r.exif {
            out.push_str(&format!("  {}: {}\n", k, v));
        }
    }
    out.trim_end().to_string()
}

fn image_format_from_path(path: &Path) -> Result<ImageFormat> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => Ok(ImageFormat::Png),
        "jpg" | "jpeg" => Ok(ImageFormat::Jpeg),
        "gif" => Ok(ImageFormat::Gif),
        "webp" => Ok(ImageFormat::WebP),
        "bmp" => Ok(ImageFormat::Bmp),
        _ => bail!(
            "Desteklenmeyen çıktı görsel uzantısı: '.{}' (png, jpg, gif, webp, bmp)",
            ext
        ),
    }
}

/// Görseli yeniden boyutlandırır, format dönüştürür veya yeniden kodlayarak EXIF temizler.
pub fn run_image_transform(
    input: &Path,
    output: &Path,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<String> {
    let mut img =
        image::open(input).with_context(|| format!("Görsel açılamadı: {}", input.display()))?;
    match (width, height) {
        (Some(w), Some(h)) => {
            img = img.resize_exact(w.max(1), h.max(1), FilterType::Lanczos3);
        }
        (Some(w), None) => {
            let ratio = w.max(1) as f64 / img.width().max(1) as f64;
            let h = (img.height() as f64 * ratio).round().max(1.0) as u32;
            img = img.resize(w.max(1), h, FilterType::Lanczos3);
        }
        (None, Some(h)) => {
            let ratio = h.max(1) as f64 / img.height().max(1) as f64;
            let w = (img.width() as f64 * ratio).round().max(1.0) as u32;
            img = img.resize(w, h.max(1), FilterType::Lanczos3);
        }
        (None, None) => {}
    }
    let fmt = image_format_from_path(output)?;
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    img.save_with_format(output, fmt)?;
    Ok(format!(
        "Görsel kaydedildi (EXIF temizlendi): {} ({}x{}, {:?})",
        output.display(),
        img.width(),
        img.height(),
        fmt
    ))
}

// =========================================================================
// 4. PDF (text extract, merge, split)
// =========================================================================

pub fn run_pdf_extract_text(input: &Path) -> Result<String> {
    let doc =
        Document::load(input).with_context(|| format!("PDF yüklenemedi: {}", input.display()))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if pages.is_empty() {
        return Ok(String::new());
    }
    let text = doc
        .extract_text(&pages)
        .map_err(|e| anyhow!("PDF metin çıkarma hatası: {}", e))?;
    Ok(text)
}

pub fn run_pdf_info(input: &Path) -> Result<ValueInfo> {
    let doc =
        Document::load(input).with_context(|| format!("PDF yüklenemedi: {}", input.display()))?;
    let pages = doc.get_pages().len();
    let size = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    Ok(ValueInfo {
        path: input.to_string_lossy().to_string(),
        pages,
        version: doc.version.clone(),
        size_bytes: size,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueInfo {
    pub path: String,
    pub pages: usize,
    pub version: String,
    pub size_bytes: u64,
}

/// Birden fazla PDF dosyasını tek bir PDF dosyasında birleştirir.
pub fn run_pdf_merge(inputs: &[PathBuf], output: &Path) -> Result<String> {
    if inputs.is_empty() {
        bail!("Birleştirilecek en az bir PDF dosyası belirtin.");
    }
    let mut max_id = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for path in inputs {
        let mut doc =
            Document::load(path).with_context(|| format!("PDF açılamadı: {}", path.display()))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for (_, object_id) in doc.get_pages() {
            if let Ok(obj) = doc.get_object(object_id) {
                documents_pages.insert(object_id, obj.clone());
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog_object = Some((
                    catalog_object
                        .as_ref()
                        .map(|(id, _)| *id)
                        .unwrap_or(object_id),
                    object,
                ));
            }
            b"Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut dictionary = dictionary.clone();
                    if let Some((_, ref obj)) = pages_object {
                        if let Ok(old_dict) = obj.as_dict() {
                            dictionary.extend(old_dict);
                        }
                    }
                    pages_object = Some((
                        pages_object
                            .as_ref()
                            .map(|(id, _)| *id)
                            .unwrap_or(object_id),
                        Object::Dictionary(dictionary),
                    ));
                }
            }
            b"Page" => {}
            _ => {
                merged.objects.insert(object_id, object);
            }
        }
    }

    let (pages_id, pages_obj) =
        pages_object.ok_or_else(|| anyhow!("PDF Pages nesnesi bulunamadı."))?;
    let (catalog_id, catalog_obj) =
        catalog_object.ok_or_else(|| anyhow!("PDF Catalog nesnesi bulunamadı."))?;

    let mut kids = Vec::new();
    for (object_id, object) in documents_pages {
        if let Ok(mut dict) = object.as_dict().cloned() {
            dict.set("Parent", pages_id);
            merged.objects.insert(object_id, Object::Dictionary(dict));
            kids.push(object_id.into());
        }
    }

    let mut pages_dict = pages_obj
        .as_dict()
        .cloned()
        .unwrap_or_else(|_| Dictionary::new());
    pages_dict.set("Count", kids.len() as i64);
    pages_dict.set("Kids", kids);
    merged
        .objects
        .insert(pages_id, Object::Dictionary(pages_dict));

    let mut catalog_dict = catalog_obj
        .as_dict()
        .cloned()
        .unwrap_or_else(|_| Dictionary::new());
    catalog_dict.set("Pages", pages_id);
    merged
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));
    merged.trailer.set("Root", catalog_id);
    merged.max_id = max_id;
    merged.renumber_objects();

    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut out_file = File::create(output)?;
    merged.save_to(&mut out_file)?;
    Ok(format!(
        "{} PDF birleştirildi -> {} ({} sayfa)",
        inputs.len(),
        output.display(),
        merged.get_pages().len()
    ))
}

/// PDF'in her sayfasını ayrı dosyaya böler.
pub fn run_pdf_split(input: &Path, output_dir: &Path) -> Result<Vec<PathBuf>> {
    let doc =
        Document::load(input).with_context(|| format!("PDF yüklenemedi: {}", input.display()))?;
    let total_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if total_pages.is_empty() {
        bail!("PDF içinde sayfa bulunamadı.");
    }
    fs::create_dir_all(output_dir)?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sayfa");
    let mut written = Vec::new();

    for &keep in &total_pages {
        let mut single = doc.clone();
        let to_delete: Vec<u32> = total_pages.iter().copied().filter(|&p| p != keep).collect();
        single.delete_pages(&to_delete);
        single.prune_objects();
        let out_path = output_dir.join(format!("{}_page_{:03}.pdf", stem, keep));
        let mut file = File::create(&out_path)?;
        single.save_to(&mut file)?;
        written.push(out_path);
    }
    Ok(written)
}

// =========================================================================
// 5. TREE (.gitignore uyumlu dizin ağacı)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeReport {
    pub root: String,
    pub total_dirs: usize,
    pub total_files: usize,
    pub lines: Vec<String>,
}

/// `.gitignore` kurallarına saygı göstererek dizin ağacını üretir.
pub fn run_tree(
    root: &Path,
    max_depth: Option<usize>,
    show_hidden: bool,
    respect_gitignore: bool,
) -> Result<TreeReport> {
    if !root.exists() {
        bail!("Yol bulunamadı: {}", root.display());
    }
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(!show_hidden)
        .git_ignore(respect_gitignore)
        .git_global(respect_gitignore);
    if let Some(d) = max_depth {
        builder.max_depth(Some(d));
    }

    let mut children: BTreeMap<PathBuf, Vec<(PathBuf, bool)>> = BTreeMap::new();
    let mut total_dirs = 0usize;
    let mut total_files = 0usize;
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for entry in builder.build().flatten() {
        let p = entry.path().to_path_buf();
        if p == root || !seen.insert(p.clone()) {
            continue;
        }
        let is_dir = p.is_dir();
        if is_dir {
            total_dirs += 1;
        } else {
            total_files += 1;
        }
        if let Some(parent) = p.parent() {
            children
                .entry(parent.to_path_buf())
                .or_default()
                .push((p, is_dir));
        }
    }

    for list in children.values_mut() {
        list.sort_by(|a, b| {
            a.0.file_name()
                .unwrap_or_default()
                .cmp(b.0.file_name().unwrap_or_default())
        });
    }

    let root_name = root
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| root.to_string_lossy().to_string());
    let mut lines = vec![root_name];
    render_tree_dir(root, "", &children, &mut lines);

    Ok(TreeReport {
        root: root.to_string_lossy().to_string(),
        total_dirs,
        total_files,
        lines,
    })
}

fn render_tree_dir(
    dir: &Path,
    prefix: &str,
    children: &BTreeMap<PathBuf, Vec<(PathBuf, bool)>>,
    lines: &mut Vec<String>,
) {
    let Some(items) = children.get(dir) else {
        return;
    };
    for (idx, (path, is_dir)) in items.iter().enumerate() {
        let last = idx + 1 == items.len();
        let connector = if last { "└── " } else { "├── " };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let suffix = if *is_dir { "/" } else { "" };
        lines.push(format!("{}{}{}{}", prefix, connector, name, suffix));
        if *is_dir {
            let next_prefix = format!("{}{}", prefix, if last { "    " } else { "│   " });
            render_tree_dir(path, &next_prefix, children, lines);
        }
    }
}

pub fn format_tree_report(r: &TreeReport) -> String {
    format!(
        "{}\n\n{} klasör, {} dosya",
        r.lines.join("\n"),
        r.total_dirs,
        r.total_files
    )
}

// =========================================================================
// 6. BULK-FIND-REPLACE (Dizin genelinde regex ile değiştirme)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaceFileChange {
    pub path: String,
    pub replacements: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkReplaceReport {
    pub root: String,
    pub pattern: String,
    pub applied: bool,
    pub files_matched: usize,
    pub total_replacements: usize,
    pub changes: Vec<ReplaceFileChange>,
}

/// Dizin genelinde metin dosyalarında regex arama-değiştirme yapar.
/// Varsayılan olarak dry-run önizlemesi üretir (`apply = true` ile diske yazar).
pub fn run_bulk_replace(
    root: &Path,
    pattern: &str,
    replacement: &str,
    ext_filter: Option<&str>,
    apply: bool,
    ignore_case: bool,
) -> Result<BulkReplaceReport> {
    if pattern.is_empty() {
        bail!("Aranacak regex kalıbı boş olamaz.");
    }
    let re = regex::RegexBuilder::new(pattern)
        .case_insensitive(ignore_case)
        .build()
        .map_err(|e| anyhow!("Geçersiz regex: {}", e))?;

    let allowed_exts: Option<HashSet<String>> = ext_filter
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().trim_start_matches('.').to_ascii_lowercase())
                .filter(|x| !x.is_empty())
                .collect::<HashSet<_>>()
        })
        .filter(|s| !s.is_empty());

    let mut changes = Vec::new();
    let mut total_replacements = 0usize;

    let walker = WalkBuilder::new(root).hidden(true).git_ignore(true).build();
    for entry in walker.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Some(exts) = &allowed_exts {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !exts.contains(&ext) {
                continue;
            }
        }
        let mut bytes = Vec::new();
        if File::open(p)
            .and_then(|mut f| f.read_to_end(&mut bytes))
            .is_err()
        {
            continue;
        }
        // İkili (binary) dosyaları atla
        if bytes.contains(&0) {
            continue;
        }
        let Ok(content) = String::from_utf8(bytes) else {
            continue;
        };
        let count = re.find_iter(&content).count();
        if count == 0 {
            continue;
        }
        total_replacements += count;
        if apply {
            let updated = re.replace_all(&content, replacement);
            fs::write(p, updated.as_bytes())?;
        }
        changes.push(ReplaceFileChange {
            path: p.to_string_lossy().to_string(),
            replacements: count,
        });
    }

    Ok(BulkReplaceReport {
        root: root.to_string_lossy().to_string(),
        pattern: pattern.to_string(),
        applied: apply,
        files_matched: changes.len(),
        total_replacements,
        changes,
    })
}

pub fn format_bulk_replace_report(r: &BulkReplaceReport) -> String {
    let mode = if r.applied {
        "UYGULANDI"
    } else {
        "ÖNİZLEME (dry-run)"
    };
    let mut out = format!(
        "Toplu Değiştirme [{}]: {} ({} dosya, {} eşleşme)\n",
        mode, r.root, r.files_matched, r.total_replacements
    );
    for c in &r.changes {
        out.push_str(&format!("  {} -> {} değişiklik\n", c.path, c.replacements));
    }
    if r.changes.is_empty() {
        out.push_str("Eşleşme bulunamadı.");
    }
    out.trim_end().to_string()
}

// Yeniden dışa aktarım için Regex kontrol yardımcısı
#[allow(dead_code)]
fn _ensure_regex_used(_r: &Regex) {}
