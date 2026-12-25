//! Sayfa geçişi, çıktı yönetimi, geçmiş, sürükle-bırak, dil ve tema işlemleri.

use crate::prelude::*;

impl MedCliApp {
    pub(crate) fn switch_page(
        &mut self,
        next_page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_page == next_page {
            return;
        }
        // Geçerli sayfanın çıktısını ve durumunu sakla
        let cur_text = self.output_state.read(cx).value().to_string();
        self.page_outputs.insert(
            self.active_page,
            PageOutput {
                text: cur_text,
                status: self.last_status.clone(),
                output_path: self.last_output_path.clone(),
            },
        );

        let cur_page = self.active_page;
        self.roadmap.save_page(cur_page, cx);

        self.active_page = next_page;
        self.roadmap.load_page(next_page, window, cx);
        if !self.open_tabs.contains(&next_page) {
            self.open_tabs.push(next_page);
        }
        self.persist_config(cx);
        self.output_view = None;
        self.table_sort = None;
        let saved = self
            .page_outputs
            .get(&next_page)
            .cloned()
            .unwrap_or_default();
        self.last_status = saved.status;
        self.last_output_path = saved.output_path;

        self.output_state.update(cx, |state, cx| {
            state.set_placeholder(next_page.output_placeholder_for(self.lang), window, cx);
            state.set_value(saved.text, window, cx);
        });
        if matches!(
            next_page,
            Page::VectorChat | Page::VectorIngest | Page::VectorManage
        ) && !self.vec_auto_fetched
        {
            self.auto_fetch_vector_metadata(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_output_for_page(
        &mut self,
        page: Page,
        is_error: bool,
        status: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let status_s: SharedString = status.into();
        let text_s: SharedString = text.into();
        self.is_running = false;
        let now = run_time_now().utc_readable;
        let short_time = now.split(' ').nth(1).unwrap_or(&now).to_string();

        self.history.insert(
            0,
            HistoryEntry {
                page,
                time: short_time,
                status: status_s.to_string(),
                is_error,
                output: text_s.to_string(),
            },
        );
        self.history.truncate(25);
        self.persist_config(cx);

        let path_for_page = if page == self.active_page {
            self.last_output_path.clone()
        } else {
            self.page_outputs
                .get(&page)
                .and_then(|po| po.output_path.clone())
        };

        self.page_outputs.insert(
            page,
            PageOutput {
                text: text_s.to_string(),
                status: Some((is_error, status_s.clone())),
                output_path: path_for_page,
            },
        );

        if page == self.active_page {
            self.last_status = Some((is_error, status_s));
            self.output_state.update(cx, |state, cx| {
                state.set_value(text_s, window, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn set_output(
        &mut self,
        is_error: bool,
        status: impl Into<SharedString>,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_output_for_page(self.active_page, is_error, status, text, window, cx);
    }

    pub(crate) fn run_blocking_task<F>(
        &mut self,
        running_label: impl Into<SharedString>,
        ok_label: &'static str,
        err_label: &'static str,
        task: F,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        F: FnOnce() -> anyhow::Result<String> + Send + 'static,
    {
        let target_page = self.active_page;
        let running_s: SharedString = running_label.into();
        self.is_running = true;
        self.last_status = Some((false, running_s.clone()));
        if let Some(out_path) = self.last_output_path.clone() {
            self.page_outputs.insert(
                target_page,
                PageOutput {
                    text: self.output_state.read(cx).value().to_string(),
                    status: Some((false, running_s)),
                    output_path: Some(out_path),
                },
            );
        }
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move {
                        tokio::task::spawn_blocking(task)
                            .await
                            .map_err(|e| anyhow::anyhow!("Görev hatası: {}", e))?
                    })
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(text) => {
                    this.set_output_for_page(target_page, false, ok_label, text, window, cx)
                }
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

    pub(crate) fn clear_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.last_status = None;
        self.last_output_path = None;
        if self.active_page == Page::Qr {
            self.qr_preview = None;
        }
        if self.active_page == Page::Convert {
            self.color_preview = None;
        }
        self.page_outputs.remove(&self.active_page);
        self.output_state.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        cx.notify();
    }

    pub(crate) fn copy_output(&mut self, cx: &mut Context<Self>) {
        let text = self.output_state.read(cx).value().to_string();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.last_status = Some((false, crate::locales::tr("copied_to_clipboard").into()));
        cx.notify();
    }

    pub(crate) fn save_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path_raw = self.save_path.read(cx).value().trim().to_string();
        let text = self.output_state.read(cx).value().to_string();
        if path_raw.is_empty() {
            self.last_status = Some((true, "Kaydedilecek dosya adı girin".into()));
            cx.notify();
            return;
        }
        let target = std::path::Path::new(&path_raw);
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        match fs::write(target, &text) {
            Ok(()) => {
                let abs = resolve_absolute_path(target);
                self.last_status = Some((false, format!("Kaydedildi: {}", abs.display()).into()));
                self.last_output_path = Some(abs);
            }
            Err(err) => self.last_status = Some((true, format!("Kayıt hatası: {}", err).into())),
        }
        let _ = window;
        cx.notify();
    }

    pub(crate) fn delete_history_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.history.len() {
            self.history.remove(index);
            self.persist_config(cx);
            cx.notify();
        }
    }

    pub(crate) fn clear_all_history(&mut self, cx: &mut Context<Self>) {
        if self.history.is_empty() {
            return;
        }
        self.history.clear();
        self.persist_config(cx);
        self.last_status = Some((false, crate::locales::tr("history_cleared").into()));
        cx.notify();
    }

    pub(crate) fn export_history_json(&mut self, cx: &mut Context<Self>) {
        let entries: Vec<SavedHistoryEntry> = self
            .history
            .iter()
            .map(|h| SavedHistoryEntry {
                tool_id: h.page.id().to_string(),
                tool_label: h.page.sidebar_label_for(self.lang).to_string(),
                time: h.time.clone(),
                status: h.status.clone(),
                is_error: h.is_error,
                output: h.output.clone(),
            })
            .collect();
        match format_vector_pretty(&entries) {
            Ok(json) => {
                let target = std::path::Path::new("./med-cli-history.json");
                match fs::write(target, &json) {
                    Ok(()) => {
                        let abs = resolve_absolute_path(target);
                        self.last_status = Some((
                            false,
                            format!(
                                "{}: {}",
                                crate::locales::tr("history_exported"),
                                abs.display()
                            )
                            .into(),
                        ));
                    }
                    Err(err) => {
                        self.last_status = Some((
                            true,
                            format!("{}: {}", crate::locales::tr("save_error"), err).into(),
                        ));
                    }
                }
            }
            Err(err) => {
                self.last_status = Some((true, err.to_string().into()));
            }
        }
        cx.notify();
    }

    pub(crate) fn handle_external_drop(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = paths.first() else {
            return;
        };
        let path_str = first.to_string_lossy().into_owned();
        let file_name = first
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_str.clone());
        let is_dir = first.is_dir();

        let set_input =
            |ent: &Entity<InputState>, val: String, w: &mut Window, cx: &mut Context<Self>| {
                ent.update(cx, |st, cx| st.set_value(val, w, cx));
            };
        let load_text = |ent: &Entity<TextareaState>,
                         p: &PathBuf,
                         w: &mut Window,
                         cx: &mut Context<Self>|
         -> bool {
            if p.is_dir() {
                return false;
            }
            if let Ok(meta) = fs::metadata(p) {
                if meta.len() > 2 * 1024 * 1024 {
                    return false;
                }
            }
            if let Ok(content) = fs::read_to_string(p) {
                ent.update(cx, |st, cx| st.set_value(content, w, cx));
                true
            } else {
                false
            }
        };

        let mut handled = true;
        match self.active_page {
            Page::VectorIngest | Page::VectorChat | Page::VectorManage => {
                if is_dir {
                    set_input(&self.vec_ingest_dir, path_str.clone(), window, cx);
                } else if load_text(&self.vec_input, first, window, cx) {
                    set_input(&self.vec_ids, file_name.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Hash => {
                self.hash_is_file = true;
                set_input(&self.hash_file, path_str.clone(), window, cx);
            }
            Page::Copy => set_input(&self.copy_source, path_str.clone(), window, cx),
            Page::Archive => set_input(&self.archive_source, path_str.clone(), window, cx),
            Page::Du => set_input(&self.du_path, path_str.clone(), window, cx),
            Page::Search => set_input(&self.search_root, path_str.clone(), window, cx),
            Page::Dedup => set_input(&self.dedup_dir, path_str.clone(), window, cx),
            Page::Loc => set_input(&self.loc_dir, path_str.clone(), window, cx),
            Page::Clean => set_input(&self.clean_dir, path_str.clone(), window, cx),
            Page::Rename => set_input(&self.rename_dir, path_str.clone(), window, cx),
            Page::Serve => set_input(&self.serve_dir, path_str.clone(), window, cx),
            Page::Watch => set_input(&self.watch_path, path_str.clone(), window, cx),
            Page::Split => set_input(&self.split_source, path_str.clone(), window, cx),
            Page::Eol => set_input(&self.eol_file, path_str.clone(), window, cx),
            Page::Hexdump => set_input(&self.hexdump_file, path_str.clone(), window, cx),
            Page::Cert => set_input(&self.cert_file, path_str.clone(), window, cx),
            Page::Env => set_input(&self.env_file, path_str.clone(), window, cx),
            Page::Secrets => set_input(&self.secrets_path, path_str.clone(), window, cx),
            Page::Tail => set_input(&self.tail_file, path_str.clone(), window, cx),
            Page::Sync
            | Page::Encrypt
            | Page::Image
            | Page::Pdf
            | Page::Tree
            | Page::Replace
            | Page::Git
            | Page::EnvDiff
            | Page::LocalRag => {
                set_input(&self.roadmap.rm_target, path_str.clone(), window, cx);
            }
            Page::Csv => handled = load_text(&self.roadmap.rm_body, first, window, cx),
            Page::Json => handled = load_text(&self.json_input, first, window, cx),
            Page::Format => handled = load_text(&self.format_input, first, window, cx),
            Page::Jq => handled = load_text(&self.jq_input, first, window, cx),
            Page::Sql => handled = load_text(&self.sql_input, first, window, cx),
            Page::Md => handled = load_text(&self.md_input, first, window, cx),
            Page::Text => handled = load_text(&self.text_input, first, window, cx),
            Page::Encode => handled = load_text(&self.encode_input, first, window, cx),
            Page::Jwt => handled = load_text(&self.jwt_input, first, window, cx),
            Page::Regex => handled = load_text(&self.regex_text, first, window, cx),
            _ => {
                handled = false;
            }
        }

        if handled {
            self.last_status = Some((
                false,
                format!("{}: {}", crate::locales::tr("dropped"), file_name).into(),
            ));
        } else {
            self.last_status = Some((
                true,
                format!(
                    "{}: {}",
                    crate::locales::tr("unsupported_drop_for_this_page"),
                    file_name
                )
                .into(),
            ));
        }
        cx.notify();
    }

    pub(crate) fn apply_language_placeholders(
        &self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let set_in =
            |e: &Entity<InputState>, key: &'static str, w: &mut Window, cx: &mut Context<Self>| {
                let ph = crate::locales::translate(key, lang);
                e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
            };
        let set_ta = |e: &Entity<TextareaState>,
                      key: &'static str,
                      w: &mut Window,
                      cx: &mut Context<Self>| {
            let ph = crate::locales::translate(key, lang);
            e.update(cx, |st, cx| st.set_placeholder(ph, w, cx));
        };

        set_in(&self.sidebar_filter, "filter_tools", window, cx);
        set_in(&self.preset_name, "ph_preset_name", window, cx);
        set_in(
            &self.palette_query,
            "type_a_tool_name_or_description",
            window,
            cx,
        );
        set_in(&self.history_filter, "ph_history_filter", window, cx);
        set_in(&self.table_filter, "ph_table_filter", window, cx);
        self.output_state.update(cx, |st, cx| {
            st.set_placeholder(self.active_page.output_placeholder_for(lang), window, cx);
        });

        // Ağ & Güvenlik
        set_ta(&self.req_headers, "ph_req_headers", window, cx);
        set_in(&self.ping_host, "ph_ping_host", window, cx);
        set_in(&self.dl_output, "ph_dl_output", window, cx);
        set_in(&self.dns_server, "ph_dns_server", window, cx);
        set_in(&self.whois_server, "ph_whois_server", window, cx);
        set_in(&self.lookup_code, "ph_lookup_code", window, cx);
        set_in(&self.crypto_input, "ph_crypto_input", window, cx);

        // Dosya & Sistem
        set_in(&self.copy_source, "ph_copy_source", window, cx);
        set_in(&self.copy_destination, "ph_copy_destination", window, cx);
        set_ta(&self.hash_text, "ph_hash_text", window, cx);
        set_in(&self.hash_expected, "ph_hash_expected", window, cx);
        set_in(&self.search_name, "ph_search_name", window, cx);
        set_in(&self.search_content, "ph_search_content", window, cx);
        set_in(&self.archive_source, "ph_archive_source", window, cx);
        set_in(&self.archive_dest, "ph_archive_dest", window, cx);
        set_in(&self.rename_dir, "ph_rename_dir", window, cx);
        set_in(&self.rename_find, "ph_rename_find", window, cx);
        set_in(&self.rename_replace, "ph_rename_replace", window, cx);
        set_in(&self.split_source, "ph_split_source", window, cx);
        set_in(&self.split_dest, "ph_split_dest", window, cx);
        set_in(&self.ps_filter, "ph_ps_filter", window, cx);
        set_ta(&self.clip_text, "ph_clip_text", window, cx);

        // Geliştirici Araçları
        set_ta(&self.encode_input, "ph_encode_input", window, cx);
        set_in(&self.time_input, "ph_time_input", window, cx);
        set_ta(&self.diff_left_text, "ph_diff_left_text", window, cx);
        set_ta(&self.diff_right_text, "ph_diff_right_text", window, cx);
        set_in(&self.qr_svg_path, "ph_qr_svg_path", window, cx);
        set_in(&self.chmod_input, "ph_chmod_input", window, cx);
        set_in(&self.cert_file, "ph_cert_file", window, cx);

        // Vektör DB (Qdrant) & RAG
        set_in(&self.vec_qdrant_key, "ph_vec_qdrant_key", window, cx);
        set_in(&self.vec_collection, "ph_vec_collection", window, cx);
        set_in(&self.vec_embed_key, "ph_vec_embed_key", window, cx);
        set_in(&self.vec_chat_key, "ph_vec_embed_key", window, cx);
        set_in(&self.vec_ingest_dir, "ph_vec_ingest_dir", window, cx);
        set_in(&self.vec_ids, "ph_vec_ids", window, cx);
        set_ta(&self.vec_input, "ph_vec_input", window, cx);
        set_ta(&self.vec_question, "ph_vec_question", window, cx);
        set_in(&self.pp_kill_pid, "ph_pp_kill_pid", window, cx);
    }
}
