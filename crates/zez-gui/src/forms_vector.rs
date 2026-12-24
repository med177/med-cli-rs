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

use crate::{page::Page, MedCliApp, RagChatTurn};

impl MedCliApp {
    fn qdrant_config_from_ui(&self, cx: &App) -> QdrantConfig {
        let url = self.vec_qdrant_url.read(cx).value().to_string();
        let key = self.vec_qdrant_key.read(cx).value().to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        QdrantConfig::new(url, key_opt)
    }

    fn embedding_config_from_ui(&self, cx: &App) -> anyhow::Result<EmbeddingConfig> {
        let url = self.vec_embed_url.read(cx).value().to_string();
        let model = self.vec_embed_model.read(cx).value().to_string();
        let key = self.vec_embed_key.read(cx).value().to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        EmbeddingConfig::new(url, model, key_opt)
    }

    fn chat_config_from_ui(&self, cx: &App) -> anyhow::Result<ChatConfig> {
        let url = self.vec_chat_url.read(cx).value().to_string();
        let model = self.vec_chat_model.read(cx).value().to_string();
        let key = self.vec_chat_key.read(cx).value().to_string();
        let key_opt = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
        ChatConfig::new(url, model, key_opt)
    }

    fn run_async_vector_task<F>(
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
    fn vec_btn(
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
    fn render_vector_guide_card(&self, cx: &mut Context<Self>) -> AnyElement {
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
                    Label::new(self.t(
                        "Hızlı Kullanım Rehberi gizli (İndeksle → Kontrol Et → RAG Sohbet)",
                        "Quick-Start Guide hidden (Ingest → Verify → RAG Chat)",
                    ))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
                )
                .child(
                    Button::new("vec-show-guide")
                        .cursor_pointer()
                        .ghost()
                        .small()
                        .label(self.t("Rehberi Göster", "Show Guide"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vec_show_guide = true;
                            cx.notify();
                        })),
                )
                .into_any_element();
        }

        let here_lbl = self.t("Buradasınız", "You are here");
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
                self.t("1) Kaynak Yükle:", "1) Ingest Sources:"),
                self.t(
                    "Bir klasör (ör. ./notlar/, uzantı: md,txt) veya dosya seçin; 'Kaynak Adı' verip 'Klasörü İndeksle' ya da 'Metni Yükle (Ingest)' deyin. (Embedding: bge-m3)",
                    "Select a folder (e.g. ./notes/, ext: md,txt) or file; set a 'Source Name' and click 'Index Folder' or 'Ingest Text'. (Embedding: bge-m3)",
                ),
                self.t("İndeksle'ye Git", "Go to Ingest"),
                cx,
            ),
            step_row(
                "vec-guide-step2",
                Page::VectorManage,
                self.t("2) Kontrol Et:", "2) Verify:"),
                self.t(
                    "'Koleksiyonları Listele' ve 'Yüklü Kaynakları Listele' ile dosyalarınızın kaç parça (chunk) olarak kaydedildiğini doğrulayın; eski dosyayı tek tıkla silin.",
                    "Use 'List Collections' and 'List Indexed Sources' to verify chunk counts; remove outdated files in one click.",
                ),
                self.t("Kontrol Et", "Inspect"),
                cx,
            ),
            step_row(
                "vec-guide-step3",
                Page::VectorChat,
                self.t("3) RAG Sohbet:", "3) RAG Chat:"),
                self.t(
                    "'Modelleri Yenile (Ollama)' ile modelinizi (ör. qwen2.5:7b) seçin, isterseniz bir kaynak filtreleyin ve sorunuzu yazıp 'Gönder (RAG Sor)' deyin. Örnek: \"Bu notlara göre restart sırası nedir?\"",
                    "Click 'Refresh Models (Ollama)' to pick a model (e.g. qwen2.5:7b), optionally filter a source, type a question, and click 'Send (RAG Ask)'.",
                ),
                self.t("Sohbete Git", "Go to Chat"),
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
                        Label::new(self.t(
                            "Örneklerle Vektör DB (RAG) Kullanım Rehberi",
                            "Vector DB (RAG) Quick-Start Guide",
                        ))
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        Button::new("vec-hide-guide")
                            .cursor_pointer()
                            .ghost()
                            .small()
                            .label(self.t("Gizle", "Hide"))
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
                    .child(self.t(
                        "Ön koşul: Qdrant (varsayılan http://localhost:6333) ve OpenAI uyumlu embedding/chat sunucusu (ör. Ollama http://localhost:11434) çalışıyor olmalı. Ayarlarınız otomatik kaydedilir.",
                        "Prerequisite: Qdrant (default http://localhost:6333) and an OpenAI-compatible embedding/chat server (e.g. Ollama http://localhost:11434) must be running. Settings are saved automatically.",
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
        let chat_url = self.vec_chat_url.read(cx).value().to_string();
        let chat_key = self.vec_chat_key.read(cx).value().to_string();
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
                    let m = runtime.block_on(list_openai_models(&chat_url, k_opt));
                    let c = runtime.block_on(qdrant_list_collection_names(&qcfg));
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

                    let cur_chat = this.vec_chat_model.read(cx).value().trim().to_string();
                    let cur_embed = this.vec_embed_model.read(cx).value().trim().to_string();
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
                            this.vec_chat_model.update(cx, |st, cx| {
                                st.set_value(best_chat, window, cx);
                            });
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
                            this.vec_embed_model.update(cx, |st, cx| {
                                st.set_value(best_emb, window, cx);
                            });
                            changed = true;
                        }
                    }

                    if changed {
                        this.snapshot_and_persist_vector_settings(cx);
                    }
                    this.vec_available_models = models;
                }
                if let Ok(cols) = cols_res {
                    let cur_col = this.vec_collection.read(cx).value().trim().to_string();
                    if !cols.is_empty() && !cols.contains(&cur_col) {
                        let v = cols[0].clone();
                        this.vec_collection.update(cx, |st, cx| {
                            st.set_value(v, window, cx);
                        });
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
    fn render_string_dropdown(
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
    fn render_vector_source_chips(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.vec_sources.is_empty() {
            return None;
        }
        let mut chips: Vec<AnyElement> = Vec::with_capacity(self.vec_sources.len() + 1);
        let all_active = self.vec_source_filter.is_none();
        let all_btn = Button::new("vec-src-chip-all")
            .cursor_pointer()
            .small()
            .label(self.t("Tümü", "All"))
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
                    Label::new(self.t("Kaynak filtresi:", "Source filter:"))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
                .children(chips)
                .into_any_element(),
        )
    }

    #[inline(never)]
    fn render_chat_bubble(
        &self,
        turn_idx: usize,
        turn: &RagChatTurn,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_dark = self.dark_mode;
        let bg = if turn.is_user {
            if is_dark {
                hsla(0.58, 0.45, 0.22, 1.0)
            } else {
                hsla(0.58, 0.65, 0.92, 1.0)
            }
        } else if is_dark {
            hsla(0.0, 0.0, 0.16, 1.0)
        } else {
            hsla(0.0, 0.0, 0.96, 1.0)
        };

        let header_text = if turn.is_user {
            "Sen".to_string()
        } else {
            let mut h = "AI".to_string();
            if let Some(ref m) = turn.model {
                h.push_str(&format!(" ({})", m));
            }
            if let Some(ms) = turn.elapsed_ms {
                h.push_str(&format!(" • {} ms", ms));
            }
            if !turn.hits.is_empty() {
                h.push_str(&format!(" • {} kaynak", turn.hits.len()));
            }
            h
        };

        let mut source_cards: Vec<AnyElement> = Vec::with_capacity(turn.hits.len());
        for hit in &turn.hits {
            let heading = hit
                .heading
                .as_deref()
                .map(|s| format!(" | {}", s))
                .unwrap_or_default();
            let preview: String = hit.text.chars().take(120).collect();
            let suffix = if hit.text.chars().count() > 120 {
                "..."
            } else {
                ""
            };
            source_cards.push(
                div()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "[Kaynak {}] {} • skor: {:.3}{}\n{}{}",
                        hit.rank, hit.source, hit.score, heading, preview, suffix
                    ))
                    .into_any_element(),
            );
        }

        div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .bg(bg)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(header_text),
            )
            .child(if turn.is_user {
                div()
                    .w_full()
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(turn.text.clone())
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .text_sm()
                    .child(
                        TextView::markdown(
                            SharedString::from(format!("vec-chat-md-{}", turn_idx)),
                            normalize_markdown_display(&turn.text),
                        )
                        .selectable(true),
                    )
                    .into_any_element()
            })
            .when(!source_cards.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pt_1()
                        .children(source_cards),
                )
            })
            .into_any_element()
    }

    #[inline(never)]
    fn render_vector_chat_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let cur_col = self.vec_collection.read(cx).value().trim().to_string();
        let cur_model = self.vec_chat_model.read(cx).value().trim().to_string();
        let cols = self.vec_available_collections.clone();
        let models = self.vec_available_models.clone();

        let col_dd = self.render_string_dropdown(
            "vec-col-dd",
            self.t("Koleksiyon", "Collection"),
            cur_col,
            cols,
            self.t(
                "Önce 'Koleksiyonları Yenile' tıklayın",
                "Click 'Refresh Collections' first",
            ),
            |this, val, window, cx| {
                this.vec_collection.update(cx, |st, cx| {
                    st.set_value(val, window, cx);
                });
                this.vec_source_filter = None;
            },
            cx,
        );
        let model_dd = self.render_string_dropdown(
            "vec-chat-model-dd",
            self.t("Sohbet Modeli", "Chat Model"),
            cur_model,
            models,
            self.t(
                "Önce 'Modelleri Yenile' tıklayın",
                "Click 'Refresh Models' first",
            ),
            |this, val, window, cx| {
                this.vec_chat_model.update(cx, |st, cx| {
                    st.set_value(val, window, cx);
                });
            },
            cx,
        );

        let top_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(div().w(px(150.)).child(col_dd))
            .child(div().w(px(210.)).child(model_dd))
            .child(div().w(px(72.)).child(self.form_field(
                "Top-K",
                Input::new(&self.vec_limit),
                cx,
            )))
            .child(div().w(px(86.)).child(self.form_field(
                self.t("Min Skor", "Min Score"),
                Input::new(&self.vec_min_score),
                cx,
            )));

        let refresh_row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.vec_btn(
                "vec-refresh-cols",
                self.t("Koleksiyonları Yenile", "Refresh Collections"),
                false,
                Self::action_vec_refresh_collections,
                cx,
            ))
            .child(self.vec_btn(
                "vec-refresh-models",
                self.t("Modelleri Yenile (Ollama)", "Refresh Models (Ollama)"),
                false,
                Self::action_vec_refresh_models,
                cx,
            ))
            .child(self.vec_btn(
                "vec-refresh-sources",
                self.t("Kaynakları Yenile", "Refresh Sources"),
                false,
                Self::action_vec_refresh_sources,
                cx,
            ));

        let bubbles: Vec<AnyElement> = if self.vec_chat_history.is_empty() {
            vec![div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .p_3()
                .child(self.t(
                    "Henüz sohbet mesajı yok. Bir soru yazıp 'Gönder (RAG Sor)' ile seçili Qdrant koleksiyonundaki kaynakları kullanarak yerel/uzak AI modelden kaynak atıflı yanıt alabilirsiniz.",
                    "No chat messages yet. Type a question and click 'Send (RAG Ask)' to query your selected Qdrant collection and get cited answers from your local/remote AI model.",
                ))
                .into_any_element()]
        } else {
            self.vec_chat_history
                .iter()
                .enumerate()
                .map(|(i, t)| self.render_chat_bubble(i, t, cx))
                .collect()
        };

        let chat_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .h(px(320.))
            .overflow_y_scrollbar()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .children(bubbles);

        let action_row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.vec_btn(
                "vec-rag-send",
                if self.is_running {
                    self.t("Yanıt bekleniyor...", "Waiting for reply...")
                } else {
                    self.t("Gönder (RAG Sor)", "Send (RAG Ask)")
                },
                true,
                Self::action_vec_rag_ask,
                cx,
            ))
            .child(self.vec_btn(
                "vec-rag-context",
                self.t("Bağlamı Hazırla (Prompt)", "Build Context (Prompt)"),
                false,
                Self::action_vec_rag_context_only,
                cx,
            ))
            .child(self.vec_btn(
                "vec-copy-context",
                self.t("Son Bağlamı Kopyala", "Copy Last Context"),
                false,
                Self::action_vec_copy_last_context,
                cx,
            ))
            .child(self.vec_btn(
                "vec-clear-chat",
                self.t("Sohbeti Temizle", "Clear Chat"),
                false,
                Self::action_vec_clear_chat,
                cx,
            ));

        let mut rows: Vec<AnyElement> =
            vec![top_row.into_any_element(), refresh_row.into_any_element()];
        if let Some(s) = self.render_vector_source_chips(cx) {
            rows.push(s);
        }
        rows.push(chat_box.into_any_element());
        rows.push(
            self.form_field(
                self.t(
                    "Soru (seçili kaynaklarla AI'ye sor)",
                    "Question (ask AI using selected sources)",
                ),
                Textarea::new(&self.vec_question).h(px(76.)),
                cx,
            )
            .into_any_element(),
        );
        rows.push(action_row.into_any_element());

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    #[inline(never)]
    fn render_vector_distance_btn(
        &self,
        dist: VectorDistance,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.vec_distance == dist;
        let btn = Button::new(id)
            .cursor_pointer()
            .small()
            .label(dist.as_str())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.vec_distance = dist;
                cx.notify();
            }));
        if active {
            btn.primary().into_any_element()
        } else {
            btn.outline().into_any_element()
        }
    }

    #[inline(never)]
    fn render_vector_ingest_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let cur_embed = self.vec_embed_model.read(cx).value().trim().to_string();
        let embed_models = self.vec_available_models.clone();
        let embed_dd = self.render_string_dropdown(
            "vec-embed-model-dd",
            "Embedding Model",
            cur_embed,
            embed_models,
            "Modelleri Yenile (Ollama)",
            |this, val, window, cx| {
                this.vec_embed_model.update(cx, |st, cx| {
                    st.set_value(val, window, cx);
                });
            },
            cx,
        );
        let conn_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .max_w(px(340.))
                    .child(self.form_field("Qdrant URL", Input::new(&self.vec_qdrant_url), cx)),
            )
            .child(div().w(px(140.)).child(self.form_field(
                self.t("Koleksiyon", "Collection"),
                Input::new(&self.vec_collection),
                cx,
            )))
            .child(div().w(px(185.)).child(embed_dd))
            .child(self.vec_btn(
                "vec-ingest-refresh-models",
                self.t("Modelleri Yenile", "Refresh Models"),
                false,
                Self::action_vec_refresh_models,
                cx,
            ));

        let url_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(div().flex_1().min_w(px(280.)).child(self.form_field(
                "Embedding URL",
                Input::new(&self.vec_embed_url),
                cx,
            )))
            .child(div().flex_1().min_w(px(280.)).child(self.form_field(
                "Chat URL",
                Input::new(&self.vec_chat_url),
                cx,
            )));

        let key_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(260.))
                    .child(self.form_field("Qdrant API Key", Input::new(&self.vec_qdrant_key), cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(260.))
                    .child(self.form_field("Embedding Key", Input::new(&self.vec_embed_key), cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .max_w(px(260.))
                    .child(self.form_field("Chat API Key", Input::new(&self.vec_chat_key), cx)),
            );

        let dist_buttons = vec![
            self.render_vector_distance_btn(VectorDistance::Cosine, "vec-dist-cosine", cx),
            self.render_vector_distance_btn(VectorDistance::Dot, "vec-dist-dot", cx),
            self.render_vector_distance_btn(VectorDistance::Euclid, "vec-dist-euclid", cx),
        ];
        let params_row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(div().w(px(96.)).child(self.form_field(
                "Chunk Size",
                Input::new(&self.vec_chunk_size),
                cx,
            )))
            .child(div().w(px(86.)).child(self.form_field(
                "Overlap",
                Input::new(&self.vec_overlap),
                cx,
            )))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(Label::new(self.t("Mesafe", "Distance")).text_sm())
                    .child(div().flex().gap_1().children(dist_buttons)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pb_1()
                    .child(
                        Switch::new("vec-replace-src")
                            .cursor_pointer()
                            .checked(self.vec_replace_source)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.vec_replace_source = *checked;
                                this.snapshot_and_persist_vector_settings(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Label::new(self.t("Eski kaynağı güncelle", "Replace existing source"))
                            .text_xs(),
                    ),
            );

        let dir_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                Label::new(self.t(
                    "Toplu Klasör İndeksleme (target, node_modules, .git atlanır)",
                    "Batch Folder Indexing (skips target, node_modules, .git)",
                ))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD),
            )
            .child(self.path_field(
                "pick-vec-ingest-dir",
                self.t("Klasör Yolu", "Folder Path"),
                &self.vec_ingest_dir,
                true,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_2()
                    .child(div().flex_1().min_w(px(200.)).child(self.form_field(
                        self.t("Uzantılar (virgülle)", "Extensions (comma-separated)"),
                        Input::new(&self.vec_extensions),
                        cx,
                    )))
                    .child(self.vec_btn(
                        "vec-ingest-dir",
                        self.t("Klasörü İndeksle", "Index Folder"),
                        true,
                        Self::action_vec_ingest_dir,
                        cx,
                    )),
            );

        let single_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.form_field(
                self.t(
                    "Kaynak Adı (ör. mimari.md — güncelleme/filtre için)",
                    "Source Name (e.g. architecture.md — for updates/filtering)",
                ),
                Input::new(&self.vec_ids),
                cx,
            ))
            .child(self.textarea_with_file(
                "load-vec-input",
                self.t("Metin (veya dosya yükle)", "Text (or load from file)"),
                &self.vec_input,
                px(130.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.vec_btn(
                        "vec-chunk",
                        self.t("Chunk Önizle (Çevrimdışı)", "Preview Chunks (Offline)"),
                        false,
                        Self::action_vec_chunk,
                        cx,
                    ))
                    .child(self.vec_btn(
                        "vec-ingest",
                        self.t("Metni Yükle (Ingest)", "Ingest Text"),
                        true,
                        Self::action_vec_ingest,
                        cx,
                    ))
                    .child(self.vec_btn(
                        "vec-embed",
                        self.t("Sadece Embedding Üret", "Generate Embeddings Only"),
                        false,
                        Self::action_vec_embed,
                        cx,
                    )),
            );

        let rows: Vec<AnyElement> = vec![
            conn_row.into_any_element(),
            url_row.into_any_element(),
            key_row.into_any_element(),
            params_row.into_any_element(),
            dir_row.into_any_element(),
            single_row.into_any_element(),
        ];

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
            .into_any_element()
    }

    #[inline(never)]
    fn render_vector_manage_tab(&self, cx: &mut Context<Self>) -> AnyElement {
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
                    .child(self.form_field("Qdrant URL", Input::new(&self.vec_qdrant_url), cx)),
            )
            .child(div().w(px(160.)).child(self.form_field(
                self.t("Koleksiyon", "Collection"),
                Input::new(&self.vec_collection),
                cx,
            )))
            .child(div().w(px(96.)).child(self.form_field(
                self.t("Boyut", "Size"),
                Input::new(&self.vec_size),
                cx,
            )));

        let col_btns = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.vec_btn(
                "vec-list-cols",
                self.t("Koleksiyonları Listele", "List Collections"),
                false,
                Self::action_vec_list_collections,
                cx,
            ))
            .child(self.vec_btn(
                "vec-col-info",
                self.t("Bilgi", "Info"),
                false,
                Self::action_vec_collection_info,
                cx,
            ))
            .child(self.vec_btn(
                "vec-create-col",
                self.t("Oluştur", "Create"),
                false,
                Self::action_vec_create_collection,
                cx,
            ))
            .child(self.vec_btn(
                "vec-delete-col",
                self.t("Koleksiyon Sil", "Delete Collection"),
                false,
                Self::action_vec_delete_collection,
                cx,
            ))
            .child(self.vec_btn(
                "vec-list-sources",
                self.t("Yüklü Kaynakları Listele", "List Indexed Sources"),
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
                    .child(self.t(
                        "Henüz kaynak listesi alınmadı.",
                        "Source list has not been fetched yet.",
                    ))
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
                                        .label(self.t("Sohbette Filtrele", "Filter in Chat"))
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
                                        .label(self.t("Sil", "Delete"))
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
                Label::new(self.t("Koleksiyondaki Kaynaklar", "Sources in Collection"))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .children(source_rows);

        let crud_box = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.form_field(
                self.t("Nokta ID'leri (virgülle)", "Point IDs (comma-separated)"),
                Input::new(&self.vec_ids),
                cx,
            ))
            .child(self.form_field(
                self.t(
                    "Qdrant Filtre JSON (opsiyonel)",
                    "Qdrant Filter JSON (optional)",
                ),
                Input::new(&self.vec_filter),
                cx,
            ))
            .child(self.textarea_with_file(
                "load-vec-crud",
                self.t(
                    "Ham JSON / JSONL Nokta Verisi veya Vektör ([0.1, 0.2])",
                    "Raw JSON / JSONL Point Data or Vector ([0.1, 0.2])",
                ),
                &self.vec_input,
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
                        self.t("Vektör Ara", "Vector Search"),
                        false,
                        Self::action_vec_search_vector,
                        cx,
                    ))
                    .child(self.vec_btn(
                        "vec-delete-pts",
                        self.t("Nokta Sil (ID)", "Delete Points (ID)"),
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

    fn action_vec_refresh_collections(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn action_vec_refresh_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self.vec_chat_url.read(cx).value().to_string();
        let key = self.vec_chat_key.read(cx).value().to_string();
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

    fn action_vec_refresh_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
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

    fn action_vec_delete_source_named(
        &mut self,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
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

    fn action_vec_rag_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_rag_impl(true, window, cx);
    }

    fn action_vec_rag_context_only(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_rag_impl(false, window, cx);
    }

    fn run_rag_impl(&mut self, call_llm: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let question = self.vec_question.read(cx).value().trim().to_string();
        if question.is_empty() {
            self.set_output(true, "Eksik Soru", "Lütfen bir soru yazın.", window, cx);
            return;
        }
        let qcfg = self.qdrant_config_from_ui(cx);
        let ecfg = match self.embedding_config_from_ui(cx) {
            Ok(c) => c,
            Err(err) => {
                self.set_output(true, "Embedding Ayar Hatası", err.to_string(), window, cx);
                return;
            }
        };
        let ccfg = if call_llm {
            match self.chat_config_from_ui(cx) {
                Ok(c) => Some(c),
                Err(err) => {
                    self.set_output(true, "Chat Ayar Hatası", err.to_string(), window, cx);
                    return;
                }
            }
        } else {
            None
        };

        let col = self.vec_collection.read(cx).value().to_string();
        let limit = self
            .vec_limit
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5);
        let min_score = self
            .vec_min_score
            .read(cx)
            .value()
            .trim()
            .replace(',', ".")
            .parse::<f32>()
            .unwrap_or(0.0);
        let src_filter = self.vec_source_filter.clone();
        let history: Vec<ChatMessage> = self
            .vec_chat_history
            .iter()
            .map(|t| ChatMessage {
                role: if t.is_user { "user" } else { "assistant" }.to_string(),
                content: t.text.clone(),
            })
            .collect();

        self.snapshot_and_persist_vector_settings(cx);
        self.vec_chat_history.push(RagChatTurn {
            is_user: true,
            text: question.clone(),
            model: None,
            elapsed_ms: None,
            hits: Vec::new(),
        });
        self.vec_question.update(cx, |st, cx| {
            st.set_value("", window, cx);
        });

        let target_page = self.active_page;
        self.is_running = true;
        self.last_status = Some((
            false,
            if call_llm {
                "Kaynaklar aranıyor ve AI yanıtı üretiliyor...".into()
            } else {
                "Bağlam hazırlanıyor...".into()
            },
        ));
        cx.notify();

        let runtime = self.runtime.clone();
        if call_llm {
            let model_name = ccfg.as_ref().map(|c| c.model.clone());
            self.vec_chat_history.push(RagChatTurn {
                is_user: false,
                text: String::new(),
                model: model_name,
                elapsed_ms: None,
                hits: Vec::new(),
            });
            let assistant_idx = self.vec_chat_history.len() - 1;
            cx.notify();

            enum StreamEvt {
                Context {
                    hits: Vec<zez::RagSourceHit>,
                    context_markdown: String,
                },
                Delta(String),
                Done(anyhow::Result<zez::RagAnswer>),
            }

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<StreamEvt>();
            let bg_runtime = runtime.clone();
            std::thread::spawn(move || {
                let tx_ctx = tx.clone();
                let tx_delta = tx.clone();
                let res = bg_runtime.block_on(rag_ask_stream(
                    &qcfg,
                    &ecfg,
                    ccfg.as_ref(),
                    &col,
                    &question,
                    limit,
                    min_score,
                    src_filter.as_deref(),
                    &history,
                    move |hits, ctx_md| {
                        let _ = tx_ctx.send(StreamEvt::Context {
                            hits: hits.to_vec(),
                            context_markdown: ctx_md.to_string(),
                        });
                    },
                    move |delta| {
                        let _ = tx_delta.send(StreamEvt::Delta(delta.to_string()));
                    },
                ));
                let _ = tx.send(StreamEvt::Done(res));
            });

            cx.spawn_in(window, async move |this, cx| {
                let mut streamed_text = String::new();
                while let Some(evt) = rx.recv().await {
                    let keep_going = match evt {
                        StreamEvt::Context {
                            hits,
                            context_markdown,
                        } => {
                            let _ = this.update_in(cx, |this, _, cx| {
                                this.vec_last_context = context_markdown;
                                if let Some(turn) = this.vec_chat_history.get_mut(assistant_idx) {
                                    turn.hits = hits;
                                }
                                this.last_status = Some((
                                    false,
                                    this.t("Yanıt akıyor...", "Streaming answer...").into(),
                                ));
                                cx.notify();
                            });
                            true
                        }
                        StreamEvt::Delta(delta) => {
                            streamed_text.push_str(&delta);
                            let snap = streamed_text.clone();
                            let _ = this.update_in(cx, |this, window, cx| {
                                if let Some(turn) = this.vec_chat_history.get_mut(assistant_idx) {
                                    turn.text = snap.clone();
                                }
                                if this.active_page == target_page {
                                    this.output_state.update(cx, |st, cx| {
                                        st.set_value(snap, window, cx);
                                    });
                                }
                                cx.notify();
                            });
                            true
                        }
                        StreamEvt::Done(res) => {
                            let _ = this.update_in(cx, |this, window, cx| match res {
                                Ok(ans) => {
                                    this.vec_last_context = ans.context_markdown.clone();
                                    if let Some(turn) = this.vec_chat_history.get_mut(assistant_idx)
                                    {
                                        turn.text = ans.answer.clone();
                                        turn.model = ans.model.clone();
                                        turn.elapsed_ms = Some(ans.elapsed_ms);
                                        turn.hits = ans.hits.clone();
                                    }
                                    let out = format!(
                                        "{}\n\n---\n\n### Kullanılan Bağlam ({} kaynak, {} ms)\n\n{}",
                                        ans.answer,
                                        ans.hits.len(),
                                        ans.elapsed_ms,
                                        ans.context_markdown
                                    );
                                    this.set_output_for_page(
                                        target_page,
                                        false,
                                        "RAG Yanıtı",
                                        out,
                                        window,
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    if let Some(turn) = this.vec_chat_history.get_mut(assistant_idx)
                                    {
                                        if turn.text.is_empty() {
                                            turn.text = format!("Hata: {}", err);
                                        }
                                    }
                                    this.set_output_for_page(
                                        target_page,
                                        true,
                                        "RAG Hatası",
                                        err.to_string(),
                                        window,
                                        cx,
                                    );
                                }
                            });
                            false
                        }
                    };
                    if !keep_going {
                        break;
                    }
                }
            })
            .detach();
        } else {
            cx.spawn_in(window, async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        runtime.block_on(rag_ask_stream(
                            &qcfg,
                            &ecfg,
                            None,
                            &col,
                            &question,
                            limit,
                            min_score,
                            src_filter.as_deref(),
                            &history,
                            |_, _| {},
                            |_| {},
                        ))
                    })
                    .await;
                let _ = this.update_in(cx, |this, window, cx| match res {
                    Ok(ans) => {
                        this.vec_last_context = ans.context_markdown.clone();
                        this.vec_chat_history.push(RagChatTurn {
                            is_user: false,
                            text: ans.answer.clone(),
                            model: ans.model.clone(),
                            elapsed_ms: Some(ans.elapsed_ms),
                            hits: ans.hits.clone(),
                        });
                        let out = format!(
                            "{}\n\n---\n\n### Kullanılan Bağlam ({} kaynak, {} ms)\n\n{}",
                            ans.answer,
                            ans.hits.len(),
                            ans.elapsed_ms,
                            ans.context_markdown
                        );
                        this.set_output_for_page(
                            target_page,
                            false,
                            "Prompt Hazır",
                            out,
                            window,
                            cx,
                        );
                    }
                    Err(err) => this.set_output_for_page(
                        target_page,
                        true,
                        "RAG Hatası",
                        err.to_string(),
                        window,
                        cx,
                    ),
                });
            })
            .detach();
        }
    }

    fn action_vec_copy_last_context(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.vec_last_context.is_empty() {
            self.last_status = Some((true, "Henüz kopyalanacak bağlam yok".into()));
            cx.notify();
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(self.vec_last_context.clone()));
        self.last_status = Some((false, "Son kaynak bağlamı panoya kopyalandı".into()));
        cx.notify();
    }

    fn action_vec_clear_chat(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.vec_chat_history.clear();
        self.vec_last_context.clear();
        self.last_status = Some((false, "Sohbet geçmişi temizlendi".into()));
        cx.notify();
    }

    fn action_vec_ingest_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let ecfg = match self.embedding_config_from_ui(cx) {
            Ok(c) => c,
            Err(err) => {
                self.set_output(true, "Ayar Hatası", err.to_string(), window, cx);
                return;
            }
        };
        let col = self.vec_collection.read(cx).value().to_string();
        let dir = self.vec_ingest_dir.read(cx).value().to_string();
        let exts = self.vec_extensions.read(cx).value().to_string();
        let chunk_size = self
            .vec_chunk_size
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(800);
        let overlap = self
            .vec_overlap
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(100);
        let dist = self.vec_distance;
        let replace = self.vec_replace_source;
        self.run_async_vector_task(
            "Klasör taranıp indeksleniyor...",
            "Klasör İndekslendi",
            "İndeksleme Hatası",
            async move {
                let rep = qdrant_ingest_dir(
                    &qcfg, &ecfg, &col, &dir, &exts, chunk_size, overlap, 32, true, dist, replace,
                )
                .await?;
                format_vector_pretty(&rep)
            },
            window,
            cx,
        );
    }

    fn action_vec_list_collections(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn action_vec_collection_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        self.run_async_vector_task(
            "Bilgi alınıyor...",
            "Koleksiyon Bilgisi",
            "Qdrant Hatası",
            async move { format_vector_json(&qdrant_collection_info(&qcfg, &col).await?) },
            window,
            cx,
        );
    }

    fn action_vec_create_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let size = self
            .vec_size
            .read(cx)
            .value()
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

    fn action_vec_delete_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        self.run_async_vector_task(
            "Koleksiyon siliniyor...",
            "Silindi",
            "Silme Hatası",
            async move { format_vector_json(&qdrant_delete_collection(&qcfg, &col).await?) },
            window,
            cx,
        );
    }

    fn action_vec_upsert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let raw = self.vec_input.read(cx).value().to_string();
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

    fn action_vec_get(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let ids_raw = self.vec_ids.read(cx).value().to_string();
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

    fn action_vec_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let limit = self
            .vec_limit
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(10);
        let filter = self.vec_filter.read(cx).value().to_string();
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

    fn action_vec_delete_points(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let ids_raw = self.vec_ids.read(cx).value().to_string();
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

    fn action_vec_chunk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.vec_input.read(cx).value().to_string();
        let src = self.vec_ids.read(cx).value().to_string();
        let chunk_size = self
            .vec_chunk_size
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(800);
        let overlap = self
            .vec_overlap
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(100);
        let src_opt = if src.trim().is_empty() {
            None
        } else {
            Some(src.as_str())
        };
        match chunk_text_structured(&raw, chunk_size, overlap, src_opt) {
            Ok(chunks) => {
                let stats = estimate_chunk_stats(&chunks);
                match format_chunks_jsonl(&chunks) {
                    Ok(jsonl) => {
                        let out = format!(
                            "# Önizleme: {} parça | {} karakter | ort. {} kar/parça | ~{} token\n{}",
                            stats.chunk_count,
                            stats.total_chars,
                            stats.avg_chars,
                            stats.estimated_tokens,
                            jsonl
                        );
                        self.set_output(false, "Chunk Önizleme", out, window, cx);
                    }
                    Err(err) => self.set_output(true, "Chunk Hatası", err.to_string(), window, cx),
                }
            }
            Err(err) => self.set_output(true, "Chunk Hatası", err.to_string(), window, cx),
        }
    }

    fn action_vec_embed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ecfg = match self.embedding_config_from_ui(cx) {
            Ok(c) => c,
            Err(err) => {
                self.set_output(true, "Ayar Hatası", err.to_string(), window, cx);
                return;
            }
        };
        let raw = self.vec_input.read(cx).value().to_string();
        self.run_async_vector_task(
            "Embedding üretiliyor...",
            "Embedding",
            "Embedding Hatası",
            async move {
                let vecs = embed_texts(&ecfg, &[raw]).await?;
                format_vector_pretty(&vecs)
            },
            window,
            cx,
        );
    }

    fn action_vec_ingest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let ecfg = match self.embedding_config_from_ui(cx) {
            Ok(c) => c,
            Err(err) => {
                self.set_output(true, "Ayar Hatası", err.to_string(), window, cx);
                return;
            }
        };
        let col = self.vec_collection.read(cx).value().to_string();
        let raw = self.vec_input.read(cx).value().to_string();
        let src = self.vec_ids.read(cx).value().to_string();
        let chunk_size = self
            .vec_chunk_size
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(800);
        let overlap = self
            .vec_overlap
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(100);
        let dist = self.vec_distance;
        let replace = self.vec_replace_source;
        self.run_async_vector_task(
            "Parçalanıp yükleniyor...",
            "Yüklendi",
            "Ingest Hatası",
            async move {
                let src_opt = if src.trim().is_empty() {
                    None
                } else {
                    Some(src.as_str())
                };
                let rep = qdrant_ingest_text_ex(
                    &qcfg, &ecfg, &col, &raw, src_opt, chunk_size, overlap, 32, true, dist, replace,
                )
                .await?;
                format_vector_pretty(&rep)
            },
            window,
            cx,
        );
    }

    fn action_vec_search_vector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let qcfg = self.qdrant_config_from_ui(cx);
        let col = self.vec_collection.read(cx).value().to_string();
        let vec_raw = self.vec_input.read(cx).value().to_string();
        let limit = self
            .vec_limit
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5);
        let filter = self.vec_filter.read(cx).value().to_string();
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
