//! Kod editörü sol paneli: dizin ağacı, arama filtresi ve hızlı dosya işlemleri.

use crate::editor_view::{CodeEditorView, FlatTreeRow};
use crate::prelude::*;

impl CodeEditorView {
    fn collect_tree_rows(&self, dir: &PathBuf, depth: usize, out: &mut Vec<FlatTreeRow>) {
        let Some(entries) = self.dir_cache.get(dir) else {
            return;
        };
        for entry in entries {
            let is_expanded = entry.is_dir && self.expanded_dirs.contains(&entry.path);
            let path = entry.path.clone();
            out.push(FlatTreeRow {
                entry: entry.clone(),
                depth,
                is_expanded,
                display_rel: None,
            });
            if is_expanded {
                self.collect_tree_rows(&path, depth + 1, out);
            }
        }
    }

    pub(crate) fn render_tree_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let sidebar_bg = cx.theme().sidebar;
        let active_path = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.clone());

        let is_filtering = !self.tree_filter_text.trim().is_empty();
        let rows: Vec<FlatTreeRow> = if let Some(root) = &self.root_dir {
            if is_filtering {
                self.search_results
                    .iter()
                    .map(|e| {
                        let rel = e
                            .path
                            .strip_prefix(root)
                            .unwrap_or(&e.path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        FlatTreeRow {
                            entry: e.clone(),
                            depth: 0,
                            is_expanded: false,
                            display_rel: Some(rel),
                        }
                    })
                    .collect()
            } else {
                let mut acc = Vec::new();
                self.collect_tree_rows(root, 0, &mut acc);
                acc
            }
        } else {
            Vec::new()
        };

        let tree_body: AnyElement = if self.root_dir.is_none() {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .child(div().text_xs().text_color(muted).child(self.t(
                    "Başlamak için bir proje klasörü seçin veya son açılanlardan birine tıklayın.",
                    "Select a project folder to begin or click one from recent folders.",
                )))
                .child(
                    Button::new("ed-tree-open-btn")
                        .cursor_pointer()
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label(self.t("Klasör Seç", "Select Folder"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.prompt_open_folder(window, cx);
                        })),
                )
                .children(self.recent_dirs.iter().enumerate().map(|(i, dir_str)| {
                    let path = PathBuf::from(dir_str);
                    let short = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| dir_str.clone());
                    Button::new(SharedString::from(format!("ed-recent-{}", i)))
                        .cursor_pointer()
                        .ghost()
                        .small()
                        .justify_start()
                        .child(
                            div()
                                .w_full()
                                .text_left()
                                .text_xs()
                                .truncate()
                                .child(format!("▸ {}", short)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_root_dir(path.clone(), true, cx);
                            cx.notify();
                        }))
                }))
                .into_any_element()
        } else if rows.is_empty() {
            div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child(if is_filtering {
                    self.t("Eşleşen dosya bulunamadı.", "No matching files found.")
                } else {
                    self.t("Klasör boş.", "Folder is empty.")
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .py_1()
                .children(rows.into_iter().enumerate().map(|(row_idx, row)| {
                    let path = row.entry.path.clone();
                    let path_rename = path.clone();
                    let path_del = path.clone();
                    let path_new_file = path.clone();
                    let is_dir = row.entry.is_dir;
                    let name = row.entry.name.clone();
                    let name_rename = name.clone();
                    let name_del = name.clone();
                    let is_selected = active_path.as_ref() == Some(&path);
                    let indent = px((row.depth as f32) * 14. + 6.);

                    let label_text = if let Some(rel) = row.display_rel {
                        rel
                    } else if is_dir {
                        if row.is_expanded {
                            format!("▾ {}", name)
                        } else {
                            format!("▸ {}", name)
                        }
                    } else {
                        name.clone()
                    };

                    let a11y_label = label_text.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .w_full()
                        .pl(indent)
                        .pr_1()
                        .py_0p5()
                        .rounded_sm()
                        .when(is_selected, |el| el.bg(cx.theme().list_active))
                        .child(
                            Button::new(SharedString::from(format!("ed-node-{}", row_idx)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .flex_1()
                                .min_w_0()
                                .justify_start()
                                .accessibility_label(a11y_label)
                                .child(
                                    div()
                                        .w_full()
                                        .text_left()
                                        .text_xs()
                                        .truncate()
                                        .text_color(if is_dir {
                                            cx.theme().foreground
                                        } else if is_selected {
                                            cx.theme().foreground
                                        } else {
                                            cx.theme().muted_foreground
                                        })
                                        .child(label_text),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if is_dir {
                                        this.toggle_dir(path.clone(), cx);
                                    } else {
                                        this.open_file_in_tab(path.clone(), window, cx);
                                    }
                                })),
                        )
                        .when(is_dir, |el| {
                            el.child(
                                Button::new(SharedString::from(format!("ed-addf-{}", row_idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("+")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_new_file_modal(path_new_file.clone(), window, cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new(SharedString::from(format!("ed-ren-{}", row_idx)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label("✎")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_rename_modal(
                                        path_rename.clone(),
                                        name_rename.clone(),
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("ed-del-{}", row_idx)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_delete_modal(
                                        path_del.clone(),
                                        name_del.clone(),
                                        is_dir,
                                        cx,
                                    );
                                })),
                        )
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
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(self.t("DOSYALAR", "EXPLORER")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        Button::new("ed-toggle-hidden")
                                            .cursor_pointer()
                                            .when(self.show_hidden, |b| b.primary())
                                            .when(!self.show_hidden, |b| b.ghost())
                                            .xsmall()
                                            .label(".*")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_hidden = !this.show_hidden;
                                                this.refresh_tree(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-toggle-ignore")
                                            .cursor_pointer()
                                            .when(self.ignore_noisy_dirs, |b| b.primary())
                                            .when(!self.ignore_noisy_dirs, |b| b.ghost())
                                            .xsmall()
                                            .label(self.t("Filtre", "Filter"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.ignore_noisy_dirs = !this.ignore_noisy_dirs;
                                                this.refresh_tree(cx);
                                            })),
                                    ),
                            ),
                    )
                    .when(self.root_dir.is_some(), |el| {
                        el.child(Input::new(&self.tree_filter).small())
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(tree_body),
            )
    }
}
