//! Çıktı paneli ve görsel önizlemeler.

use crate::prelude::*;

impl MedCliApp {
    pub(crate) fn render_visual_preview(
        &self,
        is_split: bool,
        is_compact: bool,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match self.active_page {
            Page::Qr => {
                let preview = self.qr_preview.as_ref()?;
                let width = preview.width;
                let modules = preview.modules.clone();
                let qr_size = px(if is_compact { 176. } else { 220. });
                let saved_info = preview
                    .saved_path
                    .as_ref()
                    .map(|p| format!("SVG kaydedildi: {}", p.display()))
                    .unwrap_or_else(|| {
                        "Henüz dosyaya kaydedilmedi (SVG çıktı yolu boş)".to_string()
                    });

                Some(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .p_4()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div().p_2().rounded_md().bg(rgb(0xffffff)).child(
                                canvas(
                                    move |_, _, _| (),
                                    move |bounds, _, window, _| {
                                        if width == 0 {
                                            return;
                                        }
                                        let cell_w = bounds.size.width / width as f32;
                                        let cell_h = bounds.size.height / width as f32;
                                        let black = hsla(0.0, 0.0, 0.0, 1.0);
                                        for y in 0..width {
                                            for x in 0..width {
                                                if modules[y * width + x] {
                                                    let rect = Bounds {
                                                        origin: point(
                                                            bounds.origin.x + cell_w * x as f32,
                                                            bounds.origin.y + cell_h * y as f32,
                                                        ),
                                                        size: size(
                                                            cell_w + px(0.4),
                                                            cell_h + px(0.4),
                                                        ),
                                                    };
                                                    window.paint_quad(fill(rect, black));
                                                }
                                            }
                                        }
                                    },
                                )
                                .w(qr_size)
                                .h(qr_size),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(180.))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    Label::new("QR Kod Önizlemesi")
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("Boyut: {} × {} modül", width, width)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(saved_info),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Page::Convert => {
                let (r, g, b) = self.color_preview?;
                let hex_color = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                Some(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .w(px(56.))
                                .h(px(56.))
                                .rounded_md()
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(rgb(hex_color)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    Label::new("Renk Önizlemesi")
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "#{:02X}{:02X}{:02X}  •  rgb({}, {}, {})",
                                            r, g, b, r, g, b
                                        )),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Page::Diff => {
                let text = self.output_state.read(cx).value().to_string();
                if text.trim().is_empty() {
                    return None;
                }
                let lines: Vec<String> = text.lines().take(200).map(ToOwned::to_owned).collect();
                let is_dark = self.dark_mode;
                let max_h = px(if is_split {
                    (viewport_h * 0.36).clamp(220., 460.)
                } else {
                    260.
                });
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_h(max_h)
                        .overflow_y_scrollbar()
                        .rounded_md()
                        .border_1()
                        .border_color(cx.theme().border)
                        .p_2()
                        .gap_0p5()
                        .children(lines.into_iter().map(|line| {
                            let (bg, fg) = if line.starts_with("+ ") {
                                (
                                    if is_dark {
                                        hsla(0.36, 0.45, 0.16, 1.0)
                                    } else {
                                        hsla(0.36, 0.55, 0.90, 1.0)
                                    },
                                    if is_dark {
                                        hsla(0.36, 0.70, 0.78, 1.0)
                                    } else {
                                        hsla(0.36, 0.65, 0.25, 1.0)
                                    },
                                )
                            } else if line.starts_with("- ") {
                                (
                                    if is_dark {
                                        hsla(0.0, 0.45, 0.18, 1.0)
                                    } else {
                                        hsla(0.0, 0.65, 0.92, 1.0)
                                    },
                                    if is_dark {
                                        hsla(0.0, 0.75, 0.80, 1.0)
                                    } else {
                                        hsla(0.0, 0.65, 0.32, 1.0)
                                    },
                                )
                            } else {
                                (hsla(0.0, 0.0, 0.0, 0.0), cx.theme().foreground)
                            };
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .bg(bg)
                                .text_xs()
                                .text_color(fg)
                                .child(line)
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    pub(crate) fn render_output_panel(
        &self,
        is_split: bool,
        is_compact: bool,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let status_badge = self.last_status.as_ref().map(|(is_error, label)| {
            let color = if *is_error {
                cx.theme().danger
            } else {
                cx.theme().foreground
            };
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .px_2()
                .py_0p5()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .text_color(color)
                .child(label.clone())
        });

        let output_text: SharedString = self.output_state.read(cx).value();
        let is_output_empty = output_text.is_empty();
        let auto_mode = if self.active_page == Page::VectorChat
            && !is_output_empty
            && !output_text.trim_start().starts_with('{')
            && !output_text.trim_start().starts_with('[')
        {
            OutputViewMode::Markdown
        } else {
            OutputViewMode::Raw
        };
        let active_view = self.output_view.unwrap_or(auto_mode);
        // Revizyon bazlı önbellek: çıktı değişmedikçe tablo/Markdown yeniden ayrıştırılmaz.
        let (has_table, cached_table, cached_md) = {
            let mut cache = self.output_cache.borrow_mut();
            if cache.revision != self.output_revision {
                cache.revision = self.output_revision;
                cache.parsed_table = None;
                cache.markdown_normalized = None;
            }
            let tbl = if is_output_empty {
                None
            } else {
                cache
                    .parsed_table
                    .get_or_insert_with(|| parse_output_table(output_text.as_ref()).map(Arc::new))
                    .clone()
            };
            let md = if !is_output_empty && active_view == OutputViewMode::Markdown {
                Some(
                    cache
                        .markdown_normalized
                        .get_or_insert_with(|| {
                            SharedString::from(normalize_markdown_display(output_text.as_ref()))
                        })
                        .clone(),
                )
            } else {
                None
            };
            (tbl.is_some(), tbl, md)
        };

        let normal_tab_btn = Button::new("output-tab-normal")
            .cursor_pointer()
            .small()
            .label(crate::locales::tr("output"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_history = false;
                cx.notify();
            }));
        let history_tab_btn = Button::new("output-tab-history")
            .cursor_pointer()
            .small()
            .label(format!(
                "{} ({})",
                crate::locales::tr("history"),
                self.history.len()
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_history = true;
                cx.notify();
            }));

        let content_area = if self.show_history {
            let hist_q = self.history_filter.read(cx).value().trim().to_lowercase();
            let filtered_history: Vec<(usize, &HistoryEntry)> = self
                .history
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    if hist_q.is_empty() {
                        true
                    } else {
                        entry
                            .page
                            .sidebar_label_for(self.lang)
                            .to_lowercase()
                            .contains(&hist_q)
                            || entry.status.to_lowercase().contains(&hist_q)
                            || entry.output.to_lowercase().contains(&hist_q)
                    }
                })
                .collect();

            let hist_toolbar = div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(140.))
                        .max_w(px(280.))
                        .child(Input::new(&self.history_filter).small()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("history-export-json")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("export_json"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_history_json(cx);
                                })),
                        )
                        .child(
                            Button::new("history-clear-all")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(crate::locales::tr("clear_all"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_all_history(cx);
                                })),
                        ),
                );

            let list_body = if filtered_history.is_empty() {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .p_3()
                    .child(if self.history.is_empty() {
                        crate::locales::tr("no_history_entries_yet")
                    } else {
                        crate::locales::tr("no_matching_history_entries")
                    })
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(filtered_history.into_iter().map(|(idx, entry)| {
                        let page = entry.page;
                        let output = entry.output.clone();
                        let status = entry.status.clone();
                        let is_err = entry.is_error;
                        let label = format!(
                            "[{}] {} — {}",
                            entry.time,
                            entry.page.sidebar_label_for(self.lang),
                            entry.status
                        );
                        let row_color = if is_err {
                            cx.theme().danger
                        } else {
                            cx.theme().foreground
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .child(
                                Button::new(SharedString::from(format!("hist-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .flex_1()
                                    .min_w_0()
                                    .justify_start()
                                    .child(
                                        div()
                                            .w_full()
                                            .text_left()
                                            .text_xs()
                                            .truncate()
                                            .text_color(row_color)
                                            .child(label),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.page_outputs.insert(
                                            page,
                                            PageOutput {
                                                text: output.clone(),
                                                status: Some((is_err, status.clone().into())),
                                                output_path: None,
                                            },
                                        );
                                        this.active_page = page;
                                        this.show_history = false;
                                        this.last_status = Some((is_err, status.clone().into()));
                                        this.last_output_path = None;
                                        this.output_state.update(cx, |state, cx| {
                                            state.set_value(output.clone(), window, cx);
                                        });
                                        this.output_revision = this.output_revision.wrapping_add(1);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("hist-del-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.delete_history_entry(idx, cx);
                                    })),
                            )
                    }))
                    .into_any_element()
            };

            let panel = div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .p_2()
                .overflow_y_scrollbar()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(hist_toolbar)
                .child(list_body);
            if is_split {
                panel.flex_1().min_h(px(180.)).into_any_element()
            } else {
                panel
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if is_output_empty {
            div()
                .w_full()
                .when(is_split, |el| el.flex_1().min_h(px(180.)))
                .px_3()
                .py_4()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(self.active_page.output_placeholder_for(self.lang))
                .into_any_element()
        } else if active_view == OutputViewMode::Table {
            if let Some(table) = cached_table.as_ref() {
                let tbl_q = self.table_filter.read(cx).value().to_string();
                let indices = {
                    let mut cache = self.output_cache.borrow_mut();
                    let tv = &mut cache.table_view;
                    if !tv.initialized
                        || tv.revision != self.output_revision
                        || tv.sort != self.table_sort
                        || tv.filter != tbl_q
                    {
                        tv.initialized = true;
                        tv.revision = self.output_revision;
                        tv.sort = self.table_sort;
                        tv.filter = tbl_q;
                        tv.indices = Arc::new(crate::table_view::compute_table_indices(
                            table, &tv.filter, tv.sort,
                        ));
                    }
                    Arc::clone(&tv.indices)
                };
                let view_handle = cx.entity().clone();
                let tbl_el = render_parsed_table(
                    Arc::clone(table),
                    indices,
                    self.table_sort,
                    &self.table_scroll_handle,
                    move |col, _, cx| {
                        view_handle.update(cx, |this, cx| {
                            this.table_sort = match this.table_sort {
                                Some((c, asc)) if c == col => Some((col, !asc)),
                                _ => Some((col, true)),
                            };
                            cx.notify();
                        });
                    },
                    crate::locales::tr("no_rows_match_the_filter"),
                    crate::locales::tr("rows"),
                    cx,
                );
                let wrapper = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .max_w(px(260.))
                            .child(Input::new(&self.table_filter).small()),
                    )
                    .child(div().flex_1().min_h_0().child(tbl_el));
                if is_split {
                    wrapper.flex_1().min_h(px(180.)).into_any_element()
                } else {
                    wrapper
                        .h(px(self.active_page.output_height_px()))
                        .into_any_element()
                }
            } else {
                Textarea::new(&self.output_state)
                    .readonly(true)
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if active_view == OutputViewMode::Markdown {
            let md_view = div()
                .w_full()
                .overflow_hidden()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    TextView::markdown("output-markdown-view", cached_md.unwrap_or_default())
                        .selectable(true)
                        .scrollable(true)
                        .h(relative(1.0)),
                );
            if is_split {
                md_view.flex_1().min_h(px(180.)).into_any_element()
            } else {
                md_view
                    .h(px(self.active_page.output_height_px()))
                    .into_any_element()
            }
        } else if is_split {
            div()
                .flex_1()
                .min_h(px(180.))
                .w_full()
                .child(
                    Textarea::new(&self.output_state)
                        .readonly(true)
                        .h(relative(1.0)),
                )
                .into_any_element()
        } else {
            Textarea::new(&self.output_state)
                .readonly(true)
                .h(px(self.active_page.output_height_px()))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .when(is_split, |el| el.h_full().min_h_0())
            .child(self.render_cli_preview_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Label::new(self.active_page.output_title_for(self.lang))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground),
                            )
                            .children(status_badge),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(if !self.show_history {
                                normal_tab_btn.primary().into_any_element()
                            } else {
                                normal_tab_btn.outline().into_any_element()
                            })
                            .child(if self.show_history {
                                history_tab_btn.primary().into_any_element()
                            } else {
                                history_tab_btn.outline().into_any_element()
                            }),
                    ),
            )
            .when(!self.show_history, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .child(
                            Button::new("toggle-output-md")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(if active_view == OutputViewMode::Markdown {
                                    crate::locales::tr("raw_text")
                                } else {
                                    crate::locales::tr("markdown")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.output_view =
                                        Some(if active_view == OutputViewMode::Markdown {
                                            OutputViewMode::Raw
                                        } else {
                                            OutputViewMode::Markdown
                                        });
                                    cx.notify();
                                })),
                        )
                        .when(has_table, |tb| {
                            tb.child(
                                Button::new("toggle-output-table")
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(if active_view == OutputViewMode::Table {
                                        crate::locales::tr("raw_text")
                                    } else {
                                        crate::locales::tr("table")
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.output_view =
                                            Some(if active_view == OutputViewMode::Table {
                                                OutputViewMode::Raw
                                            } else {
                                                OutputViewMode::Table
                                            });
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            Button::new("copy-output")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(crate::locales::tr("copy"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_output(cx);
                                })),
                        )
                        .child(
                            Button::new("clear-output")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label(crate::locales::tr("clear"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_output(window, cx);
                                })),
                        ),
                )
                .children(self.render_visual_preview(is_split, is_compact, viewport_h, cx))
                .children(self.render_file_action_bar(cx))
            })
            .child(content_area)
            .when(!self.show_history, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .max_w(px(360.))
                                .child(Input::new(&self.save_path).small()),
                        )
                        .child(
                            Button::new("save-output")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("save_log_to_file"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_output(window, cx);
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "{}: {}",
                                    crate::locales::tr("hint"),
                                    self.active_page.save_filename_hint()
                                )),
                        ),
                )
            })
    }
}
