use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        input::Input,
        label::Label,
        ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use zez::{
    format_bytes, format_dedup_report, format_rename_plan, run_archive, run_batch_rename, run_copy,
    run_dedup, run_du, run_hash_file, run_hash_text, run_search, run_sysinfo, run_watch_polling,
    ArchiveAction, HashAlgorithm, RenameOptions, SearchOptions,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_copy_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field(
                "pick-copy-src",
                "Kaynak (source)",
                &self.copy_source,
                false,
                cx,
            ))
            .child(self.path_field(
                "pick-copy-dst",
                "Hedef (destination)",
                &self.copy_destination,
                true,
                cx,
            ))
            .child(
                div().flex().items_center().gap_2().child(
                    Checkbox::new("copy-recursive")
                        .cursor_pointer()
                        .label(self.tr_ui("Dizinleri özyinelemeli kopyala (--recursive)"))
                        .checked(self.copy_recursive)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.copy_recursive = *checked;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div().pt_2().child(
                    Button::new("run-copy")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Kopyalanıyor..."
                        } else {
                            "Kopyalamayı Başlat"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_copy(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_hash_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let algo = self.hash_algo;
        let is_file = self.hash_is_file;

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                Label::new(self.tr_ui("Algoritma"))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div().flex().flex_wrap().gap_2().children(
                                    [HashAlgorithm::Sha256, HashAlgorithm::Md5].into_iter().map(
                                        |a| {
                                            let btn = Button::new(SharedString::from(format!(
                                                "hash-algo-{}",
                                                a.as_str()
                                            )))
                                            .cursor_pointer()
                                            .small()
                                            .label(a.as_str())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.hash_algo = a;
                                                cx.notify();
                                            }));
                                            if a == algo {
                                                btn.primary()
                                            } else {
                                                btn.outline()
                                            }
                                        },
                                    ),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                Label::new(self.tr_ui("Kaynak Türü"))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child({
                                        let b = Button::new("hash-mode-file")
                                            .cursor_pointer()
                                            .small()
                                            .label(self.tr_ui("Dosya"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.hash_is_file = true;
                                                cx.notify();
                                            }));
                                        if is_file {
                                            b.primary()
                                        } else {
                                            b.outline()
                                        }
                                    })
                                    .child({
                                        let b = Button::new("hash-mode-text")
                                            .cursor_pointer()
                                            .small()
                                            .label(self.tr_ui("Metin"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.hash_is_file = false;
                                                cx.notify();
                                            }));
                                        if !is_file {
                                            b.primary()
                                        } else {
                                            b.outline()
                                        }
                                    }),
                            ),
                    ),
            )
            .child(if is_file {
                self.path_field("pick-hash-file", "Dosya Yolu", &self.hash_file, false, cx)
                    .into_any_element()
            } else {
                self.textarea_with_file("load-hash-text", "Metin", &self.hash_text, px(100.), cx)
                    .into_any_element()
            })
            .child(self.form_field(
                "Beklenen Hash (opsiyonel doğrulama için)",
                Input::new(&self.hash_expected),
                cx,
            ))
            .child(
                div().pt_2().child(
                    Button::new("run-hash")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Hesaplanıyor..."
                        } else {
                            "Hash Hesapla"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_hash(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_search_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(200.)).child(self.path_field(
                        "pick-search-root",
                        "Başlangıç Dizini",
                        &self.search_root,
                        true,
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "En Fazla Sonuç",
                        Input::new(&self.search_limit),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                        "Dosya Adı İçeriği (opsiyonel)",
                        Input::new(&self.search_name),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                        "Dosya İçi Metin (opsiyonel)",
                        Input::new(&self.search_content),
                        cx,
                    ))),
            )
            .child(
                Checkbox::new("search-case")
                    .cursor_pointer()
                    .label(self.tr_ui("Büyük/küçük harf duyarlı"))
                    .checked(self.search_case_sensitive)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.search_case_sensitive = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div().pt_2().child(
                    Button::new("run-search")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Aranıyor..."
                        } else {
                            "Ara"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_search(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_du_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(200.)).child(self.path_field(
                        "pick-du-path",
                        "Dizin veya Dosya Yolu",
                        &self.du_path,
                        true,
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "Maksimum Öğe",
                        Input::new(&self.du_max_items),
                        cx,
                    ))),
            )
            .child(
                div().pt_2().child(
                    Button::new("run-du")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Hesaplanıyor..."
                        } else {
                            "Boyutları Hesapla"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_du(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_archive_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let action = self.archive_action;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().flex().gap_2().children(
                    [ArchiveAction::Create, ArchiveAction::Extract]
                        .into_iter()
                        .map(|a| {
                            let btn =
                                Button::new(SharedString::from(format!("arch-{}", a.as_str())))
                                    .cursor_pointer()
                                    .small()
                                    .label(a.as_str())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.archive_action = a;
                                        cx.notify();
                                    }));
                            if a == action {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        }),
                ),
            )
            .child(self.form_field(
                if action == ArchiveAction::Create {
                    "Kaynak (dosya veya dizin)"
                } else {
                    "Arşiv Dosyası (.zip / .tar.gz)"
                },
                Input::new(&self.archive_source),
                cx,
            ))
            .child(self.form_field(
                if action == ArchiveAction::Create {
                    "Hedef Arşiv (.zip / .tar.gz)"
                } else {
                    "Çıkarılacak Klasör"
                },
                Input::new(&self.archive_dest),
                cx,
            ))
            .child(
                div().pt_2().child(
                    Button::new("run-archive")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "İşleniyor..."
                        } else {
                            "Arşiv İşlemini Başlat"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_archive(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_dedup_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field(
                "pick-dedup-dir",
                "Taranacak Dizin",
                &self.dedup_dir,
                true,
                cx,
            ))
            .child(
                div().pt_2().child(
                    Button::new("run-dedup")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Taranıyor..."
                        } else {
                            "Tekrarlayan Dosyaları Bul"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_dedup(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_rename_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field("pick-rename-dir", "Hedef Dizin", &self.rename_dir, true, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Ön Ek (prefix)",
                        Input::new(&self.rename_prefix),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Son Ek (suffix)",
                        Input::new(&self.rename_suffix),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Bul",
                        Input::new(&self.rename_find),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Değiştir",
                        Input::new(&self.rename_replace),
                        cx,
                    ))),
            )
            .child(
                Checkbox::new("rename-numbered")
                    .cursor_pointer()
                    .label(self.tr_ui("Başa sıra numarası ekle (001_, 002_...)"))
                    .checked(self.rename_numbered)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.rename_numbered = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_2()
                    .child(
                        Button::new("rename-preview")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .outline()
                            .label(self.tr_ui("Önizle (Dry-Run)"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_rename(false, window, cx);
                            })),
                    )
                    .child(
                        Button::new("rename-apply")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui("Uygula"))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_rename(true, window, cx);
                            })),
                    ),
            )
    }

    pub(crate) fn render_watch_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field(
                "pick-watch-path",
                "İzlenecek Dosya veya Dizin",
                &self.watch_path,
                true,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().w(px(160.)).child(self.form_field(
                        "Aralık (ms)",
                        Input::new(&self.watch_interval),
                        cx,
                    )))
                    .child(div().w(px(160.)).child(self.form_field(
                        "Olay Sayısı",
                        Input::new(&self.watch_max_events),
                        cx,
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "Belirtilen sayıda dosya olayı yakalandığında çıktı alanında raporlanır.",
                    ),
            )
            .child(
                div().pt_2().child(
                    Button::new("run-watch")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "İzleniyor..."
                        } else {
                            "İzlemeyi Başlat"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_watch(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_sysinfo_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().child(
            div().pt_1().child(
                Button::new("run-sysinfo")
                    .cursor(if self.is_running {
                        CursorStyle::Arrow
                    } else {
                        CursorStyle::PointingHand
                    })
                    .primary()
                    .label(if self.is_running {
                        "Toplanıyor..."
                    } else {
                        "Sistem Bilgisini Yenile"
                    })
                    .disabled(self.is_running)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.execute_sysinfo(window, cx);
                    })),
            ),
        )
    }

    fn execute_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let source = self.copy_source.read(cx).value().trim().to_string();
        let destination = self.copy_destination.read(cx).value().trim().to_string();
        let recursive = self.copy_recursive;
        if source.is_empty() || destination.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen hem kaynak hem de hedef yolunu girin.",
                window,
                cx,
            );
            return;
        }
        let abs_dest = zez::resolve_absolute_path(std::path::Path::new(&destination));
        self.last_output_path = Some(abs_dest);
        self.run_blocking_task(
            "Kopyalanıyor...",
            "Tamamlandı",
            "Hata",
            move || run_copy(&source, &destination, recursive),
            window,
            cx,
        );
    }

    fn execute_hash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let algo = self.hash_algo;
        let is_file = self.hash_is_file;
        let file = self.hash_file.read(cx).value().trim().to_string();
        let text = self.hash_text.read(cx).value().to_string();
        let expected = self.hash_expected.read(cx).value().trim().to_string();
        if is_file && file.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen bir dosya yolu girin.",
                window,
                cx,
            );
            return;
        }
        self.run_blocking_task(
            "Hesaplanıyor...",
            "Tamamlandı",
            "Hash Hatası",
            move || {
                let exp = if expected.is_empty() {
                    None
                } else {
                    Some(expected.as_str())
                };
                let res = if is_file {
                    run_hash_file(&file, algo, exp)?
                } else {
                    run_hash_text(&text, algo, exp)
                };
                let mut out = format!("{}: {}", res.algorithm.as_str(), res.digest);
                if let Some(ok) = res.matches {
                    out.push_str(&format!(
                        "\nDoğrulama: {}",
                        if ok {
                            "✓ Eşleşiyor"
                        } else {
                            "✗ Eşleşmiyor"
                        }
                    ));
                }
                Ok(out)
            },
            window,
            cx,
        );
    }

    fn execute_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let root = self.search_root.read(cx).value().trim().to_string();
        let name = self.search_name.read(cx).value().trim().to_string();
        let content = self.search_content.read(cx).value().trim().to_string();
        let max_results = self
            .search_limit
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(100);
        let case_sensitive = self.search_case_sensitive;
        if root.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen başlangıç dizinini girin.",
                window,
                cx,
            );
            return;
        }
        self.run_blocking_task(
            "Aranıyor...",
            "Tamamlandı",
            "Arama Hatası",
            move || {
                let opts = SearchOptions {
                    root,
                    name_query: if name.is_empty() { None } else { Some(name) },
                    content_query: if content.is_empty() {
                        None
                    } else {
                        Some(content)
                    },
                    case_sensitive,
                    max_results,
                };
                let matches = run_search(&opts)?;
                if matches.is_empty() {
                    return Ok("Eşleşen sonuç bulunamadı.".to_string());
                }
                let count = matches.len();
                let mut lines: Vec<String> = matches
                    .into_iter()
                    .map(|m| {
                        if let (Some(line_no), Some(line_txt)) = (m.line_number, m.line_text) {
                            format!("{}:{}: {}", m.path.display(), line_no, line_txt)
                        } else {
                            m.path.display().to_string()
                        }
                    })
                    .collect();
                lines.push(format!("\nToplam eşleşme: {}", count));
                Ok(lines.join("\n"))
            },
            window,
            cx,
        );
    }

    fn execute_du(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let path = self.du_path.read(cx).value().trim().to_string();
        let max_items = self
            .du_max_items
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(25);
        if path.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir yol girin.", window, cx);
            return;
        }
        self.run_blocking_task(
            "Hesaplanıyor...",
            "Tamamlandı",
            "Boyut Hatası",
            move || {
                let report = run_du(&path, max_items)?;
                let mut lines = vec![format!(
                    "Toplam ({}): {}\n",
                    report.root.display(),
                    format_bytes(report.total_bytes)
                )];
                for entry in report.entries {
                    let kind = if entry.is_dir { "[DIR]" } else { "     " };
                    lines.push(format!(
                        "{:>10}  {}  {}",
                        format_bytes(entry.bytes),
                        kind,
                        entry.name
                    ));
                }
                Ok(lines.join("\n"))
            },
            window,
            cx,
        );
    }

    fn execute_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let action = self.archive_action;
        let source = self.archive_source.read(cx).value().trim().to_string();
        let dest = self.archive_dest.read(cx).value().trim().to_string();
        if source.is_empty() || dest.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen kaynak ve hedef yolunu girin.",
                window,
                cx,
            );
            return;
        }
        let abs_dest = zez::resolve_absolute_path(std::path::Path::new(&dest));
        self.last_output_path = Some(abs_dest);
        self.run_blocking_task(
            "Arşiv işleniyor...",
            "Tamamlandı",
            "Arşiv Hatası",
            move || run_archive(action, &source, &dest),
            window,
            cx,
        );
    }

    fn execute_dedup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let dir = self.dedup_dir.read(cx).value().trim().to_string();
        if dir.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir dizin girin.", window, cx);
            return;
        }
        self.run_blocking_task(
            "Tekrarlar taranıyor...",
            "Tamamlandı",
            "Tarama Hatası",
            move || Ok(format_dedup_report(&run_dedup(&dir)?)),
            window,
            cx,
        );
    }

    fn execute_rename(&mut self, apply: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let opts = RenameOptions {
            dir: self.rename_dir.read(cx).value().trim().to_string(),
            prefix: self.rename_prefix.read(cx).value().to_string(),
            suffix: self.rename_suffix.read(cx).value().to_string(),
            find: self.rename_find.read(cx).value().to_string(),
            replace: self.rename_replace.read(cx).value().to_string(),
            numbered: self.rename_numbered,
            apply,
        };
        if opts.dir.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir dizin girin.", window, cx);
            return;
        }
        self.run_blocking_task(
            if apply {
                "Yeniden adlandırılıyor..."
            } else {
                "Önizleme hazırlanıyor..."
            },
            if apply { "Uygulandı" } else { "Önizleme" },
            "Adlandırma Hatası",
            move || Ok(format_rename_plan(&run_batch_rename(&opts)?, apply)),
            window,
            cx,
        );
    }

    fn execute_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let path = self.watch_path.read(cx).value().trim().to_string();
        let interval_ms: u64 = self
            .watch_interval
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(500);
        let max_events: usize = self
            .watch_max_events
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(3)
            .max(1);
        if path.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen izlenecek yolu girin.",
                window,
                cx,
            );
            return;
        }
        self.run_blocking_task(
            "Değişiklik bekleniyor...",
            "Tamamlandı",
            "İzleme Hatası",
            move || {
                let mut events = Vec::new();
                run_watch_polling(&path, interval_ms, max_events, |ev| events.push(ev))?;
                Ok(events.join("\n"))
            },
            window,
            cx,
        );
    }

    fn execute_sysinfo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        self.run_blocking_task(
            "Sistem bilgisi toplanıyor...",
            "Tamamlandı",
            "Sistem Hatası",
            move || Ok(run_sysinfo()),
            window,
            cx,
        );
    }
}
