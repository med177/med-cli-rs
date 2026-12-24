use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        Disableable as _,
    },
    *,
};
use zez::{
    run_clean_scan, run_clip_read, run_clip_write, run_env_check, run_eol, run_join_files, run_loc,
    run_ps, run_split_file, EolMode,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_env_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field("pick-env-file", ".env Dosyası", &self.env_file, false, cx))
            .child(self.path_field(
                "pick-env-example",
                ".env.example Dosyası (opsiyonel)",
                &self.env_example,
                false,
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-env")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Kontrol Et"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let file = this.env_file.read(cx).value().trim().to_string();
                            let ex = this.env_example.read(cx).value().trim().to_string();
                            let ex_opt = if ex.is_empty() {
                                None
                            } else {
                                Some(ex.as_str())
                            };
                            match run_env_check(&file, ex_opt) {
                                Ok(out) => this.set_output(false, "Tamamlandı", out, window, cx),
                                Err(err) => this.set_output(
                                    true,
                                    ".env Hatası",
                                    err.to_string(),
                                    window,
                                    cx,
                                ),
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_eol_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field("pick-eol-file", "Dosya Yolu", &self.eol_file, false, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("eol-detect")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("Tespit Et"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let p = this.eol_file.read(cx).value().trim().to_string();
                                match run_eol(&p, EolMode::Detect) {
                                    Ok(out) => this.set_output(false, "Tespit", out, window, cx),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("eol-lf")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("LF Yap (Unix)"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let p = this.eol_file.read(cx).value().trim().to_string();
                                match run_eol(&p, EolMode::Lf) {
                                    Ok(out) => {
                                        this.set_output(false, "Dönüştürüldü", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("eol-crlf")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("CRLF Yap (Windows)"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let p = this.eol_file.read(cx).value().trim().to_string();
                                match run_eol(&p, EolMode::Crlf) {
                                    Ok(out) => {
                                        this.set_output(false, "Dönüştürüldü", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
            )
    }

    pub(crate) fn render_loc_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field("pick-loc-dir", "Proje Dizini", &self.loc_dir, true, cx))
            .child(
                div().pt_1().child(
                    Button::new("run-loc")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Sayılıyor..."
                        } else {
                            "Satırları Say"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let dir = this.loc_dir.read(cx).value().trim().to_string();
                            this.run_blocking_task(
                                "Sayılıyor...",
                                "Tamamlandı",
                                "Sayım Hatası",
                                move || run_loc(&dir),
                                window,
                                cx,
                            );
                        })),
                ),
            )
    }

    pub(crate) fn render_split_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field(
                "pick-split-src",
                "Kaynak Dosya (bölme için dosya, birleştirme için .part001)",
                &self.split_source,
                false,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(200.)).child(self.form_field(
                        "Hedef (bölmede klasör, birleştirmede dosya)",
                        Input::new(&self.split_dest),
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "Parça (KB)",
                        Input::new(&self.split_chunk_kb),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("split-run")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui("Böl (Split)"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let src = this.split_source.read(cx).value().trim().to_string();
                                let dst = this.split_dest.read(cx).value().trim().to_string();
                                let kb = this
                                    .split_chunk_kb
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse()
                                    .unwrap_or(1024);
                                this.run_blocking_task(
                                    "Bölünüyor...",
                                    "Tamamlandı",
                                    "Bölme Hatası",
                                    move || run_split_file(&src, kb, &dst),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("join-run")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .outline()
                            .label(self.tr_ui("Birleştir (Join)"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let src = this.split_source.read(cx).value().trim().to_string();
                                let dst = this.split_dest.read(cx).value().trim().to_string();
                                this.run_blocking_task(
                                    "Birleştiriliyor...",
                                    "Tamamlandı",
                                    "Birleştirme Hatası",
                                    move || run_join_files(&src, &dst),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    pub(crate) fn render_ps_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                        "Süreç Adı Filtresi (opsiyonel)",
                        Input::new(&self.ps_filter),
                        cx,
                    )))
                    .child(div().w(px(130.)).child(self.form_field(
                        "Limit",
                        Input::new(&self.ps_limit),
                        cx,
                    ))),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-ps")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui("Süreçleri Listele"))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let filter = this.ps_filter.read(cx).value().trim().to_string();
                            let limit = this.ps_limit.read(cx).value().trim().parse().unwrap_or(30);
                            this.run_blocking_task(
                                "Listeleniyor...",
                                "Tamamlandı",
                                "Hata",
                                move || {
                                    let f = if filter.is_empty() {
                                        None
                                    } else {
                                        Some(filter.as_str())
                                    };
                                    Ok(run_ps(f, limit))
                                },
                                window,
                                cx,
                            );
                        })),
                ),
            )
    }

    pub(crate) fn render_clean_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field("pick-clean-dir", "Kök Dizin", &self.clean_dir, true, cx))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("clean-scan")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui("Tara (Dry-Run)"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let dir = this.clean_dir.read(cx).value().trim().to_string();
                                this.run_blocking_task(
                                    "Taranıyor...",
                                    "Önizleme",
                                    "Tarama Hatası",
                                    move || run_clean_scan(&dir, false),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("clean-apply")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .outline()
                            .label(self.tr_ui("Artıkları Sil"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let dir = this.clean_dir.read(cx).value().trim().to_string();
                                this.run_blocking_task(
                                    "Siliniyor...",
                                    "Temizlendi",
                                    "Temizleme Hatası",
                                    move || run_clean_scan(&dir, true),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    pub(crate) fn render_clip_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-clip-file",
                "Panoya Yazılacak Metin",
                &self.clip_text,
                px(140.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("clip-read")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("Panoyu Oku"))
                            .on_click(cx.listener(|this, _, window, cx| match run_clip_read() {
                                Ok(out) => this.set_output(false, "Okundu", out, window, cx),
                                Err(err) => this.set_output(
                                    true,
                                    "Pano Hatası",
                                    err.to_string(),
                                    window,
                                    cx,
                                ),
                            })),
                    )
                    .child(
                        Button::new("clip-write")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("Panoya Yaz"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let t = this.clip_text.read(cx).value().to_string();
                                match run_clip_write(&t) {
                                    Ok(out) => this.set_output(false, "Yazıldı", out, window, cx),
                                    Err(err) => this.set_output(
                                        true,
                                        "Pano Hatası",
                                        err.to_string(),
                                        window,
                                        cx,
                                    ),
                                }
                            })),
                    ),
            )
    }
}
