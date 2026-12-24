//! Vektör DB belge/klasör indeksleme (ingest), parçalama (chunk) ve embedding aksiyonları.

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
    pub(crate) fn render_vector_distance_btn(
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
    pub(crate) fn render_vector_ingest_tab(&self, cx: &mut Context<Self>) -> AnyElement {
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

    pub(crate) fn action_vec_ingest_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(crate) fn action_vec_chunk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(crate) fn action_vec_embed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(crate) fn action_vec_ingest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
}
