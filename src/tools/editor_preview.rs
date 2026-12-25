//! Kod editörü zengin dosya önizleme yardımcıları (Markdown, HTML, SVG, Görsel ve PDF).
//!
//! PDF sayfa görselleştirme Windows'ta yerleşik WinRT `Windows.Data.Pdf` API'si ile yapılır;
//! ek harici ikili veya DLL gerektirmez. Metin çıkarma ve meta veriler `lopdf` ile tüm
//! platformlarda çalışır.

use anyhow::{bail, Context, Result};
use lopdf::Document;
use std::fs;
use std::path::{Path, PathBuf};

/// Editör içinde özel önizleme / görüntüleme desteği olan dosya türleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPreviewKind {
    Markdown,
    Html,
    Svg,
    Image,
    Pdf,
}

impl EditorPreviewKind {
    /// Bu türün metin editörü olmadan doğrudan görsel/belge görüntüleyici olarak açılıp
    /// açılmayacağını döndürür.
    pub fn is_binary_viewer(self) -> bool {
        matches!(self, Self::Image | Self::Pdf)
    }

    /// Bu türün metin kaynak kodu + önizleme geçişini destekleyip desteklemediğini döndürür.
    pub fn supports_source_toggle(self) -> bool {
        matches!(self, Self::Markdown | Self::Html | Self::Svg)
    }

    /// Kısa kullanıcı arayüzü etiketi.
    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Html => "HTML",
            Self::Svg => "SVG",
            Self::Image => "Görsel",
            Self::Pdf => "PDF",
        }
    }
}

/// Dosya uzantısına göre editör içi önizleme türünü belirler.
pub fn detect_editor_preview_kind(path: &Path) -> Option<EditorPreviewKind> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    match ext.as_str() {
        "md" | "markdown" | "mdx" | "mkd" | "mdown" => Some(EditorPreviewKind::Markdown),
        "html" | "htm" | "xhtml" => Some(EditorPreviewKind::Html),
        "svg" => Some(EditorPreviewKind::Svg),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "avif"
        | "qoi" => Some(EditorPreviewKind::Image),
        "pdf" => Some(EditorPreviewKind::Pdf),
        _ => None,
    }
}

/// PDF belgesi meta özeti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfDocumentMeta {
    pub page_count: u32,
    pub version: String,
    pub size_bytes: u64,
    pub password_protected: bool,
}

/// Render edilmiş tek bir PDF sayfasının PNG verisi.
#[derive(Debug, Clone)]
pub struct PdfPageImage {
    pub page_index: u32,
    pub width: u32,
    pub height: u32,
    pub png_bytes: Vec<u8>,
}

/// PDF dosyasının sayfa sayısını, sürümünü ve boyutunu okur.
pub fn inspect_pdf_meta(path: &Path) -> Result<PdfDocumentMeta> {
    if !path.is_file() {
        bail!("PDF dosyası bulunamadı: {}", path.display());
    }
    let size_bytes = fs::metadata(path)
        .with_context(|| format!("PDF dosya bilgisi okunamadı: {}", path.display()))?
        .len();

    let lopdf_meta = Document::load(path).ok().map(|doc| {
        let pages = doc.get_pages().len() as u32;
        (pages, doc.version)
    });

    #[cfg(target_os = "windows")]
    {
        if let Ok((win_pages, password_protected)) = winrt_pdf_page_count(path) {
            let version = lopdf_meta
                .as_ref()
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| "PDF".to_string());
            let page_count = if win_pages > 0 {
                win_pages
            } else {
                lopdf_meta.as_ref().map(|(p, _)| *p).unwrap_or(0)
            };
            return Ok(PdfDocumentMeta {
                page_count,
                version,
                size_bytes,
                password_protected,
            });
        }
    }

    if let Some((page_count, version)) = lopdf_meta {
        return Ok(PdfDocumentMeta {
            page_count,
            version,
            size_bytes,
            password_protected: false,
        });
    }

    bail!("PDF dosyası açılamadı veya bozuk: {}", path.display())
}

/// `lopdf` kullanarak bir PDF sayfasının metin içeriğini çıkarır (`page_index`: 0 tabanlı).
pub fn extract_pdf_page_text(path: &Path, page_index: u32) -> Result<String> {
    let doc =
        Document::load(path).with_context(|| format!("PDF yüklenemedi: {}", path.display()))?;
    let page_num = page_index.saturating_add(1);
    let pages = doc.get_pages();
    if !pages.contains_key(&page_num) {
        bail!("PDF sayfası bulunamadı: {}", page_num);
    }
    let text = doc
        .extract_text(&[page_num])
        .map_err(|e| anyhow::anyhow!("PDF metin çıkarma hatası: {}", e))?;
    Ok(text.trim().to_string())
}

/// Belirtilen PDF sayfasını PNG baytlarına dönüştürür (`page_index`: 0 tabanlı).
pub fn render_pdf_page_png(
    path: &Path,
    page_index: u32,
    target_width_px: u32,
) -> Result<PdfPageImage> {
    if !path.is_file() {
        bail!("PDF dosyası bulunamadı: {}", path.display());
    }
    let width = target_width_px.clamp(320, 2600);

    #[cfg(target_os = "windows")]
    {
        winrt_render_pdf_page_png(path, page_index, width)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (page_index, width);
        bail!(
            "PDF sayfa görseli oluşturma şu anda Windows'ta yerel WinRT ile destekleniyor; metin görünümünü kullanabilirsiniz."
        )
    }
}

/// Markdown / HTML içindeki göreli kaynak yollarını (görsel veya bağlantı) açık dosyanın
/// klasörüne göre çözer. `http://`, `https://`, `data:` ve `mailto:` gibi şemalarda `None` döner.
pub fn resolve_preview_relative_path(base_file: &Path, raw_uri: &str) -> Option<PathBuf> {
    let trimmed = raw_uri.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:")
        || lower.starts_with("mailto:")
        || lower.starts_with("javascript:")
    {
        return None;
    }

    // Sorgu veya anchor kısmını ayır.
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);
    let decoded = percent_decode_simple(without_query);

    let candidate = if let Some(rest) = decoded
        .strip_prefix("file:///")
        .or_else(|| decoded.strip_prefix("file://"))
    {
        PathBuf::from(rest)
    } else {
        let p = Path::new(&decoded);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            let parent = base_file.parent()?;
            parent.join(p)
        }
    };

    if candidate.exists() {
        Some(crate::tools::resolve_absolute_path(&candidate))
    } else {
        Some(candidate)
    }
}

fn percent_decode_simple(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Dosyayı işletim sisteminin varsayılan uygulamasıyla (tarayıcı, PDF okuyucu, fotoğraf görüntüleyici) açar.
pub fn open_path_with_default_app(path: &Path) -> Result<()> {
    let abs = crate::tools::resolve_absolute_path(path);
    if !abs.exists() {
        bail!("Dosya bulunamadı: {}", abs.display());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(&abs)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .with_context(|| {
                format!("Dosya varsayılan uygulamayla açılamadı: {}", abs.display())
            })?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&abs)
            .spawn()
            .with_context(|| format!("Dosya açılamadı: {}", abs.display()))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&abs)
            .spawn()
            .with_context(|| format!("Dosya açılamadı: {}", abs.display()))?;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn normalize_winrt_path(path: &Path) -> String {
    let abs = crate::tools::resolve_absolute_path(path);
    let s = abs.to_string_lossy();
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.replace('/', "\\")
}

#[cfg(target_os = "windows")]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(target_os = "windows")]
impl ComGuard {
    fn init_mta() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // S_OK veya S_FALSE başarılıysa çıkışta CoUninitialize çağır; RPC_E_CHANGED_MODE'da çağırma.
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

#[cfg(target_os = "windows")]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn winrt_load_pdf_document(path: &Path) -> Result<windows::Data::Pdf::PdfDocument> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;

    let path_str = normalize_winrt_path(path);
    let hpath = HSTRING::from(path_str.as_str());
    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| anyhow::anyhow!("PDF dosyasına erişilemedi: {}", e))?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF dosyası açılamadı: {}", e))?;
    let doc = PdfDocument::LoadFromFileAsync(&file)
        .map_err(|e| anyhow::anyhow!("PDF belgesi yüklenemedi: {}", e))?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF belgesi çözümlenemedi: {}", e))?;
    Ok(doc)
}

#[cfg(target_os = "windows")]
fn winrt_pdf_page_count(path: &Path) -> Result<(u32, bool)> {
    let _com = ComGuard::init_mta();
    let doc = winrt_load_pdf_document(path)?;
    let count = doc
        .PageCount()
        .map_err(|e| anyhow::anyhow!("PDF sayfa sayısı okunamadı: {}", e))?;
    let pw = doc.IsPasswordProtected().unwrap_or(false);
    Ok((count, pw))
}

#[cfg(target_os = "windows")]
fn winrt_render_pdf_page_png(
    path: &Path,
    page_index: u32,
    target_width_px: u32,
) -> Result<PdfPageImage> {
    use windows::Data::Pdf::PdfPageRenderOptions;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    use windows::UI::Color;

    let _com = ComGuard::init_mta();
    let doc = winrt_load_pdf_document(path)?;
    let page_count = doc
        .PageCount()
        .map_err(|e| anyhow::anyhow!("PDF sayfa sayısı okunamadı: {}", e))?;
    if page_index >= page_count {
        bail!(
            "PDF sayfa indeksi aralık dışında ({} / {})",
            page_index + 1,
            page_count
        );
    }

    let page = doc
        .GetPage(page_index)
        .map_err(|e| anyhow::anyhow!("PDF sayfası alınamadı: {}", e))?;
    let page_size = page
        .Size()
        .map_err(|e| anyhow::anyhow!("PDF sayfa boyutu okunamadı: {}", e))?;
    let aspect = if page_size.Width > 0.0 {
        (page_size.Height / page_size.Width).clamp(0.1, 10.0)
    } else {
        1.414
    };
    let dest_width = target_width_px.max(320);
    let dest_height = ((dest_width as f32 * aspect).round() as u32).clamp(100, 4200);

    let options = PdfPageRenderOptions::new()
        .map_err(|e| anyhow::anyhow!("PDF render seçenekleri oluşturulamadı: {}", e))?;
    let _ = options.SetDestinationWidth(dest_width);
    let _ = options.SetDestinationHeight(dest_height);
    let _ = options.SetBackgroundColor(Color {
        A: 255,
        R: 255,
        G: 255,
        B: 255,
    });

    let stream = InMemoryRandomAccessStream::new()
        .map_err(|e| anyhow::anyhow!("Bellek akışı oluşturulamadı: {}", e))?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)
        .map_err(|e| anyhow::anyhow!("PDF sayfası oluşturulamadı: {}", e))?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF sayfa render hatası: {}", e))?;

    let stream_size = stream
        .Size()
        .map_err(|e| anyhow::anyhow!("PDF akış boyutu okunamadı: {}", e))?;
    if stream_size == 0 || stream_size > u32::MAX as u64 {
        bail!("PDF sayfa çıktısı geçersiz boyutta ({} bayt)", stream_size);
    }
    let input = stream
        .GetInputStreamAt(0)
        .map_err(|e| anyhow::anyhow!("PDF akışı okunamadı: {}", e))?;
    let reader = DataReader::CreateDataReader(&input)
        .map_err(|e| anyhow::anyhow!("DataReader oluşturulamadı: {}", e))?;
    reader
        .LoadAsync(stream_size as u32)
        .map_err(|e| anyhow::anyhow!("PDF görsel verisi yüklenemedi: {}", e))?
        .join()
        .map_err(|e| anyhow::anyhow!("PDF görsel verisi okunamadı: {}", e))?;

    let mut png_bytes = vec![0u8; stream_size as usize];
    reader
        .ReadBytes(&mut png_bytes)
        .map_err(|e| anyhow::anyhow!("PDF görsel baytları kopyalanamadı: {}", e))?;

    let _ = reader.Close();
    let _ = stream.Close();
    let _ = page.Close();

    Ok(PdfPageImage {
        page_index,
        width: dest_width,
        height: dest_height,
        png_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_preview_kinds_by_extension() {
        assert_eq!(
            detect_editor_preview_kind(Path::new("README.MD")),
            Some(EditorPreviewKind::Markdown)
        );
        assert_eq!(
            detect_editor_preview_kind(Path::new("index.html")),
            Some(EditorPreviewKind::Html)
        );
        assert_eq!(
            detect_editor_preview_kind(Path::new("logo.svg")),
            Some(EditorPreviewKind::Svg)
        );
        assert_eq!(
            detect_editor_preview_kind(Path::new("photo.webp")),
            Some(EditorPreviewKind::Image)
        );
        assert_eq!(
            detect_editor_preview_kind(Path::new("report.pdf")),
            Some(EditorPreviewKind::Pdf)
        );
        assert_eq!(detect_editor_preview_kind(Path::new("main.rs")), None);
    }

    #[test]
    fn classifies_binary_and_source_toggle_kinds() {
        assert!(EditorPreviewKind::Image.is_binary_viewer());
        assert!(EditorPreviewKind::Pdf.is_binary_viewer());
        assert!(!EditorPreviewKind::Markdown.is_binary_viewer());
        assert!(EditorPreviewKind::Markdown.supports_source_toggle());
        assert!(EditorPreviewKind::Html.supports_source_toggle());
        assert!(EditorPreviewKind::Svg.supports_source_toggle());
        assert!(!EditorPreviewKind::Pdf.supports_source_toggle());
    }

    #[test]
    fn resolves_relative_preview_paths_and_ignores_remote_uris() {
        let base = Path::new("/tmp/docs/readme.md");
        assert!(resolve_preview_relative_path(base, "https://example.com/a.png").is_none());
        assert!(resolve_preview_relative_path(base, "data:image/png;base64,abc").is_none());
        assert!(resolve_preview_relative_path(base, "#section").is_none());
        assert_eq!(
            resolve_preview_relative_path(base, "./img/my%20pic.png"),
            Some(PathBuf::from("/tmp/docs").join("./img/my pic.png"))
        );
    }

    #[test]
    fn pdf_meta_text_and_windows_render_work_end_to_end() {
        use lopdf::content::{Content, Operation};
        use lopdf::{dictionary, Object, Stream};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! {
                "F1" => font_id,
            },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 24.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal("Merhaba PDF Test")]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("sample.pdf");
        doc.save(&pdf_path).unwrap();

        let meta = inspect_pdf_meta(&pdf_path).unwrap();
        assert_eq!(meta.page_count, 1);
        assert!(!meta.password_protected);

        let text = extract_pdf_page_text(&pdf_path, 0).unwrap();
        assert!(text.contains("Merhaba PDF Test"), "Çıkan metin: {text:?}");

        #[cfg(target_os = "windows")]
        {
            let img = render_pdf_page_png(&pdf_path, 0, 600).unwrap();
            assert_eq!(img.page_index, 0);
            assert!(img.width >= 320);
            assert!(img.height >= 320);
            assert!(img.png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        }
    }
}
