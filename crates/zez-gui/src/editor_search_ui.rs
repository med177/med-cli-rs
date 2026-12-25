//! Kod editörü VS Code tarzı sol Arama & Değiştirme paneli.
//! Yazarken canlı (debounced) arama yapar; `Aa` (büyük/küçük harf), `ab` (tam sözcük),
//! `.*` (regex), `AB` (büyük/küçük harf koru) seçenekleri, sağa yaslı sayaç rozetleri
//! ve eşleşen metin vurgusu (`StyledText::with_highlights`) sunar.

use crate::editor_git_ui::EditorSidebarMode;
use crate::editor_view::CodeEditorView;
use crate::prelude::*;

fn render_highlighted_preview(
    preview: &str,
    ranges: &[(usize, usize)],
    hl_bg: Hsla,
    text_color: Hsla,
    mono: SharedString,
) -> AnyElement {
    let valid_highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = ranges
        .iter()
        .filter(|(s, e)| {
            *s < *e
                && *e <= preview.len()
                && preview.is_char_boundary(*s)
                && preview.is_char_boundary(*e)
        })
        .map(|(s, e)| {
            (
                *s..*e,
                HighlightStyle {
                    background_color: Some(hl_bg),
                    ..Default::default()
                },
            )
        })
        .collect();

    if valid_highlights.is_empty() {
        return div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .font_family(mono)
            .text_xs()
            .text_color(text_color)
            .truncate()
            .child(preview.to_string())
            .into_any_element();
    }

    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .font_family(mono)
        .text_xs()
        .text_color(text_color)
        .truncate()
        .child(StyledText::new(preview.to_string()).with_highlights(valid_highlights))
        .into_any_element()
}

impl CodeEditorView {
    /// Geçerli arama/değiştirme seçeneklerini derler.
    pub(crate) fn current_search_options(&self) -> zez::EditorSearchOptions {
        zez::EditorSearchOptions {
            case_sensitive: self.global_search_case,
            whole_word: self.global_search_whole_word,
            use_regex: self.global_search_regex,
            preserve_case: self.global_search_preserve_case,
        }
    }

    /// Sol kenar çubuğunu Arama moduna geçirir ve arama kutusuna odaklanır (`Ctrl+Shift+F`).
    pub(crate) fn open_global_search_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_mode = EditorSidebarMode::Search;
        if self.root_dir.is_some() {
            self.global_search_input.update(cx, |s, cx| {
                s.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// Yazarken canlı aramayı kısa bir gecikmeyle (160ms debounce) tetikler.
    pub(crate) fn schedule_global_search(&mut self, cx: &mut Context<Self>) {
        let q = self.global_search_input.read(cx).value().to_string();
        self.global_search_debounce_gen = self.global_search_debounce_gen.wrapping_add(1);
        let gen = self.global_search_debounce_gen;
        if q.is_empty() {
            self.global_search_hits.clear();
            self.global_search_collapsed.clear();
            self.global_search_busy = false;
            self.global_search_gen = self.global_search_gen.wrapping_add(1);
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(160))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.global_search_debounce_gen == gen {
                    view.run_global_search_async(cx);
                }
            });
        })
        .detach();
    }

    /// Proje içi metin aramasını arka planda çalıştırır.
    pub(crate) fn run_global_search_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let q = self.global_search_input.read(cx).value().to_string();
        if q.is_empty() {
            self.global_search_hits.clear();
            self.global_search_busy = false;
            self.global_search_gen = self.global_search_gen.wrapping_add(1);
            cx.notify();
            return;
        }
        let opts = self.current_search_options();
        let show_hidden = self.show_hidden;
        let ignore_noisy = self.ignore_noisy_dirs;
        self.global_search_gen = self.global_search_gen.wrapping_add(1);
        let gen = self.global_search_gen;
        self.global_search_busy = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            zez::search_editor_content_ex(&root, &q, opts, show_hidden, ignore_noisy, 300)
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.global_search_gen != gen {
                    return;
                }
                view.global_search_busy = false;
                match res {
                    Ok(hits) => {
                        view.global_search_collapsed.clear();
                        view.global_search_hits = hits;
                    }
                    Err(err) => {
                        view.global_search_hits.clear();
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_search_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let sidebar_bg = cx.theme().sidebar;
        let mono = cx.theme().mono_font_family.clone();
        let hl_bg = primary.opacity(if self.dark_mode { 0.34 } else { 0.24 });

        let root_ref = self.root_dir.as_ref();
        let query_text = self.global_search_input.read(cx).value().to_string();
        let has_query = !query_text.is_empty();
        let has_root = self.root_dir.is_some();

        // Eşleşmeleri dosya sırasını koruyarak grupla.
        let mut groups: Vec<(PathBuf, Vec<&zez::GlobalSearchHit>)> = Vec::new();
        let mut index_map: HashMap<PathBuf, usize> = HashMap::new();
        for hit in &self.global_search_hits {
            if let Some(&gi) = index_map.get(&hit.path) {
                groups[gi].1.push(hit);
            } else {
                let gi = groups.len();
                index_map.insert(hit.path.clone(), gi);
                groups.push((hit.path.clone(), vec![hit]));
            }
        }
        let total_hits = self.global_search_hits.len();
        let total_files = groups.len();

        let summary_text = if !has_root {
            crate::locales::tr("select_a_project_folder_to_begin_or_click_one").to_string()
        } else if self.global_search_busy {
            crate::locales::tr("searching").to_string()
        } else if !has_query {
            crate::locales::tr("search_sidebar_hint").to_string()
        } else if total_hits == 0 {
            crate::locales::tr("no_content_matches").to_string()
        } else if self.lang == Lang::Tr {
            format!("{} dosya içinde {} sonuç", total_files, total_hits)
        } else {
            format!(
                "{} {} in {} {}",
                total_hits,
                if total_hits == 1 { "result" } else { "results" },
                total_files,
                if total_files == 1 { "file" } else { "files" }
            )
        };

        let results_el: AnyElement =
            if !has_root || (!self.global_search_busy && groups.is_empty()) {
                div()
                    .p_3()
                    .text_xs()
                    .text_color(muted)
                    .child(summary_text.clone())
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .py_1()
                    .children(groups.into_iter().enumerate().map(|(gi, (path, hits))| {
                        let is_collapsed = self.global_search_collapsed.contains(&path);
                        let rel = root_ref
                            .and_then(|r| path.strip_prefix(r).ok())
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_else(|| path.display().to_string());
                        let file_name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| rel.clone());
                        let parent_rel = rel
                            .rsplit_once('/')
                            .map(|(d, _)| d.to_string())
                            .unwrap_or_default();
                        let icon_el: AnyElement =
                            if let Some(svg_path) = self.icon_theme.as_ref().and_then(|t| {
                                t.resolve_icon(&file_name, false, false, self.dark_mode)
                            }) {
                                img(svg_path.to_path_buf())
                                    .size(px(17.))
                                    .flex_none()
                                    .into_any_element()
                            } else {
                                Icon::new(IconName::File)
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(muted)
                                    .into_any_element()
                            };
                        let hit_count = hits.len();
                        let path_toggle = path.clone();

                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .child(
                                Button::new(SharedString::from(format!("ed-srch-grp-{}", gi)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .h(px(25.))
                                    .w_full()
                                    .justify_start()
                                    .accessibility_label(rel.clone())
                                    .tooltip(rel.clone())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_1p5()
                                            .w_full()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        Icon::new(if is_collapsed {
                                                            IconName::ChevronRight
                                                        } else {
                                                            IconName::ChevronDown
                                                        })
                                                        .size(px(14.))
                                                        .flex_none()
                                                        .text_color(muted),
                                                    )
                                                    .child(icon_el)
                                                    .child(
                                                        div()
                                                            .flex_none()
                                                            .text_size(px(13.))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(fg)
                                                            .child(file_name),
                                                    )
                                                    .when(!parent_rel.is_empty(), |d| {
                                                        d.child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_xs()
                                                                .text_color(muted)
                                                                .truncate()
                                                                .child(parent_rel),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .min_w(px(18.))
                                                    .h(px(18.))
                                                    .px_1()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded_full()
                                                    .bg(primary)
                                                    .text_color(cx.theme().primary_foreground)
                                                    .text_size(px(11.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(hit_count.to_string()),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.global_search_collapsed.remove(&path_toggle) {
                                            this.global_search_collapsed
                                                .insert(path_toggle.clone());
                                        }
                                        cx.notify();
                                    })),
                            )
                            .when(!is_collapsed, |el| {
                                el.children(hits.into_iter().enumerate().map(|(hi, hit)| {
                                    let p_open = hit.path.clone();
                                    let line = hit.line;
                                    let col = hit.col;
                                    let preview = hit.preview.clone();
                                    let a11y = format!("{}:{} {}", rel, line, preview);
                                    let preview_el = render_highlighted_preview(
                                        &preview,
                                        &hit.match_ranges,
                                        hl_bg,
                                        fg,
                                        mono.clone(),
                                    );
                                    Button::new(SharedString::from(format!(
                                        "ed-srch-hit-{}-{}",
                                        gi, hi
                                    )))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .h(px(23.))
                                    .w_full()
                                    .justify_start()
                                    .accessibility_label(a11y)
                                    .tooltip(format!("{}:{}", rel, line))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .w_full()
                                            .min_w_0()
                                            .pl_5()
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .min_w(px(28.))
                                                    .text_right()
                                                    .font_family(mono.clone())
                                                    .text_size(px(10.))
                                                    .text_color(muted)
                                                    .child(line.to_string()),
                                            )
                                            .child(preview_el),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_file_at_location(
                                            p_open.clone(),
                                            line,
                                            Some(col),
                                            window,
                                            cx,
                                        );
                                    }))
                                }))
                            })
                    }))
                    .into_any_element()
            };

        let toggle_style = |b: Button, active: bool| {
            if active {
                b.primary()
            } else {
                b.ghost()
            }
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .border_r_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(crate::locales::tr("search_panel_title")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_0p5()
                            .child(
                                Button::new("ed-srch-refresh")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_root || !has_query || self.global_search_busy)
                                    .icon(IconName::RefreshCw)
                                    .accessibility_label(crate::locales::tr("search_refresh_tip"))
                                    .tooltip(crate::locales::tr("search_refresh_tip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_global_search_async(cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-srch-clear")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_query && self.global_search_hits.is_empty())
                                    .icon(IconName::X)
                                    .accessibility_label(crate::locales::tr("search_clear_tip"))
                                    .tooltip(crate::locales::tr("search_clear_tip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.global_search_input.update(cx, |s, cx| {
                                            s.set_value("", window, cx);
                                        });
                                        this.global_search_hits.clear();
                                        this.global_search_collapsed.clear();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .px_1p5()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_1()
                            .w_full()
                            .child(
                                Button::new("ed-srch-toggle-replace")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .mt_0p5()
                                    .icon(if self.global_search_show_replace {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .accessibility_label(crate::locales::tr(
                                        "search_toggle_replace_tip",
                                    ))
                                    .tooltip(crate::locales::tr("search_toggle_replace_tip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.global_search_show_replace =
                                            !this.global_search_show_replace;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_0p5()
                                            .w_full()
                                            .child(div().flex_1().min_w_0().child(
                                                Input::new(&self.global_search_input).small(),
                                            ))
                                            .child(
                                                toggle_style(
                                                    Button::new("ed-srch-case")
                                                        .cursor_pointer()
                                                        .xsmall()
                                                        .icon(IconName::CaseSensitive)
                                                        .accessibility_label(crate::locales::tr(
                                                            "case_sensitive",
                                                        ))
                                                        .tooltip(crate::locales::tr(
                                                            "case_sensitive",
                                                        )),
                                                    self.global_search_case,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.global_search_case =
                                                        !this.global_search_case;
                                                    this.run_global_search_async(cx);
                                                })),
                                            )
                                            .child(
                                                toggle_style(
                                                    Button::new("ed-srch-word")
                                                        .cursor_pointer()
                                                        .xsmall()
                                                        .icon(IconName::WholeWord)
                                                        .accessibility_label(crate::locales::tr(
                                                            "search_whole_word",
                                                        ))
                                                        .tooltip(crate::locales::tr(
                                                            "search_whole_word",
                                                        )),
                                                    self.global_search_whole_word,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.global_search_whole_word =
                                                        !this.global_search_whole_word;
                                                    this.run_global_search_async(cx);
                                                })),
                                            )
                                            .child(
                                                toggle_style(
                                                    Button::new("ed-srch-regex")
                                                        .cursor_pointer()
                                                        .xsmall()
                                                        .icon(IconName::Regex)
                                                        .accessibility_label(crate::locales::tr(
                                                            "search_use_regex",
                                                        ))
                                                        .tooltip(crate::locales::tr(
                                                            "search_use_regex",
                                                        )),
                                                    self.global_search_regex,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.global_search_regex =
                                                        !this.global_search_regex;
                                                    this.run_global_search_async(cx);
                                                })),
                                            ),
                                    )
                                    .when(self.global_search_show_replace, |d| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_0p5()
                                                .w_full()
                                                .child(div().flex_1().min_w_0().child(
                                                    Input::new(&self.global_replace_input).small(),
                                                ))
                                                .child(
                                                    toggle_style(
                                                        Button::new("ed-srch-preserve-case")
                                                            .cursor_pointer()
                                                            .xsmall()
                                                            .icon(IconName::CaseUpper)
                                                            .accessibility_label(
                                                                crate::locales::tr(
                                                                    "search_preserve_case",
                                                                ),
                                                            )
                                                            .tooltip(crate::locales::tr(
                                                                "search_preserve_case",
                                                            )),
                                                        self.global_search_preserve_case,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.global_search_preserve_case =
                                                            !this.global_search_preserve_case;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    Button::new("ed-srch-replace-all")
                                                        .cursor_pointer()
                                                        .ghost()
                                                        .xsmall()
                                                        .disabled(
                                                            !has_root
                                                                || !has_query
                                                                || self.global_search_busy,
                                                        )
                                                        .icon(IconName::ReplaceAll)
                                                        .accessibility_label(crate::locales::tr(
                                                            "search_replace_all_tip",
                                                        ))
                                                        .tooltip(crate::locales::tr(
                                                            "search_replace_all_tip",
                                                        ))
                                                        .on_click(cx.listener(
                                                            |this, _, window, cx| {
                                                                this.run_global_replace(window, cx);
                                                            },
                                                        )),
                                                ),
                                        )
                                    }),
                            ),
                    )
                    .when(
                        has_root && has_query && !self.global_search_hits.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .pl_6()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(summary_text.clone()),
                            )
                        },
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(results_el),
            )
    }
}
