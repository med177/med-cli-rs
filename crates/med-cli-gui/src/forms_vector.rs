use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        label::Label,
        Disableable as _, Sizable as _, ActiveTheme as _,
    },
    *,
};
use med_cli_rs::{
    chunk_text, embed_texts, format_chunks_jsonl, format_vector_json, format_vector_pretty,
    parse_float_vector, parse_points_input, parse_vector_ids, qdrant_collection_info,
    qdrant_create_collection, qdrant_delete_collection, qdrant_delete_points, qdrant_get_points,
    qdrant_ingest_text, qdrant_list_collections, qdrant_scroll_points, qdrant_search,
    qdrant_search_text, qdrant_upsert_points, EmbeddingConfig, QdrantConfig, VectorDistance,
};

use crate::MedCliApp;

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
                Err(err) => {
                    this.set_output_for_page(target_page, true, err_label, err.to_string(), window, cx)
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_vector_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dist_btn = |dist: VectorDistance, id: &'static str, cx: &mut Context<Self>| {
            let active = self.vec_distance == dist;
            let b = Button::new(id)
                .cursor_pointer()
                .small()
                .label(dist.as_str())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.vec_distance = dist;
                    cx.notify();
                }));
            if active {
                b.primary()
            } else {
                b.outline()
            }
        };

        let running = self.is_running;
        let cursor = if running {
            CursorStyle::Arrow
        } else {
            CursorStyle::PointingHand
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(div().flex_1().min_w(px(220.)).child(self.form_field(
                        "Qdrant REST URL",
                        Input::new(&self.vec_qdrant_url),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                        "Qdrant API Key (opsiyonel)",
                        Input::new(&self.vec_qdrant_key),
                        cx,
                    )))
                    .child(div().w(px(180.)).child(self.form_field(
                        "Koleksiyon Adı",
                        Input::new(&self.vec_collection),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(div().flex_1().min_w(px(220.)).child(self.form_field(
                        "Embedding URL (OpenAI uyumlu)",
                        Input::new(&self.vec_embed_url),
                        cx,
                    )))
                    .child(div().w(px(180.)).child(self.form_field(
                        "Embedding Model",
                        Input::new(&self.vec_embed_model),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Embedding API Key (opsiyonel)",
                        Input::new(&self.vec_embed_key),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(div().w(px(110.)).child(self.form_field(
                        "Vektör Boyut",
                        Input::new(&self.vec_size),
                        cx,
                    )))
                    .child(div().w(px(90.)).child(self.form_field(
                        "Limit",
                        Input::new(&self.vec_limit),
                        cx,
                    )))
                    .child(div().w(px(110.)).child(self.form_field(
                        "Chunk Size",
                        Input::new(&self.vec_chunk_size),
                        cx,
                    )))
                    .child(div().w(px(100.)).child(self.form_field(
                        "Overlap",
                        Input::new(&self.vec_overlap),
                        cx,
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(Label::new("Mesafe Metriği").text_sm())
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .child(dist_btn(VectorDistance::Cosine, "vec-dist-cosine", cx))
                                    .child(dist_btn(VectorDistance::Dot, "vec-dist-dot", cx))
                                    .child(dist_btn(VectorDistance::Euclid, "vec-dist-euclid", cx))
                                    .child(dist_btn(
                                        VectorDistance::Manhattan,
                                        "vec-dist-manhattan",
                                        cx,
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(div().flex_1().min_w(px(200.)).child(self.form_field(
                        "Nokta ID'leri (virgülle) / Kaynak Adı",
                        Input::new(&self.vec_ids),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(220.)).child(self.form_field(
                        "Qdrant Filtre JSON (opsiyonel)",
                        Input::new(&self.vec_filter),
                        cx,
                    ))),
            )
            .child(self.textarea_with_file(
                "load-vec-input",
                "Metin / Arama Sorgusu / Vektör ([0.1, 0.2]) / Upsert JSON veya JSONL",
                &self.vec_input,
                px(160.),
                cx,
            ))
            // Koleksiyon işlemleri
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Label::new("Koleksiyon İşlemleri")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("vec-list-cols")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Koleksiyonları Listele")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        this.run_async_vector_task(
                                            "Koleksiyonlar alınıyor...",
                                            "Koleksiyonlar",
                                            "Qdrant Hatası",
                                            async move {
                                                format_vector_json(
                                                    &qdrant_list_collections(&qcfg).await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-col-info")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Koleksiyon Bilgisi")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Bilgi alınıyor...",
                                            "Koleksiyon Bilgisi",
                                            "Qdrant Hatası",
                                            async move {
                                                format_vector_json(
                                                    &qdrant_collection_info(&qcfg, &col).await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-create-col")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Koleksiyon Oluştur")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let size = this
                                            .vec_size
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(0);
                                        let dist = this.vec_distance;
                                        this.run_async_vector_task(
                                            "Koleksiyon oluşturuluyor...",
                                            "Oluşturuldu",
                                            "Oluşturma Hatası",
                                            async move {
                                                format_vector_json(
                                                    &qdrant_create_collection(
                                                        &qcfg, &col, size, dist,
                                                    )
                                                    .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-delete-col")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Koleksiyon Sil")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Koleksiyon siliniyor...",
                                            "Silindi",
                                            "Silme Hatası",
                                            async move {
                                                format_vector_json(
                                                    &qdrant_delete_collection(&qcfg, &col).await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            // Nokta okuma / yazma
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Label::new("Okuma / Yazma İşlemleri")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("vec-upsert")
                                    .cursor(cursor)
                                    .primary()
                                    .small()
                                    .label("Upsert (JSON/JSONL)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let raw = this.vec_input.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Noktalar yazılıyor...",
                                            "Yazıldı",
                                            "Upsert Hatası",
                                            async move {
                                                let points = parse_points_input(&raw)?;
                                                let count = qdrant_upsert_points(
                                                    &qcfg, &col, &points, 100,
                                                )
                                                .await?;
                                                Ok(format!(
                                                    "✓ {} koleksiyonuna {} nokta yazıldı.",
                                                    col, count
                                                ))
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-get")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Get (ID ile Oku)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let ids_raw = this.vec_ids.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Noktalar okunuyor...",
                                            "Okundu",
                                            "Okuma Hatası",
                                            async move {
                                                let ids = parse_vector_ids(&ids_raw)?;
                                                format_vector_json(
                                                    &qdrant_get_points(&qcfg, &col, &ids, false)
                                                        .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-scroll")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Scroll (Listele)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let limit = this
                                            .vec_limit
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(10);
                                        let filter = this.vec_filter.read(cx).value().to_string();
                                        this.run_async_vector_task(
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
                                                    &qdrant_scroll_points(
                                                        &qcfg, &col, limit, None, f_opt, false,
                                                    )
                                                    .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-delete-pts")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Nokta Sil (ID)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let ids_raw = this.vec_ids.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Noktalar siliniyor...",
                                            "Silindi",
                                            "Silme Hatası",
                                            async move {
                                                let ids = parse_vector_ids(&ids_raw)?;
                                                format_vector_json(
                                                    &qdrant_delete_points(&qcfg, &col, &ids)
                                                        .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            // Chunk / Embedding / Ingest / Arama
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Label::new("Dönüştürme, Embedding & Benzerlik Araması")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("vec-chunk")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label("Chunkla (Çevrimdışı)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let raw = this.vec_input.read(cx).value().to_string();
                                        let src = this.vec_ids.read(cx).value().to_string();
                                        let chunk_size = this
                                            .vec_chunk_size
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(800);
                                        let overlap = this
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
                                        match chunk_text(&raw, chunk_size, overlap, src_opt)
                                            .and_then(|c| format_chunks_jsonl(&c))
                                        {
                                            Ok(out) => this.set_output(
                                                false,
                                                "Chunk JSONL",
                                                out,
                                                window,
                                                cx,
                                            ),
                                            Err(err) => this.set_output(
                                                true,
                                                "Chunk Hatası",
                                                err.to_string(),
                                                window,
                                                cx,
                                            ),
                                        }
                                    })),
                            )
                            .child(
                                Button::new("vec-embed")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Embedding Üret")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let ecfg = match this.embedding_config_from_ui(cx) {
                                            Ok(c) => c,
                                            Err(err) => {
                                                this.set_output(
                                                    true,
                                                    "Ayar Hatası",
                                                    err.to_string(),
                                                    window,
                                                    cx,
                                                );
                                                return;
                                            }
                                        };
                                        let raw = this.vec_input.read(cx).value().to_string();
                                        this.run_async_vector_task(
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
                                    })),
                            )
                            .child(
                                Button::new("vec-ingest")
                                    .cursor(cursor)
                                    .primary()
                                    .small()
                                    .label("Metin Yükle (Ingest)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let ecfg = match this.embedding_config_from_ui(cx) {
                                            Ok(c) => c,
                                            Err(err) => {
                                                this.set_output(
                                                    true,
                                                    "Ayar Hatası",
                                                    err.to_string(),
                                                    window,
                                                    cx,
                                                );
                                                return;
                                            }
                                        };
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let raw = this.vec_input.read(cx).value().to_string();
                                        let src = this.vec_ids.read(cx).value().to_string();
                                        let chunk_size = this
                                            .vec_chunk_size
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(800);
                                        let overlap = this
                                            .vec_overlap
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(100);
                                        let dist = this.vec_distance;
                                        this.run_async_vector_task(
                                            "Parçalanıp yükleniyor...",
                                            "Yüklendi",
                                            "Ingest Hatası",
                                            async move {
                                                let src_opt = if src.trim().is_empty() {
                                                    None
                                                } else {
                                                    Some(src.as_str())
                                                };
                                                let rep = qdrant_ingest_text(
                                                    &qcfg, &ecfg, &col, &raw, src_opt, chunk_size,
                                                    overlap, 32, true, dist,
                                                )
                                                .await?;
                                                format_vector_pretty(&rep)
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-search-text")
                                    .cursor(cursor)
                                    .primary()
                                    .small()
                                    .label("Ara (Metin)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let ecfg = match this.embedding_config_from_ui(cx) {
                                            Ok(c) => c,
                                            Err(err) => {
                                                this.set_output(
                                                    true,
                                                    "Ayar Hatası",
                                                    err.to_string(),
                                                    window,
                                                    cx,
                                                );
                                                return;
                                            }
                                        };
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let query = this.vec_input.read(cx).value().to_string();
                                        let limit = this
                                            .vec_limit
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(5);
                                        let filter = this.vec_filter.read(cx).value().to_string();
                                        this.run_async_vector_task(
                                            "Metin aranıyor...",
                                            "Arama Sonucu",
                                            "Arama Hatası",
                                            async move {
                                                let f_opt = if filter.trim().is_empty() {
                                                    None
                                                } else {
                                                    Some(filter.as_str())
                                                };
                                                format_vector_json(
                                                    &qdrant_search_text(
                                                        &qcfg, &ecfg, &col, &query, limit, f_opt,
                                                        false,
                                                    )
                                                    .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("vec-search-vec")
                                    .cursor(cursor)
                                    .outline()
                                    .small()
                                    .label("Ara (Vektör)")
                                    .disabled(running)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let qcfg = this.qdrant_config_from_ui(cx);
                                        let col = this.vec_collection.read(cx).value().to_string();
                                        let vec_raw = this.vec_input.read(cx).value().to_string();
                                        let limit = this
                                            .vec_limit
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<usize>()
                                            .unwrap_or(5);
                                        let filter = this.vec_filter.read(cx).value().to_string();
                                        this.run_async_vector_task(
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
                                                format_vector_json(
                                                    &qdrant_search(
                                                        &qcfg, &col, &vec, limit, f_opt, false,
                                                    )
                                                    .await?,
                                                )
                                            },
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
    }
}
