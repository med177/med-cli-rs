//! Kod editörü sol paneli: dizin ağacı, arama filtresi ve sağ tık (context) menüsü.

use crate::editor_view::{CodeEditorView, FlatTreeRow};
use crate::prelude::*;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};

impl CodeEditorView {
    fn render_entry_icon(
        &self,
        name: &str,
        is_dir: bool,
        is_expanded: bool,
        muted: Hsla,
    ) -> AnyElement {
        if let Some(svg_path) = self
            .icon_theme
            .as_ref()
            .and_then(|t| t.resolve_icon(name, is_dir, is_expanded, self.dark_mode))
        {
            return img(svg_path.to_path_buf())
                .size(px(19.))
                .flex_none()
                .into_any_element();
        }
        let fallback = if is_dir {
            if is_expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            }
        } else {
            IconName::File
        };
        Icon::new(fallback)
            .size(px(18.))
            .flex_none()
            .text_color(muted)
            .into_any_element()
    }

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

        let tree_body: AnyElement =
            if self.root_dir.is_none() {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .child(div().text_xs().text_color(muted).child(crate::locales::tr(
                        "select_a_project_folder_to_begin_or_click_one",
                    )))
                    .child(
                        Button::new("ed-tree-open-btn")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .icon(IconName::FolderOpen)
                            .label(crate::locales::tr("select_folder_2"))
                            .tooltip(crate::locales::tr("ed_tip_select_folder"))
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
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_root_dir(path.clone(), true, window, cx);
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
                        crate::locales::tr("no_matching_files_found")
                    } else {
                        crate::locales::tr("folder_is_empty")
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

                        let ed_entity = cx.entity().clone();
                        let path_open = path.clone();
                        let path_copy = path.clone();
                        let path_reveal = path.clone();
                        let path_new_dir = path.clone();
                        let is_expanded = row.is_expanded;
                        let is_filtered_row = row.display_rel.is_some();
                        let label_text = row.display_rel.unwrap_or_else(|| name.clone());
                        let a11y_label = label_text.clone();
                        let git_badge = if is_dir {
                            None
                        } else {
                            self.git_statuses.get(&path).cloned()
                        };
                        let entry_icon = self.render_entry_icon(&name, is_dir, is_expanded, muted);
                        div()
                            .id(SharedString::from(format!("ed-row-{}", row_idx)))
                            .flex()
                            .items_center()
                            .w_full()
                            .pl(indent)
                            .pr_1()
                            .py_0p5()
                            .rounded_sm()
                            .when(is_selected, |el| el.bg(cx.theme().list_active))
                            .context_menu(move |mut menu, _, _| {
                                if is_dir {
                                    let ed_nf = ed_entity.clone();
                                    let ed_nd = ed_entity.clone();
                                    let ed_ren = ed_entity.clone();
                                    let ed_del = ed_entity.clone();
                                    let p_nf = path_new_file.clone();
                                    let p_nd = path_new_dir.clone();
                                    let p_ren = path_rename.clone();
                                    let p_del = path_del.clone();
                                    let p_copy = path_copy.clone();
                                    let p_rev = path_reveal.clone();
                                    let n_ren = name_rename.clone();
                                    let n_del = name_del.clone();
                                    menu = menu
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("new_file"))
                                                .icon(IconName::FilePlus)
                                                .on_click(move |_, window, cx| {
                                                    let p = p_nf.clone();
                                                    ed_nf.update(cx, |e, cx| {
                                                        e.open_new_file_modal(p, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("new_folder_2"))
                                                .icon(IconName::FolderPlus)
                                                .on_click(move |_, window, cx| {
                                                    let p = p_nd.clone();
                                                    ed_nd.update(cx, |e, cx| {
                                                        e.open_new_dir_modal(p, window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("rename"))
                                                .on_click(move |_, window, cx| {
                                                    let p = p_ren.clone();
                                                    let n = n_ren.clone();
                                                    ed_ren.update(cx, |e, cx| {
                                                        e.open_rename_modal(p, n, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("delete"))
                                                .on_click(move |_, _, cx| {
                                                    let p = p_del.clone();
                                                    let n = n_del.clone();
                                                    ed_del.update(cx, |e, cx| {
                                                        e.open_delete_modal(p, n, true, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("copy_path"))
                                                .icon(IconName::Copy)
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(
                                                            p_copy.display().to_string(),
                                                        ),
                                                    );
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr(
                                                "reveal_in_explorer",
                                            ))
                                            .icon(IconName::FolderOpen)
                                            .on_click(move |_, _, cx| {
                                                cx.reveal_path(&p_rev);
                                            }),
                                        );
                                } else {
                                    let ed_open = ed_entity.clone();
                                    let ed_diff = ed_entity.clone();
                                    let ed_ren = ed_entity.clone();
                                    let ed_del = ed_entity.clone();
                                    let p_open = path_open.clone();
                                    let p_diff = path_open.clone();
                                    let p_ren = path_rename.clone();
                                    let p_del = path_del.clone();
                                    let p_copy = path_copy.clone();
                                    let p_rev = path_reveal.clone();
                                    let n_ren = name_rename.clone();
                                    let n_del = name_del.clone();
                                    menu = menu
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("action_open"))
                                                .on_click(move |_, window, cx| {
                                                    let p = p_open.clone();
                                                    ed_open.update(cx, |e, cx| {
                                                        e.open_file_in_tab(p, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("git_diff"))
                                                .on_click(move |_, window, cx| {
                                                    let p = p_diff.clone();
                                                    ed_diff.update(cx, |e, cx| {
                                                        e.open_git_diff_modal(p, window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("rename"))
                                                .on_click(move |_, window, cx| {
                                                    let p = p_ren.clone();
                                                    let n = n_ren.clone();
                                                    ed_ren.update(cx, |e, cx| {
                                                        e.open_rename_modal(p, n, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("delete"))
                                                .on_click(move |_, _, cx| {
                                                    let p = p_del.clone();
                                                    let n = n_del.clone();
                                                    ed_del.update(cx, |e, cx| {
                                                        e.open_delete_modal(p, n, false, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr("copy_path"))
                                                .icon(IconName::Copy)
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(
                                                            p_copy.display().to_string(),
                                                        ),
                                                    );
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(crate::locales::tr(
                                                "reveal_in_explorer",
                                            ))
                                            .icon(IconName::FolderOpen)
                                            .on_click(move |_, _, cx| {
                                                cx.reveal_path(&p_rev);
                                            }),
                                        );
                                }
                                menu
                            })
                            .child(
                                Button::new(SharedString::from(format!("ed-node-{}", row_idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .h(px(26.))
                                    .flex_1()
                                    .min_w_0()
                                    .justify_start()
                                    .accessibility_label(a11y_label)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .w_full()
                                            .min_w_0()
                                            .when(!is_filtered_row, |el| {
                                                el.child(
                                                    div()
                                                        .w(px(15.))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .flex_none()
                                                        .when(is_dir, |slot| {
                                                            slot.child(
                                                                Icon::new(if is_expanded {
                                                                    IconName::ChevronDown
                                                                } else {
                                                                    IconName::ChevronRight
                                                                })
                                                                .size(px(15.))
                                                                .text_color(muted),
                                                            )
                                                        }),
                                                )
                                            })
                                            .child(entry_icon)
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_left()
                                                    .text_size(px(13.5))
                                                    .truncate()
                                                    .text_color(if is_dir || is_selected {
                                                        cx.theme().foreground
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    })
                                                    .child(label_text),
                                            )
                                            .when_some(git_badge, |row_el, badge| {
                                                let badge_color = match badge.as_str() {
                                                    "A" | "U" => cx.theme().success,
                                                    "D" => cx.theme().danger,
                                                    _ => cx.theme().warning,
                                                };
                                                row_el.child(
                                                    div()
                                                        .flex_none()
                                                        .pl_1()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(badge_color)
                                                        .child(badge),
                                                )
                                            }),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if is_dir {
                                            this.toggle_dir(path.clone(), cx);
                                        } else {
                                            this.open_file_in_tab(path.clone(), window, cx);
                                        }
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
                                    .child(crate::locales::tr("explorer")),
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
                                            .tooltip(crate::locales::tr("ed_tip_toggle_hidden"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.show_hidden = !this.show_hidden;
                                                this.refresh_tree(cx);
                                                this.emit_config_changed(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-toggle-ignore")
                                            .cursor_pointer()
                                            .when(self.ignore_noisy_dirs, |b| b.primary())
                                            .when(!self.ignore_noisy_dirs, |b| b.ghost())
                                            .xsmall()
                                            .label(crate::locales::tr("filter"))
                                            .tooltip(crate::locales::tr("ed_tip_toggle_ignore"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.ignore_noisy_dirs = !this.ignore_noisy_dirs;
                                                this.refresh_tree(cx);
                                                this.emit_config_changed(cx);
                                            })),
                                    ),
                            ),
                    )
                    .when(self.root_dir.is_some(), |el| {
                        el.child(Input::new(&self.tree_filter).small())
                    }),
            )
            .when_some(self.root_dir.clone(), |el, root_path| {
                let root_name = root_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| root_path.display().to_string());
                let root_icon = self.render_entry_icon(&root_name, true, true, muted);
                let ed_root = cx.entity().clone();
                let root_copy = root_path.clone();
                let root_rev = root_path.clone();
                el.child(
                    div()
                        .id("ed-tree-root-header")
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border)
                        .context_menu(move |menu, _, _| {
                            let ed_nf = ed_root.clone();
                            let ed_nd = ed_root.clone();
                            let ed_ref = ed_root.clone();
                            let r_nf = root_path.clone();
                            let r_nd = root_path.clone();
                            let r_copy = root_copy.clone();
                            let r_rev = root_rev.clone();
                            menu.item(
                                PopupMenuItem::new(crate::locales::tr("new_file"))
                                    .icon(IconName::FilePlus)
                                    .on_click(move |_, window, cx| {
                                        let p = r_nf.clone();
                                        ed_nf.update(cx, |e, cx| {
                                            e.open_new_file_modal(p, window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(crate::locales::tr("new_folder_2"))
                                    .icon(IconName::FolderPlus)
                                    .on_click(move |_, window, cx| {
                                        let p = r_nd.clone();
                                        ed_nd.update(cx, |e, cx| {
                                            e.open_new_dir_modal(p, window, cx);
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(crate::locales::tr("refresh_explorer"))
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        ed_ref.update(cx, |e, cx| {
                                            e.refresh_tree(cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(crate::locales::tr("copy_path"))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            r_copy.display().to_string(),
                                        ));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(crate::locales::tr("reveal_in_explorer"))
                                    .icon(IconName::FolderOpen)
                                    .on_click(move |_, _, cx| {
                                        cx.reveal_path(&r_rev);
                                    }),
                            )
                        })
                        .child(root_icon)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .truncate()
                                .child(root_name),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(tree_body),
            )
    }
}
