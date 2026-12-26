//! Kod editörü sol paneli: önbellekli ve sanallaştırılmış (`uniform_list`) dizin ağacı,
//! arama filtresi ve sağ tık (context) menüsü.

use crate::editor_view::{CodeEditorView, FlatTreeRow};
use crate::prelude::*;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};

/// `CodeEditorView` üzerinde düzleştirilmiş satırları ve çözümlenmiş ikon yollarını tutan önbellek.
#[derive(Default)]
pub(crate) struct FlatTreeCache {
    pub(crate) dirty: bool,
    pub(crate) rows: Arc<Vec<FlatTreeRow>>,
    pub(crate) root_icon_path: Option<Arc<std::path::Path>>,
    pub(crate) cached_root_dir: Option<PathBuf>,
    pub(crate) cached_dark_mode: bool,
}

impl FlatTreeCache {
    pub(crate) fn new() -> Self {
        Self {
            dirty: true,
            rows: Arc::new(Vec::new()),
            root_icon_path: None,
            cached_root_dir: None,
            cached_dark_mode: true,
        }
    }
}

fn render_cached_icon(
    resolved_icon: Option<&Arc<std::path::Path>>,
    is_dir: bool,
    is_expanded: bool,
    muted: Hsla,
) -> AnyElement {
    if let Some(svg_path) = resolved_icon {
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

impl CodeEditorView {
    /// Ağaç önbelleğini kirli işaretler; bir sonraki çizimde düz liste ve ikonlar tek sefer yenilenir.
    pub(crate) fn invalidate_tree_rows(&self) {
        self.tree_cache.borrow_mut().dirty = true;
    }

    fn collect_tree_rows(&self, dir: &PathBuf, depth: usize, out: &mut Vec<FlatTreeRow>) {
        let Some(entries) = self.dir_cache.get(dir) else {
            return;
        };
        for entry in entries {
            let is_expanded = entry.is_dir && self.expanded_dirs.contains(&entry.path);
            let resolved_icon = self
                .icon_theme
                .as_ref()
                .and_then(|t| {
                    t.resolve_icon(&entry.name, entry.is_dir, is_expanded, self.dark_mode)
                })
                .map(Arc::from);
            let git_badge = if entry.is_dir {
                None
            } else {
                self.git_statuses
                    .get(&entry.path)
                    .map(|s| SharedString::from(s.clone()))
            };
            let label = SharedString::from(entry.name.clone());
            let path = entry.path.clone();
            out.push(FlatTreeRow {
                path: entry.path.clone(),
                name: entry.name.clone(),
                label,
                is_dir: entry.is_dir,
                depth,
                is_expanded,
                is_filtered: false,
                resolved_icon,
                git_badge,
            });
            if is_expanded {
                self.collect_tree_rows(&path, depth + 1, out);
            }
        }
    }

    fn ensure_tree_cache(&self) -> (Arc<Vec<FlatTreeRow>>, Option<Arc<std::path::Path>>) {
        let mut cache = self.tree_cache.borrow_mut();
        if !cache.dirty
            && cache.cached_root_dir == self.root_dir
            && cache.cached_dark_mode == self.dark_mode
        {
            return (Arc::clone(&cache.rows), cache.root_icon_path.clone());
        }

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
                        let resolved_icon = self
                            .icon_theme
                            .as_ref()
                            .and_then(|t| t.resolve_icon(&e.name, e.is_dir, false, self.dark_mode))
                            .map(Arc::from);
                        let git_badge = if e.is_dir {
                            None
                        } else {
                            self.git_statuses
                                .get(&e.path)
                                .map(|s| SharedString::from(s.clone()))
                        };
                        FlatTreeRow {
                            path: e.path.clone(),
                            name: e.name.clone(),
                            label: SharedString::from(rel),
                            is_dir: e.is_dir,
                            depth: 0,
                            is_expanded: false,
                            is_filtered: true,
                            resolved_icon,
                            git_badge,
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

        let root_icon_path = self.root_dir.as_ref().and_then(|root_path| {
            let root_name = root_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| root_path.display().to_string());
            self.icon_theme
                .as_ref()
                .and_then(|t| t.resolve_icon(&root_name, true, true, self.dark_mode))
                .map(Arc::from)
        });

        cache.dirty = false;
        cache.cached_root_dir = self.root_dir.clone();
        cache.cached_dark_mode = self.dark_mode;
        cache.rows = Arc::new(rows);
        cache.root_icon_path = root_icon_path.clone();
        (Arc::clone(&cache.rows), root_icon_path)
    }

    pub(crate) fn render_tree_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let list_active = cx.theme().list_active;
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let warning = cx.theme().warning;
        let sidebar_bg = cx.theme().sidebar;
        let active_path = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.clone());

        let is_filtering = !self.tree_filter_text.trim().is_empty();
        let (rows, root_icon_path) = self.ensure_tree_cache();

        let tree_body: AnyElement = if self.root_dir.is_none() {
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
            let row_count = rows.len();
            let ed_entity = cx.entity().clone();
            let scroll_handle = self.tree_scroll_handle.clone();
            let list = uniform_list("ed-tree-uniform-list", row_count, move |range, _, _| {
                let mut items = Vec::with_capacity(range.len());
                for row_idx in range {
                    let Some(row) = rows.get(row_idx) else {
                        continue;
                    };
                    let path = row.path.clone();
                    let is_dir = row.is_dir;
                    let is_expanded = row.is_expanded;
                    let is_filtered_row = row.is_filtered;
                    let is_selected = active_path.as_ref() == Some(&path);
                    let indent = px((row.depth as f32) * 14. + 6.);
                    let label_text = row.label.clone();
                    let a11y_label = label_text.clone();
                    let git_badge = row.git_badge.clone();
                    let entry_icon =
                        render_cached_icon(row.resolved_icon.as_ref(), is_dir, is_expanded, muted);
                    let ed_menu = ed_entity.clone();
                    let ed_click = ed_entity.clone();
                    let path_menu = path.clone();
                    let name_menu = row.name.clone();

                    items.push(
                        div()
                            .id(SharedString::from(format!("ed-row-{}", row_idx)))
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(28.))
                            .pl(indent)
                            .pr_1()
                            .rounded_sm()
                            .when(is_selected, |el| el.bg(list_active))
                            .context_menu(move |mut menu, _, _| {
                                if is_dir {
                                    let ed_nf = ed_menu.clone();
                                    let ed_nd = ed_menu.clone();
                                    let ed_ren = ed_menu.clone();
                                    let ed_del = ed_menu.clone();
                                    let p_nf = path_menu.clone();
                                    let p_nd = path_menu.clone();
                                    let p_ren = path_menu.clone();
                                    let p_del = path_menu.clone();
                                    let p_copy = path_menu.clone();
                                    let p_rev = path_menu.clone();
                                    let n_ren = name_menu.clone();
                                    let n_del = name_menu.clone();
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
                                    let ed_open = ed_menu.clone();
                                    let ed_diff = ed_menu.clone();
                                    let ed_ren = ed_menu.clone();
                                    let ed_del = ed_menu.clone();
                                    let p_open = path_menu.clone();
                                    let p_diff = path_menu.clone();
                                    let p_ren = path_menu.clone();
                                    let p_del = path_menu.clone();
                                    let p_copy = path_menu.clone();
                                    let p_rev = path_menu.clone();
                                    let n_ren = name_menu.clone();
                                    let n_del = name_menu.clone();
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
                                                        fg
                                                    } else {
                                                        muted
                                                    })
                                                    .child(label_text),
                                            )
                                            .when_some(git_badge, |row_el, badge| {
                                                let badge_color = match badge.as_ref() {
                                                    "A" | "U" => success,
                                                    "D" => danger,
                                                    _ => warning,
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
                                    .on_click(move |ev: &ClickEvent, window, cx| {
                                        let p = path.clone();
                                        let is_double = ev.click_count() >= 2;
                                        ed_click.update(cx, |this, cx| {
                                            if is_dir {
                                                this.toggle_dir(p, cx);
                                            } else if is_double {
                                                this.open_file_in_tab(p, window, cx);
                                            } else {
                                                this.open_file_preview_in_tab(p, window, cx);
                                            }
                                        });
                                    }),
                            ),
                    );
                }
                items
            })
            .size_full()
            .py_1()
            .track_scroll(&scroll_handle);

            div()
                .relative()
                .size_full()
                .min_h_0()
                .child(list)
                .vertical_scrollbar(&scroll_handle)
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
                let root_icon = render_cached_icon(root_icon_path.as_ref(), true, true, muted);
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
                                .text_color(fg)
                                .truncate()
                                .child(root_name),
                        ),
                )
            })
            .child(div().flex_1().min_h_0().w_full().child(tree_body))
    }
}
