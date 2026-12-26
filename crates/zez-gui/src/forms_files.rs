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
    pub(crate) fn render_copy_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.path_field(
                    "pick-copy-src",
                    "source_path",
                    &_files_forms.copy_source,
                    false,
                    cx,
                ))
                .child(self.path_field(
                    "pick-copy-dst",
                    "destination_path",
                    &_files_forms.copy_destination,
                    true,
                    cx,
                ))
                .child(
                    div().flex().items_center().gap_2().child(
                        Checkbox::new("copy-recursive")
                            .cursor_pointer()
                            .label(self.tr_ui("copy_directories_recursively_recursive"))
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
                            .label(self.tr_ui(if self.is_running {
                                "copying"
                            } else {
                                "start_copy"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_copy(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_hash_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                                    Label::new(self.tr_ui("algorithm"))
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground),
                                )
                                .child(div().flex().flex_wrap().gap_2().children(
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
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    Label::new(self.tr_ui("source_type"))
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
                                                .label(self.tr_ui("file"))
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
                                                .label(self.tr_ui("text"))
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
                    self.path_field(
                        "pick-hash-file",
                        "file_path",
                        &_files_forms.hash_file,
                        false,
                        cx,
                    )
                    .into_any_element()
                } else {
                    self.textarea_with_file(
                        "load-hash-text",
                        "text",
                        &_files_forms.hash_text,
                        px(100.),
                        cx,
                    )
                    .into_any_element()
                })
                .child(self.form_field(
                    "expected_hash_optional_verification",
                    Input::new(&_files_forms.hash_expected),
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
                            .label(self.tr_ui(if self.is_running {
                                "calculating"
                            } else {
                                "compute_hash"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_hash(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_search_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                            "start_directory",
                            &_files_forms.search_root,
                            true,
                            cx,
                        )))
                        .child(div().w(px(140.)).child(self.form_field(
                            "max_results",
                            Input::new(&_files_forms.search_limit),
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                            "file_name_contains_optional",
                            Input::new(&_files_forms.search_name),
                            cx,
                        )))
                        .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                            "text_inside_file_optional",
                            Input::new(&_files_forms.search_content),
                            cx,
                        ))),
                )
                .child(
                    Checkbox::new("search-case")
                        .cursor_pointer()
                        .label(self.tr_ui("case_sensitive"))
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
                            .label(self.tr_ui(if self.is_running {
                                "searching"
                            } else {
                                "search"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_search(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_du_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                            "dir_or_file_path",
                            &_files_forms.du_path,
                            true,
                            cx,
                        )))
                        .child(div().w(px(140.)).child(self.form_field(
                            "max_items",
                            Input::new(&_files_forms.du_max_items),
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
                            .label(self.tr_ui(if self.is_running {
                                "calculating"
                            } else {
                                "calculate_sizes"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_du(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_archive_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                        "source_file_or_dir"
                    } else {
                        "archive_file_zip_tar_gz"
                    },
                    Input::new(&_files_forms.archive_source),
                    cx,
                ))
                .child(self.form_field(
                    if action == ArchiveAction::Create {
                        "target_archive_zip_tar_gz"
                    } else {
                        "extract_directory"
                    },
                    Input::new(&_files_forms.archive_dest),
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
                            .label(self.tr_ui(if self.is_running {
                                "processing"
                            } else {
                                "start_archive_operation"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_archive(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_dedup_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.path_field(
                    "pick-dedup-dir",
                    "directory_to_scan",
                    &_files_forms.dedup_dir,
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
                            .label(self.tr_ui(if self.is_running {
                                "scanning"
                            } else {
                                "find_duplicate_files"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_dedup(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_rename_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.path_field(
                    "pick-rename-dir",
                    "target_dir",
                    &_files_forms.rename_dir,
                    true,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                            "prefix",
                            Input::new(&_files_forms.rename_prefix),
                            cx,
                        )))
                        .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                            "suffix",
                            Input::new(&_files_forms.rename_suffix),
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                            "find",
                            Input::new(&_files_forms.rename_find),
                            cx,
                        )))
                        .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                            "replace",
                            Input::new(&_files_forms.rename_replace),
                            cx,
                        ))),
                )
                .child(
                    Checkbox::new("rename-numbered")
                        .cursor_pointer()
                        .label(self.tr_ui("prefix_sequence_number_001_002"))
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
                                .label(self.tr_ui("preview_dry_run"))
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
                                .label(self.tr_ui("apply"))
                                .disabled(self.is_running)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_rename(true, window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_watch_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.path_field(
                    "pick-watch-path",
                    "file_or_directory_to_watch",
                    &_files_forms.watch_path,
                    true,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().w(px(160.)).child(self.form_field(
                            "interval_ms",
                            Input::new(&_files_forms.watch_interval),
                            cx,
                        )))
                        .child(div().w(px(160.)).child(self.form_field(
                            "event_count",
                            Input::new(&_files_forms.watch_max_events),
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
                            .label(self.tr_ui(if self.is_running {
                                "watching"
                            } else {
                                "start_watching"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_watch(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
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
                    .label(self.tr_ui(if self.is_running {
                        "collecting"
                    } else {
                        "refresh_system_info"
                    }))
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
        let source = self
            .files_forms
            .as_deref()
            .map(|f| f.copy_source.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let destination = self
            .files_forms
            .as_deref()
            .map(|f| f.copy_destination.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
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
        let file = self
            .files_forms
            .as_deref()
            .map(|f| f.hash_file.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let text = self
            .files_forms
            .as_deref()
            .map(|f| f.hash_text.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let expected = self
            .files_forms
            .as_deref()
            .map(|f| f.hash_expected.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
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
        let root = self
            .files_forms
            .as_deref()
            .map(|f| f.search_root.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let name = self
            .files_forms
            .as_deref()
            .map(|f| f.search_name.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let content = self
            .files_forms
            .as_deref()
            .map(|f| f.search_content.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let max_results = self
            .files_forms
            .as_deref()
            .map(|f| f.search_limit.read(cx).value())
            .unwrap_or_default()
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
        let path = self
            .files_forms
            .as_deref()
            .map(|f| f.du_path.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let max_items = self
            .files_forms
            .as_deref()
            .map(|f| f.du_max_items.read(cx).value())
            .unwrap_or_default()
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
        let source = self
            .files_forms
            .as_deref()
            .map(|f| f.archive_source.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let dest = self
            .files_forms
            .as_deref()
            .map(|f| f.archive_dest.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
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
        let dir = self
            .files_forms
            .as_deref()
            .map(|f| f.dedup_dir.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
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
            dir: self
                .files_forms
                .as_deref()
                .map(|f| f.rename_dir.read(cx).value())
                .unwrap_or_default()
                .trim()
                .to_string(),
            prefix: self
                .files_forms
                .as_deref()
                .map(|f| f.rename_prefix.read(cx).value())
                .unwrap_or_default()
                .to_string(),
            suffix: self
                .files_forms
                .as_deref()
                .map(|f| f.rename_suffix.read(cx).value())
                .unwrap_or_default()
                .to_string(),
            find: self
                .files_forms
                .as_deref()
                .map(|f| f.rename_find.read(cx).value())
                .unwrap_or_default()
                .to_string(),
            replace: self
                .files_forms
                .as_deref()
                .map(|f| f.rename_replace.read(cx).value())
                .unwrap_or_default()
                .to_string(),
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
        let path = self
            .files_forms
            .as_deref()
            .map(|f| f.watch_path.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let interval_ms: u64 = self
            .files_forms
            .as_deref()
            .map(|f| f.watch_interval.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(500);
        let max_events: usize = self
            .files_forms
            .as_deref()
            .map(|f| f.watch_max_events.read(cx).value())
            .unwrap_or_default()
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
