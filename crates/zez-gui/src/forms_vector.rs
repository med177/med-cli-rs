//! Vektör DB ortak yardımcıları, yönetim sekmesi ve sayfa giriş noktaları.

#[allow(unused_imports)]
use gpui_kit::{
    assets::IconName,
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, Textarea},
        label::Label,
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
        switch::Switch,
        text::TextView,
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
#[allow(unused_imports)]
use zez::{
    chunk_text_structured, embed_texts, estimate_chunk_stats, format_chunks_jsonl,
    format_vector_json, format_vector_pretty, list_openai_models, normalize_markdown_display,
    parse_float_vector, parse_points_input, parse_vector_ids, qdrant_collection_info,
    qdrant_create_collection, qdrant_delete_by_source, qdrant_delete_collection,
    qdrant_delete_points, qdrant_get_points, qdrant_ingest_dir, qdrant_ingest_text_ex,
    qdrant_list_collection_names, qdrant_list_collections, qdrant_list_sources,
    qdrant_scroll_points, qdrant_search, qdrant_upsert_points, rag_ask_stream, ChatConfig,
    ChatMessage, EmbeddingConfig, QdrantConfig, VectorDistance,
};

#[allow(unused_imports)]
use crate::{page::Page, MedCliApp, RagChatTurn};

impl MedCliApp {
    pub(crate) fn qdrant_config_from_ui(&self, cx: &App) -> QdrantConfig {
        let url = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_qdrant_url.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_qdrant_key.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        QdrantConfig::new(url, key_opt)
    }

    pub(crate) fn embedding_config_from_ui(&self, cx: &App) -> anyhow::Result<EmbeddingConfig> {
        let url = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_embed_url.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let model = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_embed_model.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_embed_key.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        EmbeddingConfig::new(url, model, key_opt)
    }

    pub(crate) fn chat_config_from_ui(&self, cx: &App) -> anyhow::Result<ChatConfig> {
        let url = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_url.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let model = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_model.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_key.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        ChatConfig::new(url, model, key_opt)
    }

    pub(crate) fn run_async_vector_task<F>(
        &mut self,
        running_label: &'static str,
        ok_label: &'static str,
        err_label: &'static str,
        future_factory: F,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        F: std::future::Future<Output = anyhow::Result<String>> + Send + 'static,
    {
        if self.is_running {
            return;
        }
        self.snapshot_and_persist_vector_settings(cx);
        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((false, running_label.into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { runtime.block_on(future_factory) })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(out) => this.set_output_for_page(target_page, false, ok_label, out, window, cx),
                Err(err) => this.set_output_for_page(
                    target_page,
                    true,
                    err_label,
                    err.to_string(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    #[inline(never)]
    pub(crate) fn vec_btn(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        primary: bool,
        on_action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let running = self.is_running;
        let cursor = if running {
            CursorStyle::Arrow
        } else {
            CursorStyle::PointingHand
        };
        let b = Button::new(id.into())
            .cursor(cursor)
            .small()
            .label(label.into())
            .disabled(running)
            .on_click(cx.listener(move |this, _, window, cx| on_action(this, window, cx)));
        if primary {
            b.primary().into_any_element()
        } else {
            b.outline().into_any_element()
        }
    }

    #[inline(never)]
    pub(crate) fn render_vector_guide_card(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.vec_show_guide {
            return div()
                .flex()
                .items_center()
                .justify_between()
                .px_3()
                .py_1p5()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    Label::new(crate::locales::tr(
                        "quick_start_guide_hidden_ingest_to_verify_to",
                    ))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
                )
                .child(
                    Button::new("vec-show-guide")
                        .cursor_pointer()
                        .ghost()
                        .small()
                        .label(crate::locales::tr("show_guide"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vec_show_guide = true;
                            cx.notify();
                        })),
                )
                .into_any_element();
        }

        let here_lbl = crate::locales::tr("you_are_here");
        let step_row = |id: &'static str,
                        target: Page,
                        badge: &'static str,
                        desc: &'static str,
                        btn_label: &'static str,
                        cx: &mut Context<Self>|
         -> AnyElement {
            let is_here = self.active_page == target;
            let btn = Button::new(id)
                .cursor_pointer()
                .small()
                .label(if is_here { here_lbl } else { btn_label })
                .disabled(is_here)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.switch_page(target, window, cx);
                }));
            let btn_el = if is_here {
                btn.ghost().into_any_element()
            } else {
                btn.outline().into_any_element()
            };
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.))
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(format!("{}  {}", badge, desc)),
                )
                .child(btn_el)
                .into_any_element()
        };

        let steps = vec![
            step_row(
                "vec-guide-step1",
                Page::VectorIngest,
                crate::locales::tr("k_1_ingest_sources"),
                crate::locales::tr("select_a_folder_e_g_notes_ext_md_txt_or_file"),
                crate::locales::tr("go_to_ingest"),
                cx,
            ),
            step_row(
                "vec-guide-step2",
                Page::VectorManage,
                crate::locales::tr("k_2_verify"),
                crate::locales::tr("use_list_collections_and_list_indexed_sources"),
                crate::locales::tr("inspect"),
                cx,
            ),
            step_row(
                "vec-guide-step3",
                Page::VectorChat,
                crate::locales::tr("k_3_rag_chat"),
                crate::locales::tr("click_refresh_models_ollama_to_pick_a_model_e_g"),
                crate::locales::tr("go_to_chat"),
                cx,
            ),
        ];

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        Label::new(crate::locales::tr("vector_db_rag_quick_start_guide"))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Button::new("vec-hide-guide")
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .label(crate::locales::tr("hide"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.vec_show_guide = false;
                                cx.notify();
                            })),
                    ),
            )
            .children(steps)
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::locales::tr(
                        "prerequisite_qdrant_default_http_localhost_6333",
                    )),
            )
            .into_any_element()
    }

    /// Vektör DB sayfası ilk kez açıldığında Ollama modellerini ve Qdrant koleksiyonlarını sessizce çeker.
    pub(crate) fn auto_fetch_vector_metadata(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vec_auto_fetched = true;
        let qcfg = self.qdrant_config_from_ui(cx);
        let chat_url = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_url.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let chat_key = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_key.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let runtime = self.runtime.clone();

        cx.spawn_in(window, async move |this, cx| {
            let (models_res, cols_res) = cx
                .background_executor()
                .spawn(async move {
                    let k_opt = if chat_key.trim().is_empty() {
                        None
                    } else {
                        Some(chat_key.as_str())
                    };
                    let (m, c) = runtime.block_on(async {
                        tokio::join!(
                            list_openai_models(&chat_url, k_opt),
                            qdrant_list_collection_names(&qcfg),
                        )
                    });
                    (m, c)
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(models) = models_res {
                    let is_embed_model = |m: &str| {
                        let l = m.to_ascii_lowercase();
                        l.contains("embed") || l.contains("bge")
                    };
                    let matches_model = |installed: &str, wanted: &str| {
                        installed == wanted
                            || installed.starts_with(&format!("{}:", wanted))
                            || wanted.starts_with(&format!("{}:", installed))
                    };
                    let find_preferred = |prefs: &[&str],
                                          fallback: fn(&str) -> bool|
                     -> Option<String> {
                        for pref in prefs {
                            if let Some(found) = models.iter().find(|m| matches_model(m, pref)) {
                                return Some(found.clone());
                            }
                        }
                        models.iter().find(|m| fallback(m)).cloned()
                    };

                    let cur_chat = this
                        .vec_forms
                        .as_deref()
                        .map(|f| f.vec_chat_model.read(cx).value())
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let cur_embed = this
                        .vec_forms
                        .as_deref()
                        .map(|f| f.vec_embed_model.read(cx).value())
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let mut changed = false;

                    // Kurulu listede yoksa veya boşsa tercih edilen sohbet modelini seç
                    if !models.is_empty() && !models.iter().any(|m| matches_model(m, &cur_chat)) {
                        if let Some(best_chat) = find_preferred(
                            &["qwen2.5:7b", "gemma3:4b", "qwen2.5:3b", "gpt-oss:latest"],
                            |m| {
                                let l = m.to_ascii_lowercase();
                                !l.contains("embed") && !l.contains("bge")
                            },
                        ) {
                            if let Some(ent) =
                                this.vec_forms.as_deref().map(|f| f.vec_chat_model.clone())
                            {
                                ent.update(cx, |st, cx| {
                                    st.set_value(best_chat, window, cx);
                                });
                            }
                            changed = true;
                        }
                    }

                    // Kurulu listede yoksa veya boşsa tercih edilen embedding modelini seç
                    if !models.is_empty() && !models.iter().any(|m| matches_model(m, &cur_embed)) {
                        if let Some(best_emb) = find_preferred(
                            &[
                                "bge-m3:latest",
                                "bge-m3",
                                "nomic-embed-text:latest",
                                "nomic-embed-text",
                            ],
                            is_embed_model,
                        ) {
                            if let Some(ent) =
                                this.vec_forms.as_deref().map(|f| f.vec_embed_model.clone())
                            {
                                ent.update(cx, |st, cx| {
                                    st.set_value(best_emb, window, cx);
                                });
                            }
                            changed = true;
                        }
                    }

                    if changed {
                        this.snapshot_and_persist_vector_settings(cx);
                    }
                    this.vec_available_models = models;
                }
                if let Ok(cols) = cols_res {
                    let cur_col = this
                        .vec_forms
                        .as_deref()
                        .map(|f| f.vec_collection.read(cx).value())
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    if !cols.is_empty() && !cols.contains(&cur_col) {
                        let v = cols[0].clone();
                        if let Some(ent) =
                            this.vec_forms.as_deref().map(|f| f.vec_collection.clone())
                        {
                            ent.update(cx, |st, cx| {
                                st.set_value(v, window, cx);
                            });
                        }
                    }
                    this.vec_available_collections = cols;
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_string_dropdown(
        &self,
        id: &'static str,
        label: &'static str,
        current: String,
        items: Vec<String>,
        empty_hint: &'static str,
        on_select: impl Fn(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let weak = cx.entity().downgrade();
        let on_select = std::rc::Rc::new(on_select);
        let btn_label = if current.trim().is_empty() {
            "Seçin...".to_string()
        } else {
            current.clone()
        };

        let trigger = Button::new(id)
            .cursor_pointer()
            .outline()
            .small()
            .w_full()
            .justify_start()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_start()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .child(Icon::new(IconName::ChevronDown).small())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_left()
                            .child(btn_label),
                    ),
            )
            .dropdown_menu(move |mut menu, _, _| {
                if items.is_empty() {
                    return menu.item(PopupMenuItem::label(empty_hint));
                }
                for item in &items {
                    let is_active = item == &current;
                    let val = item.clone();
                    let weak_c = weak.clone();
                    let cb = on_select.clone();
                    menu = menu.item(
                        PopupMenuItem::new(item.clone())
                            .checked(is_active)
                            .on_click(move |_, _window, cx| {
                                let v = val.clone();
                                let cb = cb.clone();
                                let _ = weak_c.update_in(cx, |this, window, cx| {
                                    cb(this, v, window, cx);
                                    this.snapshot_and_persist_vector_settings(cx);
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            });

        self.form_field(label, trigger, cx).into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_vector_source_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.vec_sources.is_empty() {
            return None;
        }
        let mut chips: Vec<AnyElement> = Vec::with_capacity(self.vec_sources.len() + 1);
        let all_active = self.vec_source_filter.is_none();
        let all_btn = Button::new("vec-src-chip-all")
            .cursor_pointer()
            .small()
            .label(crate::locales::tr("all"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.vec_source_filter = None;
                cx.notify();
            }));
        chips.push(if all_active {
            all_btn.primary().into_any_element()
        } else {
            all_btn.ghost().into_any_element()
        });
        for (i, src) in self.vec_sources.iter().take(10).enumerate() {
            let s_val = src.source.clone();
            let active = self.vec_source_filter.as_deref() == Some(src.source.as_str());
            let b = Button::new(SharedString::from(format!("vec-src-chip-{}", i)))
                .cursor_pointer()
                .small()
                .label(format!("{} ({})", src.source, src.chunk_count))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.vec_source_filter = Some(s_val.clone());
                    cx.notify();
                }));
            chips.push(if active {
                b.primary().into_any_element()
            } else {
                b.ghost().into_any_element()
            });
        }
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(
                    Label::new(crate::locales::tr("source_filter"))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
                .children(chips)
                .into_any_element(),
        )
    }

    #[inline(never)]

    pub(crate) fn render_vector_manage_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_vec_forms) = self.vec_forms.as_deref() else {
            return div().into_any_element();
        };
        let col_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .max_w(px(340.))
                    .child(self.form_field(
                        "qdrant_url",
                        Input::new(&_vec_forms.vec_qdrant_url),
                        cx,
                    )),
            )
            .child(div().w(px(160.)).child(self.form_field(
                crate::locales::tr("collection_2"),
                Input::new(&_vec_forms.vec_collection),
                cx,
            )))
            .child(div().w(px(96.)).child(self.form_field(
                crate::locales::tr("size_2"),
                Input::new(&_vec_forms.vec_size),
                cx,
            )));

        let col_btns = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.vec_btn(
                "vec-list-cols",
                crate::locales::tr("list_collections"),
                false,
                Self::action_vec_list_collections,
                cx,
            ))
            .child(self.vec_btn(
                "vec-col-info",
                crate::locales::tr("info"),
                false,
                Self::action_vec_collection_info,
                cx,
            ))
            .child(self.vec_btn(
                "vec-create-col",
                crate::locales::tr("create"),
                false,
                Self::action_vec_create_collection,
                cx,
            ))
            .child(self.vec_btn(
                "vec-delete-col",
                crate::locales::tr("delete_collection"),
                false,
                Self::action_vec_delete_collection,
                cx,
            ))
            .child(self.vec_btn(
                "vec-list-sources",
                crate::locales::tr("list_indexed_sources"),
                true,
                Self::action_vec_refresh_sources,
                cx,
            ));

        let mut source_rows: Vec<AnyElement> = Vec::new();
        if self.vec_sources.is_empty() {
            source_rows.push(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::locales::tr("source_list_has_not_been_fetched_yet"))
                    .into_any_element(),
            );
        } else {
            for (i, src) in self.vec_sources.iter().enumerate() {
                let s_filter = src.source.clone();
                let s_del = src.source.clone();
                source_rows.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(cx.theme().border)
                        .child(
                            div()
                                .text_xs()
                                .child(format!("{}  ({} parça)", src.source, src.chunk_count)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(
                                    Button::new(SharedString::from(format!("vec-use-src-{}", i)))
                                        .cursor_pointer()
                                        .ghost()
                                        .small()
                                        .label(crate::locales::tr("filter_in_chat"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.vec_source_filter = Some(s_filter.clone());
                                            this.switch_page(Page::VectorChat, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("vec-del-src-{}", i)))
                                        .cursor_pointer()
                                        .outline()
                                        .small()
                                        .label(crate::locales::tr("delete"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.action_vec_delete_source_named(
                                                s_del.clone(),
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }

        let sources_box = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                Label::new(crate::locales::tr("sources_in_collection"))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(source_rows);

        let crud_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.form_field(
                crate::locales::tr("point_ids_comma_separated_2"),
                Input::new(&_vec_forms.vec_ids),
                cx,
            ))
            .child(self.form_field(
                crate::locales::tr("qdrant_filter_json_optional"),
                Input::new(&_vec_forms.vec_filter),
                cx,
            ))
            .child(self.textarea_with_file(
                "load-vec-crud",
                crate::locales::tr("raw_json_jsonl_point_data_or_vector_0_1_0_2_2"),
                &_vec_forms.vec_input,
                px(110.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.vec_btn(
                        "vec-upsert",
                        "Upsert (JSON/JSONL)",
                        true,
                        Self::action_vec_upsert,
                        cx,
                    ))
                    .child(self.vec_btn("vec-get", "Get (ID)", false, Self::action_vec_get, cx))
                    .child(self.vec_btn("vec-scroll", "Scroll", false, Self::action_vec_scroll, cx))
                    .child(self.vec_btn(
                        "vec-search-vec",
                        crate::locales::tr("vector_search"),
                        false,
                        Self::action_vec_search_vector,
                        cx,
                    ))
                    .child(self.vec_btn(
                        "vec-delete-pts",
                        crate::locales::tr("delete_points_id"),
                        false,
                        Self::action_vec_delete_points,
                        cx,
                    )),
            );

        let rows: Vec<AnyElement> = vec![
            col_row.into_any_element(),
            col_btns.into_any_element(),
            sources_box.into_any_element(),
            crud_box.into_any_element(),
        ];

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_vector_chat_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = vec![
            self.render_vector_guide_card(cx),
            self.render_vector_chat_tab(cx),
        ];
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_vector_ingest_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = vec![
            self.render_vector_guide_card(cx),
            self.render_vector_ingest_tab(cx),
        ];
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_vector_manage_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = vec![
            self.render_vector_guide_card(cx),
            self.render_vector_manage_tab(cx),
        ];
        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    // --- Aksiyonlar ---

    pub(crate) fn action_vec_refresh_collections(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((false, "Koleksiyonlar alınıyor...".into()));
        cx.notify();
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { runtime.block_on(qdrant_list_collection_names(&qcfg)) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match res {
                Ok(names) => {
                    let msg = format!(
                        "Bulunan koleksiyonlar ({}):\n{}",
                        names.len(),
                        names.join("\n")
                    );
                    this.vec_available_collections = names;
                    this.set_output_for_page(target_page, false, "Koleksiyonlar", msg, window, cx);
                }
                Err(err) => this.set_output_for_page(
                    target_page,
                    true,
                    "Qdrant Hatası",
                    err.to_string(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    pub(crate) fn action_vec_refresh_models(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let url = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_url.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let key = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_chat_key.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((false, "Modeller alınıyor...".into()));
        cx.notify();
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let k_opt = if key.trim().is_empty() {
                        None
                    } else {
                        Some(key.as_str())
                    };
                    runtime.block_on(list_openai_models(&url, k_opt))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match res {
                Ok(models) => {
                    let msg = format!(
                        "Kullanılabilir modeller ({}):\n{}",
                        models.len(),
                        models.join("\n")
                    );
                    this.vec_available_models = models;
                    this.set_output_for_page(target_page, false, "Modeller", msg, window, cx);
                }
                Err(err) => this.set_output_for_page(
                    target_page,
                    true,
                    "Model API Hatası",
                    err.to_string(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    pub(crate) fn action_vec_refresh_sources(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((false, "Kaynaklar taranıyor...".into()));
        cx.notify();
        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { runtime.block_on(qdrant_list_sources(&qcfg, &col, 5000)) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match res {
                Ok(sources) => {
                    let lines: Vec<String> = sources
                        .iter()
                        .map(|s| format!("- {} ({} parça)", s.source, s.chunk_count))
                        .collect();
                    let msg = if lines.is_empty() {
                        "Koleksiyonda kayıtlı kaynak yok.".to_string()
                    } else {
                        format!("Yüklü kaynaklar ({}):\n{}", lines.len(), lines.join("\n"))
                    };
                    this.vec_sources = sources;
                    this.set_output_for_page(target_page, false, "Kaynaklar", msg, window, cx);
                }
                Err(err) => this.set_output_for_page(
                    target_page,
                    true,
                    "Kaynak Hatası",
                    err.to_string(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    pub(crate) fn action_vec_delete_source_named(
        &mut self,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((false, "Kaynak siliniyor...".into()));
        cx.notify();
        let runtime = self.runtime.clone();
        let src_clone = source.clone();
        cx.spawn_in(window, async move |this, cx| {
            let res =
                cx.background_executor()
                    .spawn(async move {
                        runtime.block_on(qdrant_delete_by_source(&qcfg, &col, &src_clone))
                    })
                    .await;
            let _ = this.update_in(cx, |this, window, cx| match res {
                Ok(val) => {
                    this.vec_sources.retain(|s| s.source != source);
                    if this.vec_source_filter.as_deref() == Some(source.as_str()) {
                        this.vec_source_filter = None;
                    }
                    let txt = format_vector_json(&val).unwrap_or_default();
                    this.set_output_for_page(target_page, false, "Kaynak Silindi", txt, window, cx);
                }
                Err(err) => this.set_output_for_page(
                    target_page,
                    true,
                    "Silme Hatası",
                    err.to_string(),
                    window,
                    cx,
                ),
            });
        })
        .detach();
    }

    pub(crate) fn action_vec_list_collections(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let qcfg = self.qdrant_config_from_ui(cx);
        self.run_async_vector_task(
            "Koleksiyonlar alınıyor...",
            "Koleksiyonlar",
            "Qdrant Hatası",
            async move { format_vector_json(&qdrant_list_collections(&qcfg).await?) },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_collection_info(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Bilgi alınıyor...",
            "Koleksiyon Bilgisi",
            "Qdrant Hatası",
            async move { format_vector_json(&qdrant_collection_info(&qcfg, &col).await?) },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_create_collection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let size = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_size.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse::<usize>()
            .unwrap_or(0);
        let dist = self.vec_distance;
        self.run_async_vector_task(
            "Koleksiyon oluşturuluyor...",
            "Oluşturuldu",
            "Oluşturma Hatası",
            async move {
                format_vector_json(&qdrant_create_collection(&qcfg, &col, size, dist).await?)
            },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_delete_collection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Koleksiyon siliniyor...",
            "Silindi",
            "Silme Hatası",
            async move { format_vector_json(&qdrant_delete_collection(&qcfg, &col).await?) },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_upsert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let raw = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Noktalar yazılıyor...",
            "Yazıldı",
            "Upsert Hatası",
            async move {
                let points = parse_points_input(&raw)?;
                let count = qdrant_upsert_points(&qcfg, &col, &points, 100).await?;
                Ok(format!("✓ {} koleksiyonuna {} nokta yazıldı.", col, count))
            },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_get(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let ids_raw = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_ids.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Noktalar okunuyor...",
            "Okundu",
            "Okuma Hatası",
            async move {
                let ids = parse_vector_ids(&ids_raw)?;
                format_vector_json(&qdrant_get_points(&qcfg, &col, &ids, false).await?)
            },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let limit = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_limit.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse::<usize>()
            .unwrap_or(10);
        let filter = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_filter.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Kayıtlar listeleniyor...",
            "Scroll",
            "Scroll Hatası",
            async move {
                let f_opt = if filter.trim().is_empty() {
                    None
                } else {
                    Some(filter.as_str())
                };
                format_vector_json(
                    &qdrant_scroll_points(&qcfg, &col, limit, None, f_opt, false).await?,
                )
            },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_delete_points(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let ids_raw = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_ids.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Noktalar siliniyor...",
            "Silindi",
            "Silme Hatası",
            async move {
                let ids = parse_vector_ids(&ids_raw)?;
                format_vector_json(&qdrant_delete_points(&qcfg, &col, &ids).await?)
            },
            window,
            cx,
        );
    }

    pub(crate) fn action_vec_search_vector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_collection.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let vec_raw = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let limit = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_limit.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse::<usize>()
            .unwrap_or(5);
        let filter = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_filter.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.run_async_vector_task(
            "Vektör aranıyor...",
            "Arama Sonucu",
            "Arama Hatası",
            async move {
                let vec = parse_float_vector(&vec_raw)?;
                let f_opt = if filter.trim().is_empty() {
                    None
                } else {
                    Some(filter.as_str())
                };
                format_vector_json(&qdrant_search(&qcfg, &col, &vec, limit, f_opt, false).await?)
            },
            window,
            cx,
        );
    }
}
