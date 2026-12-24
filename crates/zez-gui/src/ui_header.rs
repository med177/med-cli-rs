//! Başlık, CLI önizleme ve dosya eylem çubukları.

use crate::prelude::*;

impl MedCliApp {
    pub(crate) fn render_cli_preview_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = self.cli_preview(cx);
        let preview_copy = preview.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .overflow_hidden()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("$ {}", preview)),
            )
            .child(
                Button::new("copy-cli-cmd")
                    .cursor_pointer()
                    .ghost()
                    .small()
                    .label(self.t("Komutu Kopyala", "Copy Command"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(preview_copy.clone()));
                        let msg = this.t("CLI komutu kopyalandı", "CLI command copied");
                        this.last_status = Some((false, msg.into()));
                        cx.notify();
                    })),
            )
    }

    pub(crate) fn render_file_action_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.last_output_path.clone()?;
        let display = path.display().to_string();
        let open_path = path.clone();
        let reveal_path = path;

        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(format!("Dosya: {}", display)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("open-output-file")
                                .outline()
                                .small()
                                .label("Dosyayı Aç")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.open_with_system(&open_path);
                                })),
                        )
                        .child(
                            Button::new("reveal-output-file")
                                .outline()
                                .small()
                                .label("Klasörde Göster")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.reveal_path(&reveal_path);
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Açık araç sekmelerini gösteren üst çubuk (sekmeli çalışma).
    pub(crate) fn render_tabs_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .w_full()
            .pt_2();
        for &tab in &self.open_tabs {
            let active = tab == self.active_page;
            let show_close = self.open_tabs.len() > 1;
            bar = bar.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if active { cx.theme().primary } else { border })
                    .child(
                        Button::new(SharedString::from(format!("tab-open-{}", tab.id())))
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .label(tab.sidebar_label_for(self.lang))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.switch_page(tab, window, cx);
                            })),
                    )
                    .when(show_close, |el| {
                        el.child(
                            Button::new(SharedString::from(format!("tab-close-{}", tab.id())))
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label("×")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_tabs.retain(|&p| p != tab);
                                    if this.active_page == tab {
                                        if let Some(&next) = this.open_tabs.first() {
                                            this.switch_page(next, window, cx);
                                        }
                                    }
                                    this.persist_config();
                                    cx.notify();
                                })),
                        )
                    }),
            );
        }
        bar.when(self.is_running, |el| {
            el.child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(self.t("Çalışıyor...", "Running...")),
                    )
                    .child(
                        Button::new("cancel-running-task")
                            .cursor_pointer()
                            .danger()
                            .small()
                            .label(self.t("İptal", "Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_flag
                                    .store(true, std::sync::atomic::Ordering::SeqCst);
                                this.is_running = false;
                                this.last_status = Some((
                                    true,
                                    this.t("İptal istendi", "Cancel requested").into(),
                                ));
                                cx.notify();
                            })),
                    ),
            )
        })
    }

    /// Geçerli sayfa için kayıtlı ön ayar (preset) çubuğu.
    pub(crate) fn render_presets_bar(
        &self,
        page: Page,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let page_id = page.id().to_string();
        let matching: Vec<(usize, String)> = self
            .presets
            .iter()
            .enumerate()
            .filter(|(_, p)| p.tool_id == page_id)
            .map(|(i, p)| (i, p.name.clone()))
            .collect();

        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .w_full()
            .child(
                div()
                    .w(px(160.))
                    .child(Input::new(&self.preset_name).small()),
            )
            .child(
                Button::new("preset-save-btn")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label(self.t("Ön Ayar Kaydet", "Save Preset"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let name = this.preset_name.read(cx).value().trim().to_string();
                        if name.is_empty() {
                            return;
                        }
                        let mut fields = std::collections::BTreeMap::new();
                        fields.insert(
                            "rm_target".to_string(),
                            this.roadmap.rm_target.read(cx).value().to_string(),
                        );
                        fields.insert(
                            "rm_secondary".to_string(),
                            this.roadmap.rm_secondary.read(cx).value().to_string(),
                        );
                        fields.insert(
                            "rm_opt1".to_string(),
                            this.roadmap.rm_opt1.read(cx).value().to_string(),
                        );
                        fields.insert(
                            "rm_body".to_string(),
                            this.roadmap.rm_body.read(cx).value().to_string(),
                        );
                        this.presets
                            .retain(|p| !(p.tool_id == page.id() && p.name == name));
                        this.presets.push(zez::SavedPreset {
                            name,
                            tool_id: page.id().to_string(),
                            fields,
                        });
                        this.preset_name
                            .update(cx, |s, cx| s.set_value("", window, cx));
                        this.persist_config();
                        cx.notify();
                    })),
            );

        for (idx, pname) in matching {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new(SharedString::from(format!("preset-load-{}", idx)))
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .label(pname)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(preset) = this.presets.get(idx).cloned() {
                                    if let Some(v) = preset.fields.get("rm_target") {
                                        this.roadmap
                                            .rm_target
                                            .update(cx, |s, cx| s.set_value(v.clone(), window, cx));
                                    }
                                    if let Some(v) = preset.fields.get("rm_secondary") {
                                        this.roadmap
                                            .rm_secondary
                                            .update(cx, |s, cx| s.set_value(v.clone(), window, cx));
                                    }
                                    if let Some(v) = preset.fields.get("rm_opt1") {
                                        this.roadmap
                                            .rm_opt1
                                            .update(cx, |s, cx| s.set_value(v.clone(), window, cx));
                                    }
                                    if let Some(v) = preset.fields.get("rm_body") {
                                        this.roadmap
                                            .rm_body
                                            .update(cx, |s, cx| s.set_value(v.clone(), window, cx));
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("preset-del-{}", idx)))
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .label("×")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if idx < this.presets.len() {
                                    this.presets.remove(idx);
                                    this.persist_config();
                                    cx.notify();
                                }
                            })),
                    ),
            );
        }
        row
    }

    pub(crate) fn render_header(
        &self,
        page: Page,
        is_fav: bool,
        sidebar_collapsed: bool,
        is_split: bool,
        is_compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let layout_btn = Button::new("toggle-layout")
            .cursor_pointer()
            .outline()
            .small()
            .icon(if is_split {
                IconName::Rows2
            } else {
                IconName::Columns2
            })
            .when(!is_compact, |btn| {
                btn.label(if is_split {
                    self.t("Alt Alta", "Stacked")
                } else {
                    self.t("Yan Yana", "Side by Side")
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.split_layout = Some(!is_split);
                cx.notify();
            }));

        div()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(
                        SidebarToggleButton::new()
                            .collapsed(sidebar_collapsed)
                            .accessibility_label("Kenar çubuğunu aç/kapat")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.sidebar_collapsed = Some(!sidebar_collapsed);
                                cx.notify();
                            })),
                    )
                    .when(sidebar_collapsed, |el| {
                        el.child(div().pt(px(2.)).child(app_icon(28.)))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::BOLD).child(
                                if page == Page::Plugins && !self.plugin_manage_mode {
                                    self.plugins_list
                                        .get(self.selected_plugin_idx)
                                        .map(|p| {
                                            p.manifest
                                                .display_name(self.lang == Lang::En)
                                                .to_string()
                                        })
                                        .unwrap_or_else(|| page.title_for(self.lang).to_string())
                                } else if page == Page::Plugins {
                                    self.t("Eklenti Ekle & Yönet", "Add & Manage Plugins")
                                        .to_string()
                                } else {
                                    page.title_for(self.lang).to_string()
                                },
                            ))
                            .child(div().text_sm().text_color(muted).child(
                                if page == Page::Plugins && !self.plugin_manage_mode {
                                    self.plugins_list
                                        .get(self.selected_plugin_idx)
                                        .map(|p| {
                                            p.manifest
                                                .display_description(self.lang == Lang::En)
                                                .to_string()
                                        })
                                        .unwrap_or_else(|| {
                                            page.description_for(self.lang).to_string()
                                        })
                                } else {
                                    page.description_for(self.lang).to_string()
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(sidebar_collapsed, |row| {
                        row.child(
                            Button::new("header-open-palette")
                                .cursor_pointer()
                                .ghost()
                                .small()
                                .label("Ctrl+K")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.palette_open = true;
                                    this.palette_query.update(cx, |s, cx| {
                                        s.set_value("", window, cx);
                                    });
                                    cx.notify();
                                })),
                        )
                    })
                    .child(layout_btn)
                    .child(
                        Button::new("toggle-favorite")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(if is_fav {
                                if is_compact {
                                    "★"
                                } else {
                                    self.t("★ Favoride", "★ Favorited")
                                }
                            } else if is_compact {
                                "☆"
                            } else {
                                self.t("☆ Favorile", "☆ Favorite")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_favorite(page, cx);
                            })),
                    ),
            )
    }
}
