//! Kod editörü VS Code tarzı sol Arama & Değiştirme paneli.
//! Dosya bazlı gruplanmış, açılır/kapanır eşleşme listesi sunar ve sonuçlara tıklanınca
//! ilgili dosya doğrudan eşleşen satır/sütunda açılır.

use crate::editor_git_ui::EditorSidebarMode;
use crate::editor_view::CodeEditorView;
use crate::prelude::*;

impl CodeEditorView {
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

    /// Proje içi metin aramasını arka planda çalıştırır.
    pub(crate) fn run_global_search_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let q = self.global_search_input.read(cx).value().to_string();
        if q.trim().is_empty() {
            self.global_search_hits.clear();
            self.global_search_busy = false;
            self.global_search_gen = self.global_search_gen.wrapping_add(1);
            cx.notify();
            return;
        }
        let case_sensitive = self.global_search_case;
        let show_hidden = self.show_hidden;
        let ignore_noisy = self.ignore_noisy_dirs;
        self.global_search_gen = self.global_search_gen.wrapping_add(1);
        let gen = self.global_search_gen;
        self.global_search_busy = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            zez::search_editor_content(&root, &q, case_sensitive, show_hidden, ignore_noisy, 300)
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
                        let count = hits.len();
                        view.global_search_collapsed.clear();
                        view.global_search_hits = hits;
                        view.status_msg =
                            Some((false, format!("{} eşleşme bulundu", count).into()));
                    }
                    Err(err) => {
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

        let root_ref = self.root_dir.as_ref();
        let query_text = self.global_search_input.read(cx).value().to_string();
        let has_query = !query_text.trim().is_empty();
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
        } else {
            format!("{} sonuç • {} dosya", total_hits, total_files)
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
                                    .w_full()
                                    .justify_start()
                                    .accessibility_label(rel.clone())
                                    .tooltip(rel.clone())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .w_full()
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
                                            })
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .px_1p5()
                                                    .rounded_full()
                                                    .bg(primary.opacity(0.18))
                                                    .text_color(primary)
                                                    .text_size(px(10.))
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
                                    Button::new(SharedString::from(format!(
                                        "ed-srch-hit-{}-{}",
                                        gi, hi
                                    )))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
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
                                            .pl_4()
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
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .font_family(mono.clone())
                                                    .text_xs()
                                                    .text_color(fg)
                                                    .truncate()
                                                    .child(preview),
                                            ),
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
                            )
                            .child(
                                Button::new("ed-srch-refresh")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_root || !has_query || self.global_search_busy)
                                    .icon(IconName::RefreshCw)
                                    .accessibility_label(crate::locales::tr("search_action"))
                                    .tooltip(crate::locales::tr("search_action"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_global_search_async(cx);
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
                    .p_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.global_search_input).small()),
                            )
                            .child(
                                Button::new("ed-srch-case")
                                    .cursor_pointer()
                                    .when(self.global_search_case, |b| b.primary())
                                    .when(!self.global_search_case, |b| b.outline())
                                    .xsmall()
                                    .label("Aa")
                                    .accessibility_label(crate::locales::tr("case_sensitive"))
                                    .tooltip(crate::locales::tr("case_sensitive"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.global_search_case = !this.global_search_case;
                                        this.run_global_search_async(cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-srch-run")
                                    .cursor_pointer()
                                    .primary()
                                    .xsmall()
                                    .disabled(!has_root || self.global_search_busy)
                                    .icon(IconName::Search)
                                    .accessibility_label(crate::locales::tr("search_action"))
                                    .tooltip(crate::locales::tr("search_action"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_global_search_async(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.global_replace_input).small()),
                            )
                            .child(
                                Button::new("ed-srch-replace-all")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .disabled(!has_root || !has_query || self.global_search_busy)
                                    .label(crate::locales::tr("replace_all"))
                                    .tooltip(crate::locales::tr("search_replace_all_tip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_global_replace(window, cx);
                                    })),
                            ),
                    )
                    .when(
                        has_root && has_query && !groups_is_empty(&self.global_search_hits),
                        |d| {
                            d.child(
                                div()
                                    .text_size(px(10.))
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

fn groups_is_empty(hits: &[zez::GlobalSearchHit]) -> bool {
    hits.is_empty()
}
