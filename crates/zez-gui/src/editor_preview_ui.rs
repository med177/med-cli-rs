//! Kod editörü içi zengin dosya önizleme arayüzü:
//! Markdown, HTML, SVG canlı önizleme, Görsel görüntüleyici (yakınlaştırma + EXIF)
//! ve PDF görüntüleyici (sayfalı yerel WinRT render + metin modu).

use crate::editor_view::{CodeEditorView, EditorTab};
use crate::prelude::*;
use std::path::Path;
use zez::{
    extract_pdf_page_text, format_bytes, inspect_pdf_meta, open_path_with_default_app,
    open_url_in_browser, render_pdf_page_png, resolve_preview_relative_path, run_image_info,
    EditorPreviewKind, ImageInfoReport,
};

const MAX_CACHED_PDF_PAGES: usize = 6;
const PDF_BASE_RENDER_WIDTH_PX: f32 = 880.0;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 4.0;
const PDF_MIN_ZOOM: f32 = 0.5;
const PDF_MAX_ZOOM: f32 = 3.0;
const PREVIEW_MIN_ZOOM: f32 = 0.5;
const PREVIEW_MAX_ZOOM: f32 = 2.5;
const WHEEL_ZOOM_FACTOR: f32 = 1.12;
const PDF_ZOOM_DEBOUNCE_MS: u64 = 140;
pub(crate) const PREVIEW_CONTENT_DEBOUNCE_MS: u64 = 120;

/// Sekme başına önbelleklenmiş önizleme verileri (`SVG Arc<Image>`, normalize Markdown/HTML).
#[derive(Default)]
pub(crate) struct PreviewRenderCache {
    pub(crate) revision: u64,
    pub(crate) initialized: bool,
    pub(crate) markdown_normalized: Option<SharedString>,
    pub(crate) html_content: Option<SharedString>,
    pub(crate) svg_image: Option<Arc<gpui_kit::Image>>,
}

impl PreviewRenderCache {
    pub(crate) fn clear(&mut self) {
        self.initialized = false;
        self.markdown_normalized = None;
        self.html_content = None;
        self.svg_image = None;
    }
}

/// Bir sekmenin görünüm modu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditorPreviewMode {
    /// Standart kod düzenleyici (`Editor`).
    #[default]
    Code,
    /// Tam alan zengin önizleme / görsel / PDF görünümü.
    Preview,
    /// Sol tarafta kod, sağ tarafta canlı güncellenen önizleme.
    Split,
}

/// PDF sekmesine özel sayfa, yakınlaştırma ve önbellek durumu.
pub(crate) struct PdfTabState {
    pub(crate) page_count: u32,
    pub(crate) version: String,
    pub(crate) password_protected: bool,
    pub(crate) current_page: u32,
    pub(crate) zoom: f32,
    pub(crate) text_mode: bool,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    /// `page_index -> (render_width_px, RenderImage)`
    pub(crate) page_images: HashMap<u32, (u32, Arc<RenderImage>)>,
    pub(crate) page_texts: HashMap<u32, String>,
    pub(crate) text_loading: bool,
    pub(crate) render_gen: u64,
}

impl Default for PdfTabState {
    fn default() -> Self {
        Self {
            page_count: 0,
            version: "PDF".to_string(),
            password_protected: false,
            current_page: 0,
            zoom: 1.0,
            text_mode: false,
            loading: true,
            error: None,
            page_images: HashMap::new(),
            page_texts: HashMap::new(),
            text_loading: false,
            render_gen: 0,
        }
    }
}

impl PdfTabState {
    pub(crate) fn target_render_width(&self) -> u32 {
        (PDF_BASE_RENDER_WIDTH_PX * self.zoom)
            .round()
            .clamp(380.0, 2400.0) as u32
    }

    fn prune_page_cache(&mut self, keep_around: u32) {
        while self.page_images.len() > MAX_CACHED_PDF_PAGES {
            let farthest = self
                .page_images
                .keys()
                .copied()
                .max_by_key(|p| p.abs_diff(keep_around));
            if let Some(key) = farthest {
                self.page_images.remove(&key);
            } else {
                break;
            }
        }
    }
}

/// PNG baytlarını GPUI'nin beklediği **BGRA** `RenderImage` biçimine çözer.
fn decode_png_to_render_image(png_bytes: &[u8]) -> anyhow::Result<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
        .map_err(|e| anyhow::anyhow!("PDF görseli çözümlenemedi: {}", e))?
        .into_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let frame = image::Frame::new(rgba);
    Ok(Arc::new(RenderImage::new(vec![frame])))
}

/// Markdown veya HTML içindeki görsel URI'lerini yerel göreli yollara göre çözer.
fn resolve_doc_image_source(base_file: &Path, uri: &SharedUri) -> ImageSource {
    let raw = uri.as_ref();
    if let Some(local_path) = resolve_preview_relative_path(base_file, raw) {
        if local_path.is_file() {
            return ImageSource::Resource(Resource::Path(Arc::from(local_path)));
        }
    }
    ImageSource::Resource(Resource::Uri(uri.clone()))
}

fn render_preview_mode_button(
    id: &'static str,
    label: &'static str,
    icon: IconName,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(id)
        .cursor_pointer()
        .when(active, |b| b.primary())
        .when(!active, |b| b.ghost())
        .xsmall()
        .icon(Icon::new(icon).size(px(13.)))
        .label(label)
        .accessibility_label(label)
        .on_click(on_click)
        .into_any_element()
}

impl CodeEditorView {
    /// Arka planda görsel meta verilerini (boyut, format, EXIF) yükler.
    pub(crate) fn start_image_meta_load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let task_path = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { run_image_info(&task_path) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(tab) = view.tabs.iter_mut().find(|t| t.path == path) {
                    if let Ok(info) = res {
                        tab.size = info.size_bytes;
                        tab.image_meta = Some(info);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// PDF meta bilgisini okur ve ilk sayfayı arka planda render eder.
    pub(crate) fn start_pdf_load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let (target_width, render_gen) = {
            let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path) else {
                return;
            };
            let pdf = tab.pdf_state.get_or_insert_with(PdfTabState::default);
            pdf.loading = true;
            pdf.error = None;
            pdf.render_gen = pdf.render_gen.wrapping_add(1);
            (pdf.target_render_width(), pdf.render_gen)
        };

        let task_path = path.clone();
        let task = cx.background_executor().spawn(async move {
            let meta = inspect_pdf_meta(&task_path)?;
            if meta.password_protected {
                return Ok::<_, anyhow::Error>((meta, None));
            }
            if meta.page_count == 0 {
                return Ok((meta, None));
            }
            let rendered = render_pdf_page_png(&task_path, 0, target_width)
                .and_then(|img| decode_png_to_render_image(&img.png_bytes).map(|r| (img.width, r)));
            Ok((meta, Some(rendered)))
        });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                let Some(tab) = view.tabs.iter_mut().find(|t| t.path == path) else {
                    return;
                };
                let Some(pdf) = tab.pdf_state.as_mut() else {
                    return;
                };
                if pdf.render_gen != render_gen {
                    return;
                }
                pdf.loading = false;
                match res {
                    Ok((meta, first_page)) => {
                        tab.size = meta.size_bytes;
                        pdf.page_count = meta.page_count;
                        pdf.version = meta.version;
                        pdf.password_protected = meta.password_protected;
                        if meta.password_protected {
                            pdf.error =
                                Some(crate::locales::tr("preview_pdf_password").to_string());
                        } else if meta.page_count == 0 {
                            pdf.error = Some(crate::locales::tr("preview_pdf_empty").to_string());
                        } else if let Some(page_res) = first_page {
                            match page_res {
                                Ok((w, img)) => {
                                    pdf.page_images.insert(0, (w, img));
                                    pdf.prune_page_cache(0);
                                    pdf.error = None;
                                }
                                Err(err) => {
                                    pdf.error = Some(err.to_string());
                                }
                            }
                        }
                    }
                    Err(err) => {
                        pdf.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Belirtilen PDF sayfasını mevcut yakınlaştırma düzeyinde arka planda render eder.
    pub(crate) fn request_pdf_page_render(
        &mut self,
        path: PathBuf,
        page_idx: u32,
        cx: &mut Context<Self>,
    ) {
        let (target_width, render_gen, needs_render) = {
            let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path) else {
                return;
            };
            let Some(pdf) = tab.pdf_state.as_mut() else {
                return;
            };
            if pdf.password_protected || pdf.page_count == 0 {
                return;
            }
            let target_w = pdf.target_render_width();
            let cached_match = pdf
                .page_images
                .get(&page_idx)
                .is_some_and(|(w, _)| (*w as i32 - target_w as i32).abs() <= 24);
            if cached_match {
                pdf.loading = false;
                pdf.error = None;
                (target_w, pdf.render_gen, false)
            } else {
                pdf.loading = true;
                pdf.error = None;
                pdf.render_gen = pdf.render_gen.wrapping_add(1);
                (target_w, pdf.render_gen, true)
            }
        };

        if !needs_render {
            cx.notify();
            return;
        }

        let task_path = path.clone();
        let task = cx.background_executor().spawn(async move {
            let img = render_pdf_page_png(&task_path, page_idx, target_width)?;
            let render = decode_png_to_render_image(&img.png_bytes)?;
            Ok::<_, anyhow::Error>((img.width, render))
        });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                let Some(tab) = view.tabs.iter_mut().find(|t| t.path == path) else {
                    return;
                };
                let Some(pdf) = tab.pdf_state.as_mut() else {
                    return;
                };
                if pdf.render_gen != render_gen {
                    return;
                }
                pdf.loading = false;
                match res {
                    Ok((w, img)) => {
                        pdf.page_images.insert(page_idx, (w, img));
                        pdf.prune_page_cache(page_idx);
                        pdf.error = None;
                    }
                    Err(err) => {
                        pdf.error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// PDF sayfasının seçilebilir metin içeriğini arka planda çıkarır.
    pub(crate) fn request_pdf_page_text(
        &mut self,
        path: PathBuf,
        page_idx: u32,
        cx: &mut Context<Self>,
    ) {
        let already_cached = self
            .tabs
            .iter()
            .find(|t| t.path == path)
            .and_then(|t| t.pdf_state.as_ref())
            .is_some_and(|p| p.page_texts.contains_key(&page_idx));
        if already_cached {
            return;
        }
        if let Some(pdf) = self
            .tabs
            .iter_mut()
            .find(|t| t.path == path)
            .and_then(|t| t.pdf_state.as_mut())
        {
            pdf.text_loading = true;
        }

        let task_path = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { extract_pdf_page_text(&task_path, page_idx) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                let Some(pdf) = view
                    .tabs
                    .iter_mut()
                    .find(|t| t.path == path)
                    .and_then(|t| t.pdf_state.as_mut())
                else {
                    return;
                };
                pdf.text_loading = false;
                match res {
                    Ok(txt) => {
                        pdf.page_texts.insert(page_idx, txt);
                    }
                    Err(err) => {
                        pdf.page_texts.insert(page_idx, format!("Hata: {}", err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn set_tab_preview_mode(
        &mut self,
        idx: usize,
        mode: EditorPreviewMode,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tabs.get_mut(idx) {
            if tab.preview_kind.is_some_and(|k| k.supports_source_toggle()) {
                tab.preview_mode = mode;
                // Code→Preview/Split geçişinde bekleyen debounce varsa önizlemeyi hemen tazele.
                if mode != EditorPreviewMode::Code && tab.preview_pending {
                    tab.preview_pending = false;
                    tab.preview_debounce_gen = tab.preview_debounce_gen.wrapping_add(1);
                    tab.preview_revision = tab.preview_revision.wrapping_add(1);
                }
                cx.notify();
            }
        }
    }

    pub(crate) fn step_pdf_page(&mut self, idx: usize, delta: i32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let path = tab.path.clone();
        let Some(pdf) = tab.pdf_state.as_mut() else {
            return;
        };
        if pdf.page_count == 0 {
            return;
        }
        let max_idx = pdf.page_count.saturating_sub(1) as i64;
        let next = (pdf.current_page as i64 + delta as i64).clamp(0, max_idx) as u32;
        if next == pdf.current_page {
            return;
        }
        pdf.current_page = next;
        let text_mode = pdf.text_mode;
        if text_mode {
            self.request_pdf_page_text(path, next, cx);
        } else {
            self.request_pdf_page_render(path, next, cx);
        }
        cx.notify();
    }

    pub(crate) fn adjust_pdf_zoom(&mut self, idx: usize, delta: f32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let path = tab.path.clone();
        let Some(pdf) = tab.pdf_state.as_mut() else {
            return;
        };
        let next = if delta == 0.0 {
            1.0
        } else {
            (pdf.zoom + delta).clamp(PDF_MIN_ZOOM, PDF_MAX_ZOOM)
        };
        if (next - pdf.zoom).abs() < 0.001 {
            return;
        }
        pdf.zoom = next;
        let page = pdf.current_page;
        let text_mode = pdf.text_mode;
        if !text_mode {
            self.request_pdf_page_render(path, page, cx);
        }
        cx.notify();
    }

    /// Fare tekerleği (`Ctrl+Scroll`) ile PDF yakınlaştırmasını akıcı şekilde günceller
    /// ve yüksek çözünürlüklü WinRT yeniden render işlemini hafifçe geciktirir (debounce).
    pub(crate) fn step_pdf_zoom_wheel(&mut self, idx: usize, steps: f32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let path = tab.path.clone();
        let Some(pdf) = tab.pdf_state.as_mut() else {
            return;
        };
        let factor = WHEEL_ZOOM_FACTOR.powf(steps);
        let next = (pdf.zoom * factor).clamp(PDF_MIN_ZOOM, PDF_MAX_ZOOM);
        let next = (next * 100.0).round() / 100.0;
        if (next - pdf.zoom).abs() < 0.005 {
            return;
        }
        pdf.zoom = next;
        let page = pdf.current_page;
        let text_mode = pdf.text_mode;
        if !text_mode {
            pdf.render_gen = pdf.render_gen.wrapping_add(1);
            let scheduled_gen = pdf.render_gen;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(PDF_ZOOM_DEBOUNCE_MS))
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let still_latest = view
                        .tabs
                        .iter()
                        .find(|t| t.path == path)
                        .and_then(|t| t.pdf_state.as_ref())
                        .is_some_and(|p| p.render_gen == scheduled_gen && !p.text_mode);
                    if still_latest {
                        view.request_pdf_page_render(path, page, cx);
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(crate) fn adjust_preview_zoom(&mut self, idx: usize, next: f32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let clamped = ((next.clamp(PREVIEW_MIN_ZOOM, PREVIEW_MAX_ZOOM)) * 100.0).round() / 100.0;
        if (clamped - tab.preview_zoom).abs() < 0.005 {
            return;
        }
        tab.preview_zoom = clamped;
        cx.notify();
    }

    pub(crate) fn step_preview_zoom_wheel(
        &mut self,
        idx: usize,
        steps: f32,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.tabs.get(idx).map(|t| t.preview_zoom) else {
            return;
        };
        let next = current * WHEEL_ZOOM_FACTOR.powf(steps);
        self.adjust_preview_zoom(idx, next, cx);
    }

    pub(crate) fn step_image_zoom_wheel(&mut self, idx: usize, steps: f32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let current = tab.image_zoom.unwrap_or(1.0);
        let next = (current * WHEEL_ZOOM_FACTOR.powf(steps)).clamp(MIN_ZOOM, MAX_ZOOM);
        let next = (next * 100.0).round() / 100.0;
        if tab.image_zoom.is_some_and(|c| (c - next).abs() < 0.005) {
            return;
        }
        tab.image_zoom = Some(next);
        cx.notify();
    }

    pub(crate) fn toggle_pdf_text_mode(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        let path = tab.path.clone();
        let Some(pdf) = tab.pdf_state.as_mut() else {
            return;
        };
        pdf.text_mode = !pdf.text_mode;
        let text_mode = pdf.text_mode;
        let page = pdf.current_page;
        if text_mode {
            self.request_pdf_page_text(path, page, cx);
        } else {
            self.request_pdf_page_render(path, page, cx);
        }
        cx.notify();
    }

    pub(crate) fn adjust_image_zoom(
        &mut self,
        idx: usize,
        delta: Option<f32>,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        tab.image_zoom = match delta {
            None => None,
            Some(0.0) => Some(1.0),
            Some(d) => {
                let current = tab.image_zoom.unwrap_or(1.0);
                Some((current + d).clamp(MIN_ZOOM, MAX_ZOOM))
            }
        };
        cx.notify();
    }

    pub(crate) fn open_file_externally(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Err(err) = open_path_with_default_app(&path) {
            self.status_msg = Some((true, err.to_string().into()));
            cx.notify();
        }
    }

    /// Breadcrumb / editör başlık çubuğunun sağ tarafında gösterilen önizleme butonları.
    pub(crate) fn render_preview_toolbar_controls(
        &self,
        idx: usize,
        tab: &EditorTab,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kind = tab.preview_kind?;
        let muted = cx.theme().muted_foreground;
        let path = tab.path.clone();

        match kind {
            EditorPreviewKind::Markdown | EditorPreviewKind::Html | EditorPreviewKind::Svg => {
                let mode = tab.preview_mode;
                let toggle_target = if mode == EditorPreviewMode::Preview {
                    EditorPreviewMode::Code
                } else {
                    EditorPreviewMode::Preview
                };
                let toggle_label = if mode == EditorPreviewMode::Preview {
                    crate::locales::tr("preview_edit")
                } else {
                    crate::locales::tr("preview_open")
                };
                let toggle_icon = if mode == EditorPreviewMode::Preview {
                    IconName::Code
                } else {
                    IconName::Eye
                };
                let split_target = if mode == EditorPreviewMode::Split {
                    EditorPreviewMode::Code
                } else {
                    EditorPreviewMode::Split
                };
                let ext_label = if kind == EditorPreviewKind::Html {
                    crate::locales::tr("preview_open_browser")
                } else {
                    crate::locales::tr("preview_open_external")
                };
                let ext_icon = if kind == EditorPreviewKind::Html {
                    IconName::Globe
                } else {
                    IconName::ExternalLink
                };
                let show_external =
                    matches!(kind, EditorPreviewKind::Html | EditorPreviewKind::Svg);
                let in_preview = mode != EditorPreviewMode::Code;
                let show_doc_zoom_chip = in_preview
                    && matches!(kind, EditorPreviewKind::Markdown | EditorPreviewKind::Html)
                    && (tab.preview_zoom - 1.0).abs() > 0.01;
                let doc_zoom_label = format!("{:.0}%", tab.preview_zoom * 100.0);
                let show_svg_zoom = in_preview && kind == EditorPreviewKind::Svg;
                let svg_zoom_label = match tab.image_zoom {
                    None => crate::locales::tr("preview_fit").to_string(),
                    Some(z) => format!("{:.0}%", z * 100.0),
                };

                Some(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when(show_doc_zoom_chip, |el| {
                            el.child(
                                Button::new("ed-pv-zoom-reset")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label(doc_zoom_label)
                                    .tooltip(crate::locales::tr("preview_zoom_reset"))
                                    .accessibility_label(crate::locales::tr("preview_zoom_reset"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adjust_preview_zoom(idx, 1.0, cx);
                                    })),
                            )
                        })
                        .when(show_svg_zoom, |el| {
                            el.child(
                                Button::new("ed-svg-zoom-out")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Minus).size(px(12.)))
                                    .tooltip(crate::locales::tr("preview_zoom_out"))
                                    .accessibility_label(crate::locales::tr("preview_zoom_out"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adjust_image_zoom(idx, Some(-0.25), cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-svg-zoom-reset")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label(svg_zoom_label)
                                    .tooltip(crate::locales::tr("preview_zoom_reset"))
                                    .accessibility_label(crate::locales::tr("preview_zoom_reset"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adjust_image_zoom(idx, Some(0.0), cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-svg-zoom-in")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Plus).size(px(12.)))
                                    .tooltip(crate::locales::tr("preview_zoom_in"))
                                    .accessibility_label(crate::locales::tr("preview_zoom_in"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adjust_image_zoom(idx, Some(0.25), cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-svg-fit")
                                    .cursor_pointer()
                                    .when(tab.image_zoom.is_none(), |b| b.primary())
                                    .when(tab.image_zoom.is_some(), |b| b.ghost())
                                    .xsmall()
                                    .label(crate::locales::tr("preview_fit"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.adjust_image_zoom(idx, None, cx);
                                    })),
                            )
                        })
                        .child(render_preview_mode_button(
                            "ed-pv-toggle",
                            toggle_label,
                            toggle_icon,
                            mode == EditorPreviewMode::Preview,
                            cx.listener(move |this, _, _, cx| {
                                this.set_tab_preview_mode(idx, toggle_target, cx);
                            }),
                        ))
                        .child(render_preview_mode_button(
                            "ed-pv-split",
                            crate::locales::tr("preview_split"),
                            IconName::Columns2,
                            mode == EditorPreviewMode::Split,
                            cx.listener(move |this, _, _, cx| {
                                this.set_tab_preview_mode(idx, split_target, cx);
                            }),
                        ))
                        .when(show_external, |el| {
                            let ext_path = path.clone();
                            el.child(
                                Button::new("ed-pv-external")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(ext_icon).size(px(13.)))
                                    .tooltip(ext_label)
                                    .accessibility_label(ext_label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_file_externally(ext_path.clone(), cx);
                                    })),
                            )
                        })
                        .into_any_element(),
                )
            }
            EditorPreviewKind::Image => {
                let zoom_label = match tab.image_zoom {
                    None => crate::locales::tr("preview_fit").to_string(),
                    Some(z) => format!("{:.0}%", z * 100.0),
                };
                let has_exif = tab.image_meta.as_ref().is_some_and(|m| !m.exif.is_empty());
                let meta_badge = tab
                    .image_meta
                    .as_ref()
                    .map(|m| format!("{}×{} • {}", m.width, m.height, m.format));
                let ext_path = path.clone();

                Some(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(
                            meta_badge.map(|badge| {
                                div().px_1p5().text_xs().text_color(muted).child(badge)
                            }),
                        )
                        .child(
                            Button::new("ed-img-zoom-out")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Minus).size(px(12.)))
                                .tooltip(crate::locales::tr("preview_zoom_out"))
                                .accessibility_label(crate::locales::tr("preview_zoom_out"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_image_zoom(idx, Some(-0.25), cx);
                                })),
                        )
                        .child(
                            Button::new("ed-img-zoom-reset")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(zoom_label)
                                .tooltip(crate::locales::tr("preview_zoom_reset"))
                                .accessibility_label(crate::locales::tr("preview_zoom_reset"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_image_zoom(idx, Some(0.0), cx);
                                })),
                        )
                        .child(
                            Button::new("ed-img-zoom-in")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Plus).size(px(12.)))
                                .tooltip(crate::locales::tr("preview_zoom_in"))
                                .accessibility_label(crate::locales::tr("preview_zoom_in"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_image_zoom(idx, Some(0.25), cx);
                                })),
                        )
                        .child(
                            Button::new("ed-img-fit")
                                .cursor_pointer()
                                .when(tab.image_zoom.is_none(), |b| b.primary())
                                .when(tab.image_zoom.is_some(), |b| b.ghost())
                                .xsmall()
                                .label(crate::locales::tr("preview_fit"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_image_zoom(idx, None, cx);
                                })),
                        )
                        .when(has_exif, |el| {
                            el.child(
                                Button::new("ed-img-exif")
                                    .cursor_pointer()
                                    .when(tab.image_show_exif, |b| b.outline())
                                    .when(!tab.image_show_exif, |b| b.ghost())
                                    .xsmall()
                                    .label("EXIF")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(t) = this.tabs.get_mut(idx) {
                                            t.image_show_exif = !t.image_show_exif;
                                            cx.notify();
                                        }
                                    })),
                            )
                        })
                        .child(
                            Button::new("ed-img-external")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::ExternalLink).size(px(13.)))
                                .tooltip(crate::locales::tr("preview_open_external"))
                                .accessibility_label(crate::locales::tr("preview_open_external"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_file_externally(ext_path.clone(), cx);
                                })),
                        )
                        .into_any_element(),
                )
            }
            EditorPreviewKind::Pdf => {
                let (cur, total, zoom, text_mode) = tab
                    .pdf_state
                    .as_ref()
                    .map(|p| (p.current_page, p.page_count, p.zoom, p.text_mode))
                    .unwrap_or((0, 0, 1.0, false));
                let can_prev = cur > 0;
                let can_next = total > 0 && cur + 1 < total;
                let page_label = if total > 0 {
                    format!("{} / {}", cur + 1, total)
                } else {
                    "—".to_string()
                };
                let ext_path = path.clone();

                Some(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("ed-pdf-prev")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label("‹")
                                .disabled(!can_prev)
                                .tooltip(crate::locales::tr("preview_prev_page"))
                                .accessibility_label(crate::locales::tr("preview_prev_page"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.step_pdf_page(idx, -1, cx);
                                })),
                        )
                        .child(
                            div()
                                .px_1()
                                .text_xs()
                                .text_color(cx.theme().foreground)
                                .child(page_label),
                        )
                        .child(
                            Button::new("ed-pdf-next")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label("›")
                                .disabled(!can_next)
                                .tooltip(crate::locales::tr("preview_next_page"))
                                .accessibility_label(crate::locales::tr("preview_next_page"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.step_pdf_page(idx, 1, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-pdf-zoom-out")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Minus).size(px(12.)))
                                .tooltip(crate::locales::tr("preview_zoom_out"))
                                .accessibility_label(crate::locales::tr("preview_zoom_out"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_pdf_zoom(idx, -0.25, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-pdf-zoom-reset")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(format!("{:.0}%", zoom * 100.0))
                                .tooltip(crate::locales::tr("preview_zoom_reset"))
                                .accessibility_label(crate::locales::tr("preview_zoom_reset"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_pdf_zoom(idx, 0.0, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-pdf-zoom-in")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Plus).size(px(12.)))
                                .tooltip(crate::locales::tr("preview_zoom_in"))
                                .accessibility_label(crate::locales::tr("preview_zoom_in"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.adjust_pdf_zoom(idx, 0.25, cx);
                                })),
                        )
                        .child(render_preview_mode_button(
                            "ed-pdf-text-toggle",
                            if text_mode {
                                crate::locales::tr("preview_page_view")
                            } else {
                                crate::locales::tr("preview_text_view")
                            },
                            if text_mode {
                                IconName::Image
                            } else {
                                IconName::FileText
                            },
                            text_mode,
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_pdf_text_mode(idx, cx);
                            }),
                        ))
                        .child(
                            Button::new("ed-pdf-external")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::ExternalLink).size(px(13.)))
                                .tooltip(crate::locales::tr("preview_open_external"))
                                .accessibility_label(crate::locales::tr("preview_open_external"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_file_externally(ext_path.clone(), cx);
                                })),
                        )
                        .into_any_element(),
                )
            }
        }
    }

    /// Seçili sekmenin zengin önizleme panelini (`Markdown`, `HTML`, `SVG`, `Image`, `PDF`) oluşturur.
    pub(crate) fn render_preview_pane(
        &self,
        idx: usize,
        tab: &EditorTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match tab.preview_kind {
            Some(EditorPreviewKind::Markdown) => self.render_markdown_preview(idx, tab, cx),
            Some(EditorPreviewKind::Html) => self.render_html_preview(idx, tab, cx),
            Some(EditorPreviewKind::Svg) => self.render_svg_preview(tab, cx),
            Some(EditorPreviewKind::Image) => self.render_image_viewer(tab, cx),
            Some(EditorPreviewKind::Pdf) => self.render_pdf_viewer(idx, tab, cx),
            None => div().into_any_element(),
        }
    }

    fn render_markdown_preview(
        &self,
        idx: usize,
        tab: &EditorTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let normalized = {
            let mut cache = tab.preview_cache.borrow_mut();
            if !cache.initialized || cache.revision != tab.preview_revision {
                cache.revision = tab.preview_revision;
                cache.initialized = true;
                cache.markdown_normalized = None;
                cache.html_content = None;
                cache.svg_image = None;
            }
            cache
                .markdown_normalized
                .get_or_insert_with(|| {
                    let raw = tab.state.read(cx).value();
                    SharedString::from(normalize_markdown_display(raw.as_ref()))
                })
                .clone()
        };
        let bg = cx.theme().background;
        let base_path = tab.path.clone();
        let img_base = base_path.clone();
        let link_base = base_path.clone();
        let ed_entity = cx.entity().clone();

        let body = TextView::markdown(
            SharedString::from(format!("ed-md-preview-{}", idx)),
            normalized,
        )
        .selectable(true)
        .scrollable(false)
        .image_source(move |uri| resolve_doc_image_source(&img_base, uri))
        .on_link_click(move |url, _, window, cx| {
            let url_str = url.as_ref();
            if url_str.starts_with("http://") || url_str.starts_with("https://") {
                let _ = open_url_in_browser(url_str);
            } else if let Some(target) = resolve_preview_relative_path(&link_base, url_str) {
                if target.is_file() {
                    ed_entity.update(cx, |view, cx| {
                        view.open_file_in_tab(target, window, cx);
                    });
                }
            }
        });

        let scroll_handle = &tab.preview_scroll_handle;
        let scaled_font = px((14.0 * tab.preview_zoom).clamp(8.0, 40.0));
        let content_max_w = px((960.0 * tab.preview_zoom.max(1.0)).min(1920.0));

        div()
            .id(SharedString::from(format!("ed-md-scroll-{}", idx)))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .bg(bg)
            .overflow_y_scroll()
            .track_scroll(scroll_handle)
            .scrollbar(
                scroll_handle,
                gpui_kit::component::scroll::ScrollbarAxis::Vertical,
            )
            .child(
                div()
                    .w_full()
                    .max_w(content_max_w)
                    .mx_auto()
                    .px_6()
                    .py_5()
                    .text_size(scaled_font)
                    .child(body),
            )
            .into_any_element()
    }

    fn render_html_preview(
        &self,
        idx: usize,
        tab: &EditorTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = {
            let mut cache = tab.preview_cache.borrow_mut();
            if !cache.initialized || cache.revision != tab.preview_revision {
                cache.revision = tab.preview_revision;
                cache.initialized = true;
                cache.markdown_normalized = None;
                cache.html_content = None;
                cache.svg_image = None;
            }
            cache
                .html_content
                .get_or_insert_with(|| tab.state.read(cx).value())
                .clone()
        };
        let bg = cx.theme().background;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let muted_bg = cx.theme().secondary;
        let base_path = tab.path.clone();
        let img_base = base_path.clone();
        let link_base = base_path.clone();
        let ext_path = base_path.clone();
        let ed_entity = cx.entity().clone();

        let body = TextView::html(
            SharedString::from(format!("ed-html-preview-{}", idx)),
            content,
        )
        .selectable(true)
        .scrollable(false)
        .image_source(move |uri| resolve_doc_image_source(&img_base, uri))
        .on_link_click(move |url, _, window, cx| {
            let url_str = url.as_ref();
            if url_str.starts_with("http://") || url_str.starts_with("https://") {
                let _ = open_url_in_browser(url_str);
            } else if let Some(target) = resolve_preview_relative_path(&link_base, url_str) {
                if target.is_file() {
                    ed_entity.update(cx, |view, cx| {
                        view.open_file_in_tab(target, window, cx);
                    });
                }
            }
        });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .bg(bg)
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .bg(muted_bg)
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(crate::locales::tr("preview_html_note")),
                    )
                    .child(
                        Button::new("ed-html-note-browser")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Globe).size(px(12.)))
                            .label(crate::locales::tr("preview_open_browser"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_file_externally(ext_path.clone(), cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("ed-html-scroll-{}", idx)))
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&tab.preview_scroll_handle)
                    .scrollbar(
                        &tab.preview_scroll_handle,
                        gpui_kit::component::scroll::ScrollbarAxis::Vertical,
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px((1024.0 * tab.preview_zoom.max(1.0)).min(2048.0)))
                            .mx_auto()
                            .px_6()
                            .py_5()
                            .text_size(px((14.0 * tab.preview_zoom).clamp(8.0, 40.0)))
                            .child(body),
                    ),
            )
            .into_any_element()
    }

    fn render_svg_preview(&self, tab: &EditorTab, cx: &Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let canvas_bg = if self.dark_mode {
            rgb(0x1f2228)
        } else {
            rgb(0xf0f2f5)
        };
        let svg_image = {
            let mut cache = tab.preview_cache.borrow_mut();
            if !cache.initialized || cache.revision != tab.preview_revision {
                cache.revision = tab.preview_revision;
                cache.initialized = true;
                cache.markdown_normalized = None;
                cache.html_content = None;
                cache.svg_image = None;
            }
            cache
                .svg_image
                .get_or_insert_with(|| {
                    let raw = tab.state.read(cx).value();
                    Arc::new(gpui_kit::Image::from_bytes(
                        gpui_kit::ImageFormat::Svg,
                        raw.as_bytes().to_vec(),
                    ))
                })
                .clone()
        };
        let svg_source = ImageSource::Image(svg_image);

        if let Some(scale) = tab.image_zoom {
            let w = (760.0 * scale).clamp(64.0, 4000.0);
            let h = (560.0 * scale).clamp(64.0, 3000.0);
            return div()
                .id("ed-svg-zoom-scroll")
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .bg(canvas_bg)
                .overflow_scroll()
                .track_scroll(&tab.preview_scroll_handle)
                .scrollbar(
                    &tab.preview_scroll_handle,
                    gpui_kit::component::scroll::ScrollbarAxis::Both,
                )
                .child(
                    div()
                        .min_w_full()
                        .min_h_full()
                        .p_6()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .p_6()
                                .rounded_md()
                                .border_1()
                                .border_color(border)
                                .bg(rgb(0xffffff))
                                .shadow_md()
                                .child(
                                    img(svg_source)
                                        .w(px(w))
                                        .h(px(h))
                                        .object_fit(ObjectFit::Contain),
                                ),
                        ),
                )
                .into_any_element();
        }

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .bg(canvas_bg)
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .overflow_hidden()
            .child(
                div()
                    .p_6()
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .bg(rgb(0xffffff))
                    .shadow_md()
                    .max_w_full()
                    .max_h_full()
                    .overflow_hidden()
                    .child(
                        img(svg_source)
                            .max_w(px(760.))
                            .max_h(px(560.))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            .into_any_element()
    }

    fn render_image_viewer(&self, tab: &EditorTab, cx: &Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let canvas_bg = if self.dark_mode {
            rgb(0x1b1d22)
        } else {
            rgb(0xebedf2)
        };
        let card_bg = if self.dark_mode {
            rgb(0x23262d)
        } else {
            rgb(0xffffff)
        };

        let img_el: AnyElement = match (tab.image_zoom, tab.image_meta.as_ref()) {
            (Some(scale), Some(meta)) => {
                let w = (meta.width as f32 * scale).max(16.0);
                let h = (meta.height as f32 * scale).max(16.0);
                div()
                    .id("ed-img-zoom-scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&tab.preview_scroll_handle)
                    .scrollbar(
                        &tab.preview_scroll_handle,
                        gpui_kit::component::scroll::ScrollbarAxis::Both,
                    )
                    .child(
                        div()
                            .min_w_full()
                            .min_h_full()
                            .p_6()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(border)
                                    .bg(card_bg)
                                    .shadow_md()
                                    .overflow_hidden()
                                    .child(
                                        img(tab.path.clone())
                                            .w(px(w))
                                            .h(px(h))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
            _ => div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .p_6()
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(
                    img(tab.path.clone())
                        .max_w_full()
                        .max_h_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
        };

        let exif_panel = if tab.image_show_exif {
            tab.image_meta
                .as_ref()
                .filter(|m| !m.exif.is_empty())
                .map(|meta: &ImageInfoReport| {
                    div()
                        .flex_none()
                        .w(px(280.))
                        .h_full()
                        .border_l_1()
                        .border_color(border)
                        .bg(cx.theme().sidebar)
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex_none()
                                .px_3()
                                .py_2()
                                .border_b_1()
                                .border_color(border)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(format!("EXIF ({})", meta.exif.len())),
                        )
                        .child(
                            div()
                                .id("ed-img-exif-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .px_3()
                                .py_2()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .children(meta.exif.iter().map(|(k, v)| {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .pb_1()
                                        .border_b_1()
                                        .border_color(border.opacity(0.4))
                                        .child(div().text_xs().text_color(muted).child(k.clone()))
                                        .child(div().text_xs().text_color(fg).child(v.clone()))
                                })),
                        )
                })
        } else {
            None
        };

        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .bg(canvas_bg)
            .overflow_hidden()
            .child(img_el)
            .children(exif_panel)
            .into_any_element()
    }

    fn render_pdf_viewer(&self, idx: usize, tab: &EditorTab, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let canvas_bg = if self.dark_mode {
            rgb(0x1b1d22)
        } else {
            rgb(0xe8eaef)
        };
        let Some(pdf) = tab.pdf_state.as_ref() else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(canvas_bg)
                .text_sm()
                .text_color(muted)
                .child(crate::locales::tr("preview_loading"))
                .into_any_element();
        };

        if pdf.text_mode {
            let page_text = pdf.page_texts.get(&pdf.current_page).cloned();
            let content_el: AnyElement = if pdf.text_loading && page_text.is_none() {
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(crate::locales::tr("preview_loading"))
                    .into_any_element()
            } else {
                let text = page_text.unwrap_or_default();
                if text.trim().is_empty() {
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(crate::locales::tr("preview_pdf_no_text"))
                        .into_any_element()
                } else {
                    TextView::markdown(
                        SharedString::from(format!("ed-pdf-text-{}-{}", idx, pdf.current_page)),
                        text,
                    )
                    .selectable(true)
                    .scrollable(false)
                    .into_any_element()
                }
            };

            return div()
                .id(SharedString::from(format!("ed-pdf-text-scroll-{}", idx)))
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .bg(cx.theme().background)
                .overflow_y_scroll()
                .track_scroll(&tab.preview_scroll_handle)
                .scrollbar(
                    &tab.preview_scroll_handle,
                    gpui_kit::component::scroll::ScrollbarAxis::Vertical,
                )
                .child(
                    div()
                        .w_full()
                        .max_w(px((900.0 * pdf.zoom.max(1.0)).min(1920.0)))
                        .mx_auto()
                        .px_6()
                        .py_5()
                        .text_size(px((14.0 * pdf.zoom).clamp(8.0, 42.0)))
                        .child(content_el),
                )
                .into_any_element();
        }

        if let Some(err) = &pdf.error {
            let ext_path = tab.path.clone();
            return div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .bg(canvas_bg)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_6()
                .child(
                    Icon::new(IconName::FileText)
                        .size(px(36.))
                        .text_color(muted),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(crate::locales::tr("preview_pdf_render_error")),
                )
                .child(
                    div()
                        .max_w(px(520.))
                        .text_xs()
                        .text_color(muted)
                        .child(err.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("ed-pdf-err-text")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("preview_text_view"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_pdf_text_mode(idx, cx);
                                })),
                        )
                        .child(
                            Button::new("ed-pdf-err-open")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .icon(Icon::new(IconName::ExternalLink).size(px(14.)))
                                .label(crate::locales::tr("preview_open_external"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_file_externally(ext_path.clone(), cx);
                                })),
                        ),
                )
                .into_any_element();
        }

        let current_img = pdf
            .page_images
            .get(&pdf.current_page)
            .map(|(_, im)| im.clone());
        let display_width = (PDF_BASE_RENDER_WIDTH_PX * pdf.zoom).clamp(360.0, 2800.0);

        let page_area: AnyElement = if let Some(render_img) = current_img {
            div()
                .relative()
                .rounded_sm()
                .border_1()
                .border_color(border)
                .bg(rgb(0xffffff))
                .shadow_lg()
                .overflow_hidden()
                .child(
                    img(ImageSource::Render(render_img))
                        .w(px(display_width))
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element()
        } else {
            div()
                .w(px(display_width.min(640.0)))
                .h(px(360.))
                .rounded_sm()
                .border_1()
                .border_color(border)
                .bg(cx.theme().background)
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(muted)
                .child(crate::locales::tr("preview_loading"))
                .into_any_element()
        };

        let meta_footer = if pdf.page_count > 0 {
            format!(
                "{} • {} {} / {} • {}",
                pdf.version,
                crate::locales::tr("preview_page"),
                pdf.current_page + 1,
                pdf.page_count,
                format_bytes(tab.size)
            )
        } else {
            format_bytes(tab.size)
        };

        div()
            .id(SharedString::from(format!("ed-pdf-scroll-{}", idx)))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .bg(canvas_bg)
            .overflow_scroll()
            .track_scroll(&tab.preview_scroll_handle)
            .scrollbar(
                &tab.preview_scroll_handle,
                gpui_kit::component::scroll::ScrollbarAxis::Both,
            )
            .child(
                div()
                    .min_w_full()
                    .min_h_full()
                    .p_6()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(page_area)
                    .child(div().text_xs().text_color(muted).child(meta_footer)),
            )
            .into_any_element()
    }
}
