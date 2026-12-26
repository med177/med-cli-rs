//! Vektör DB & RAG sohbet sekmesi ve RAG sorgu aksiyonları.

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
    pub(crate) fn render_chat_bubble(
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
    pub(crate) fn render_vector_chat_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(vf) = self.vec_forms.as_deref() else {
            return div().into_any_element();
        };
        let cur_col = vf.vec_collection.read(cx).value().trim().to_string();
        let cur_model = vf.vec_chat_model.read(cx).value().trim().to_string();
        let cols = self.vec_available_collections.clone();
        let models = self.vec_available_models.clone();

        let col_dd = self.render_string_dropdown(
            "vec-col-dd",
            crate::locales::tr("collection_2"),
            cur_col,
            cols,
            crate::locales::tr("click_refresh_collections_first"),
            |this, val, window, cx| {
                if let Some(ent) = this.vec_forms.as_deref().map(|f| f.vec_collection.clone()) {
                    ent.update(cx, |st, cx| {
                        st.set_value(val, window, cx);
                    });
                }
                this.vec_source_filter = None;
            },
            cx,
        );
        let model_dd = self.render_string_dropdown(
            "vec-chat-model-dd",
            crate::locales::tr("chat_model"),
            cur_model,
            models,
            crate::locales::tr("click_refresh_models_first"),
            |this, val, window, cx| {
                if let Some(ent) = this.vec_forms.as_deref().map(|f| f.vec_chat_model.clone()) {
                    ent.update(cx, |st, cx| {
                        st.set_value(val, window, cx);
                    });
                }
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
            .child(
                div()
                    .w(px(72.))
                    .child(self.form_field("top_k", Input::new(&vf.vec_limit), cx)),
            )
            .child(div().w(px(86.)).child(self.form_field(
                crate::locales::tr("min_score"),
                Input::new(&vf.vec_min_score),
                cx,
            )));

        let refresh_row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.vec_btn(
                "vec-refresh-cols",
                crate::locales::tr("refresh_collections"),
                false,
                Self::action_vec_refresh_collections,
                cx,
            ))
            .child(self.vec_btn(
                "vec-refresh-models",
                crate::locales::tr("refresh_models_ollama"),
                false,
                Self::action_vec_refresh_models,
                cx,
            ))
            .child(self.vec_btn(
                "vec-refresh-sources",
                crate::locales::tr("refresh_sources"),
                false,
                Self::action_vec_refresh_sources,
                cx,
            ));

        let bubbles: Vec<AnyElement> = if self.vec_chat_history.is_empty() {
            vec![div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .p_3()
                .child(crate::locales::tr(
                    "no_chat_messages_yet_type_a_question_and_click",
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
                    crate::locales::tr("waiting_for_reply")
                } else {
                    crate::locales::tr("send_rag_ask")
                },
                true,
                Self::action_vec_rag_ask,
                cx,
            ))
            .child(self.vec_btn(
                "vec-rag-context",
                crate::locales::tr("build_context_prompt"),
                false,
                Self::action_vec_rag_context_only,
                cx,
            ))
            .child(self.vec_btn(
                "vec-copy-context",
                crate::locales::tr("copy_last_context"),
                false,
                Self::action_vec_copy_last_context,
                cx,
            ))
            .child(self.vec_btn(
                "vec-clear-chat",
                crate::locales::tr("clear_chat"),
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
                crate::locales::tr("question_ask_ai_using_selected_sources"),
                Textarea::new(&vf.vec_question).h(px(76.)),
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

    pub(crate) fn action_vec_rag_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_rag_impl(true, window, cx);
    }

    pub(crate) fn action_vec_rag_context_only(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_rag_impl(false, window, cx);
    }

    pub(crate) fn run_rag_impl(
        &mut self,
        call_llm: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_running {
            return;
        }
        let question = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_question.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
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
            .unwrap_or(5);
        let min_score = self
            .vec_forms
            .as_deref()
            .map(|f| f.vec_min_score.read(cx).value())
            .unwrap_or_default()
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
        if let Some(ent) = self.vec_forms.as_deref().map(|f| f.vec_question.clone()) {
            ent.update(cx, |st, cx| {
                st.set_value("", window, cx);
            });
        }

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
                                    crate::locales::tr("streaming_answer").into(),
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
                                    this.output_revision = this.output_revision.wrapping_add(1);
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

    pub(crate) fn action_vec_copy_last_context(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vec_last_context.is_empty() {
            self.last_status = Some((true, "Henüz kopyalanacak bağlam yok".into()));
            cx.notify();
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(self.vec_last_context.clone()));
        self.last_status = Some((false, "Son kaynak bağlamı panoya kopyalandı".into()));
        cx.notify();
    }

    pub(crate) fn action_vec_clear_chat(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.vec_chat_history.clear();
        self.vec_last_context.clear();
        self.last_status = Some((false, "Sohbet geçmişi temizlendi".into()));
        cx.notify();
    }
}
