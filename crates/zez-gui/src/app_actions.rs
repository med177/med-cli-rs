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
        if let Some(rm) = self.roadmap.as_deref_mut() {
            rm.save_page(cur_page, cx);
        }

        self.active_page = next_page;
        self.ensure_form_group_for_page(next_page, window, cx);
        if let Some(rm) = self.roadmap.as_deref_mut() {
            rm.load_page(next_page, window, cx);
        }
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
        self.output_revision = self.output_revision.wrapping_add(1);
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
            self.output_revision = self.output_revision.wrapping_add(1);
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
        self.output_revision = self.output_revision.wrapping_add(1);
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
        self.ensure_form_group_for_page(self.active_page, window, cx);
        match self.active_page {
            Page::VectorIngest | Page::VectorChat | Page::VectorManage => {
                if let Some(vf) = self.vec_forms.as_deref() {
                    if is_dir {
                        set_input(&vf.vec_ingest_dir, path_str.clone(), window, cx);
                    } else if load_text(&vf.vec_input, first, window, cx) {
                        set_input(&vf.vec_ids, file_name.clone(), window, cx);
                    } else {
                        handled = false;
                    }
                } else {
                    handled = false;
                }
            }
            Page::Hash => {
                if let Some(ff) = self.files_forms.as_deref() {
                    self.hash_is_file = true;
                    set_input(&ff.hash_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Copy => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.copy_source, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Archive => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.archive_source, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Du => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.du_path, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Search => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.search_root, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Dedup => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.dedup_dir, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Loc => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.loc_dir, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Clean => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.clean_dir, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Rename => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.rename_dir, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Serve => {
                if let Some(nf) = self.net_forms.as_deref() {
                    set_input(&nf.serve_dir, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Watch => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.watch_path, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Split => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.split_source, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Eol => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.eol_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Hexdump => {
                if let Some(df) = self.dev_forms.as_deref() {
                    set_input(&df.hexdump_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Cert => {
                if let Some(df) = self.dev_forms.as_deref() {
                    set_input(&df.cert_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Env => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.env_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Secrets => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.secrets_path, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Tail => {
                if let Some(ff) = self.files_forms.as_deref() {
                    set_input(&ff.tail_file, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Sync
            | Page::Encrypt
            | Page::Image
            | Page::Pdf
            | Page::Tree
            | Page::Replace
            | Page::Git
            | Page::EnvDiff
            | Page::LocalRag => {
                if let Some(rm) = self.roadmap.as_deref() {
                    set_input(&rm.rm_target, path_str.clone(), window, cx);
                } else {
                    handled = false;
                }
            }
            Page::Csv => {
                handled = self
                    .roadmap
                    .as_deref()
                    .is_some_and(|rm| load_text(&rm.rm_body, first, window, cx));
            }
            Page::Json => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.json_input, first, window, cx));
            }
            Page::Format => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.format_input, first, window, cx));
            }
            Page::Jq => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.jq_input, first, window, cx));
            }
            Page::Sql => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.sql_input, first, window, cx));
            }
            Page::Md => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.md_input, first, window, cx));
            }
            Page::Text => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.text_input, first, window, cx));
            }
            Page::Encode => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.encode_input, first, window, cx));
            }
            Page::Jwt => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.jwt_input, first, window, cx));
            }
            Page::Regex => {
                handled = self
                    .dev_forms
                    .as_deref()
                    .is_some_and(|df| load_text(&df.regex_text, first, window, cx));
            }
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

        // Yalnızca başlatılmış form gruplarının placeholder'larını güncelle.
        if let Some(nf) = self.net_forms.as_deref() {
            nf.apply_placeholders(lang, window, cx);
        }
        if let Some(ff) = self.files_forms.as_deref() {
            ff.apply_placeholders(lang, window, cx);
        }
        if let Some(df) = self.dev_forms.as_deref() {
            df.apply_placeholders(lang, window, cx);
        }
        if let Some(vf) = self.vec_forms.as_deref() {
            vf.apply_placeholders(lang, window, cx);
        }
    }
}
