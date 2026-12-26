//! Kod editörü eylemleri: dizin açma, ağaç yenileme, sekme yönetimi, formatlama,
//! kodlama/satır sonu değiştirme ve dosya işlemleri.

use crate::editor_view::{CodeEditorView, EditorModal, EditorTab};
use crate::prelude::*;
use zez::{
    convert_line_endings, create_editor_dir, create_editor_file, delete_editor_entry,
    format_editor_content_ex, list_editor_dir, read_editor_file, rename_editor_entry,
    search_editor_files, validate_entry_name, write_editor_file_with_options, EditorEncoding,
    LineEnding, DEFAULT_MAX_EDITOR_FILE_BYTES,
};

const MAX_RECENT_DIRS: usize = 8;

impl CodeEditorView {
    pub(crate) fn prompt_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::locales::tr("select_a_folder_for_code_editor");
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update_in(cx, |view, window, cx| {
                        view.set_root_dir(dir, true, window, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn set_root_dir(
        &mut self,
        dir: PathBuf,
        persist: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let abs = resolve_absolute_path(&dir);
        if !abs.is_dir() {
            self.status_msg = Some((
                true,
                format!(
                    "{}: {}",
                    crate::locales::tr("folder_not_found"),
                    abs.display()
                )
                .into(),
            ));
            return;
        }
        let dir_changed = self.root_dir.as_ref().is_some_and(|cur| cur != &abs);
        // Önce mevcut çalışma alanının açık klasör/sekme durumunu sakla.
        self.save_current_workspace();

        // Farklı bir dizine geçiliyorsa önceki çalışma alanına ait açık sekmeleri ve durumları temizle.
        let mut closed_dirty_count = 0usize;
        if dir_changed {
            closed_dirty_count = self.tabs.iter().filter(|t| t.dirty).count();
            self.tabs.clear();
            self.active_tab = None;
            self.split_tab = None;
            self.active_diff = None;
            self.git_branch = None;
            self.git_status = None;
            self.git_statuses.clear();
            self.git_commits.clear();
            self.global_search_hits.clear();
            self.global_search_collapsed.clear();
            self.global_search_busy = false;
            self.global_search_gen = self.global_search_gen.wrapping_add(1);
            self.modal = None;
        }

        self.root_dir = Some(abs.clone());
        self.terminal_cwd = Some(abs.clone());
        self.reload_launch_configs();
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(abs.clone());
        self.dir_cache.clear();
        self.load_dir_into_cache(&abs);

        // Hedef çalışma alanında daha önce açılmış klasör ve (dizin değiştiyse) sekmeleri geri yükle.
        let dir_str = abs.display().to_string();
        if let Some(saved_ws) = self.workspaces.get(&dir_str).cloned() {
            for d in saved_ws.expanded_dirs {
                let p = PathBuf::from(d);
                if p.is_dir() && p.starts_with(&abs) {
                    self.expanded_dirs.insert(p.clone());
                    self.load_dir_into_cache(&p);
                }
            }
            if dir_changed {
                for f in saved_ws.open_files {
                    let p = PathBuf::from(f);
                    if p.is_file() && p.starts_with(&abs) {
                        self.open_file_in_tab_internal(p, false, window, cx);
                    }
                }
                if let Some(active_str) = saved_ws.active_file {
                    let active_path = PathBuf::from(active_str);
                    if let Some(idx) = self.tabs.iter().position(|t| t.path == active_path) {
                        self.active_tab = Some(idx);
                    }
                }
            }
        }
        self.refresh_search_results();
        self.invalidate_tree_rows();
        self.recent_dirs.insert(0, dir_str);
        zez::dedup_recent_dirs(&mut self.recent_dirs);
        self.recent_dirs.truncate(MAX_RECENT_DIRS);

        let status_text = if closed_dirty_count > 0 {
            format!(
                "{}: {} (kaydedilmemiş {} sekme kapatıldı)",
                crate::locales::tr("opened_folder"),
                abs.display(),
                closed_dirty_count
            )
        } else {
            format!("{}: {}", crate::locales::tr("opened_folder"), abs.display())
        };
        self.status_msg = Some((false, status_text.into()));

        self.save_current_workspace();
        self.refresh_quick_open_cache(cx);
        self.git_diff_cache.clear();
        self.refresh_git_status_async(cx);
        self.gh_workflows.clear();
        let wf_root = abs.clone();
        let wf_task = cx
            .background_executor()
            .spawn(async move { (wf_root.clone(), zez::discover_github_workflows(&wf_root)) });
        cx.spawn(async move |this, cx| {
            let (wf_root, workflows) = wf_task.await;
            let _ = this.update(cx, |view, cx| {
                if view.root_dir.as_ref() == Some(&wf_root) {
                    view.gh_workflows = workflows;
                    cx.notify();
                }
            });
        })
        .detach();
        self.gh_runs.clear();
        self.gh_error = None;
        self.gh_expanded_runs.clear();
        self.gh_expanded_jobs.clear();
        self.gh_expanded_workflows.clear();
        self.gh_run_jobs.clear();
        self.gh_run_jobs_loading.clear();
        self.gh_run_jobs_errors.clear();
        self.gh_environments.clear();
        self.gh_secrets.clear();
        self.gh_variables.clear();
        self.gh_envs_loaded = false;
        self.gh_secrets_loaded = false;
        self.gh_vars_loaded = false;
        self.gh_envs_error = None;
        self.gh_secrets_error = None;
        self.gh_vars_error = None;
        if self.sidebar_mode == crate::editor_git_ui::EditorSidebarMode::GitHubActions {
            self.refresh_github_actions_async(cx);
        }
        if persist {
            self.emit_config_changed(cx);
        }
    }

    /// UI thread'ini bloklamadan arka planda `git status` çalıştırır.
    /// Aynı anda birden fazla çağrı yığılmaz ve sonuç değişmediyse yeniden çizim yapılmaz.
    pub(crate) fn refresh_git_status_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            if self.git_status.is_some()
                || !self.git_statuses.is_empty()
                || !self.git_commits.is_empty()
            {
                self.git_branch = None;
                self.git_status = None;
                self.git_statuses.clear();
                self.git_commits.clear();
                self.git_diff_cache.clear();
                self.invalidate_tree_rows();
                cx.notify();
            }
            return;
        };
        if self.git_refresh_in_flight {
            self.git_refresh_pending = true;
            return;
        }
        self.git_refresh_in_flight = true;
        self.last_git_poll = std::time::Instant::now();
        let need_log = self.git_commits.is_empty()
            || self.sidebar_mode == crate::editor_git_ui::EditorSidebarMode::SourceControl;
        let task = cx.background_executor().spawn(async move {
            let status = zez::detect_editor_git_status(&root);
            let commits = if status.is_some() && need_log {
                Some(zez::fetch_editor_git_log(&root, 20))
            } else {
                None
            };
            (status, commits)
        });
        cx.spawn(async move |this, cx| {
            let (next, commits_opt) = task.await;
            let _ = this.update(cx, |view, cx| {
                view.git_refresh_in_flight = false;
                let status_changed = view.git_status != next;
                let commits_changed = commits_opt.as_ref().is_some_and(|c| *c != view.git_commits);
                if status_changed || commits_changed {
                    if status_changed {
                        if let Some(st) = next {
                            view.git_branch = Some(st.branch.clone());
                            view.git_statuses = st.files.clone();
                            view.git_status = Some(st);
                        } else {
                            view.git_branch = None;
                            view.git_status = None;
                            view.git_statuses.clear();
                            view.git_commits.clear();
                        }
                        // Durum değiştiği için önbellekteki eski diff'leri temizle.
                        view.git_diff_cache.clear();
                        view.invalidate_tree_rows();
                    }
                    if let Some(commits) = commits_opt {
                        view.git_commits = commits;
                    }
                    cx.notify();
                }
                if view.git_refresh_pending {
                    view.git_refresh_pending = false;
                    view.refresh_git_status_async(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_git_diff_modal(
        &mut self,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_untracked = self
            .git_status
            .as_ref()
            .is_some_and(|st| st.unstaged.iter().any(|c| c.path == file && c.is_untracked));
        self.open_git_diff_in_editor(file, false, is_untracked, window, cx);
    }

    #[allow(dead_code)]
    pub(crate) fn open_ask_project_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.root_dir.is_none() {
            return;
        }
        self.rag_query_input.update(cx, |s, cx| {
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::AskProject);
        cx.notify();
    }

    pub(crate) fn run_project_rag(
        &mut self,
        reindex: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.rag_busy {
            return;
        }
        let q = self.rag_query_input.read(cx).value().to_string();
        self.rag_busy = true;
        self.status_msg = Some((false, crate::locales::tr("running").into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { zez::query_editor_project_rag(&root, &q, reindex, 12) });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, _, cx| {
                view.rag_busy = false;
                match res {
                    Ok(hits) => {
                        let c = hits.len();
                        view.rag_hits = hits;
                        view.status_msg =
                            Some((false, format!("RAG: {} eşleşme bulundu", c).into()));
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn show_lsp_status_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status_msg = Some((false, "LSP durumu kontrol ediliyor...".into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let langs = ["rust", "go", "python", "typescript"];
            let mut lines = Vec::with_capacity(langs.len());
            for lang in langs {
                if let Some(spec) = zez::lsp_server_spec_for_language(lang) {
                    let installed = zez::is_lsp_server_installed(&spec);
                    let mark = if installed { "✓" } else { "✗" };
                    lines.push(format!(
                        "{} {} ({}) — {}",
                        mark,
                        spec.language,
                        spec.program,
                        if installed {
                            "kurulu"
                        } else {
                            spec.install_hint
                        }
                    ));
                }
            }
            lines.join("\n")
        });
        cx.spawn_in(window, async move |this, cx| {
            let text = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.tool_result_state.update(cx, |s, cx| {
                    s.set_value(text, window, cx);
                });
                view.modal = Some(EditorModal::ToolResult {
                    title: crate::locales::tr("lsp_status").to_string(),
                });
                view.status_msg = None;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_lsp_for_active(
        &mut self,
        kind: zez::LspQueryKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        let file = tab.path.clone();
        let lang = tab.language;
        let content = tab.state.read(cx).value().to_string();
        let pos = tab.state.read(cx).cursor_position();
        self.status_msg = Some((false, "LSP sorgulanıyor...".into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            zez::run_lsp_query(
                &root,
                &file,
                lang,
                &content,
                pos.line,
                pos.character,
                kind,
                std::time::Duration::from_secs(8),
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| match res {
                Ok(zez::LspQueryResult::Location {
                    path,
                    line_1,
                    col_1,
                }) => {
                    view.open_file_at_location(path, line_1, Some(col_1), window, cx);
                    view.status_msg = Some((false, format!("LSP → satır {}", line_1).into()));
                    cx.notify();
                }
                Ok(zez::LspQueryResult::HoverText(text)) => {
                    view.tool_result_state.update(cx, |s, cx| {
                        s.set_value(text, window, cx);
                    });
                    view.modal = Some(EditorModal::ToolResult {
                        title: crate::locales::tr("lsp_hover").to_string(),
                    });
                    view.status_msg = None;
                    cx.notify();
                }
                Ok(zez::LspQueryResult::Empty) => {
                    view.status_msg = Some((false, "LSP sonuç döndürmedi.".into()));
                    cx.notify();
                }
                Err(err) => {
                    view.status_msg = Some((true, err.to_string().into()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn run_selection_tool(
        &mut self,
        kind: &str,
        selected: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = selected.trim();
        if input.is_empty() {
            self.status_msg = Some((true, crate::locales::tr("select_text_first").into()));
            cx.notify();
            return;
        }
        let (title, result) = match kind {
            "json" => (
                "JSON Format",
                zez::run_json(input, zez::JsonAction::Format).map_err(|e| e.to_string()),
            ),
            "b64_dec" => (
                "Base64 Decode",
                zez::base64_decode(input)
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                    .map_err(|e| e.to_string()),
            ),
            "b64_enc" => (
                "Base64 Encode",
                Ok(zez::base64_encode(input.as_bytes(), false)),
            ),
            "jwt" => (
                "JWT Decode",
                zez::run_jwt_decode(input)
                    .map(|d| {
                        let notes = if d.time_notes.is_empty() {
                            String::new()
                        } else {
                            format!("\n\n-- Zaman Notları --\n{}", d.time_notes.join("\n"))
                        };
                        format!(
                            "-- Header --\n{}\n\n-- Payload --\n{}{}",
                            d.header_pretty, d.payload_pretty, notes
                        )
                    })
                    .map_err(|e| e.to_string()),
            ),
            "sha256" => {
                let h = zez::run_hash_text(input, zez::HashAlgorithm::Sha256, None);
                ("SHA-256", Ok(h.digest))
            }
            _ => (crate::locales::tr("tool_result"), Ok(input.to_string())),
        };
        let text = match result {
            Ok(out) => out,
            Err(err) => format!("Hata: {}", err),
        };
        self.tool_result_state.update(cx, |s, cx| {
            s.set_value(text, window, cx);
        });
        self.modal = Some(EditorModal::ToolResult {
            title: title.to_string(),
        });
        cx.notify();
    }

    pub(crate) fn refresh_quick_open_cache(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            self.quick_open_gen = self.quick_open_gen.wrapping_add(1);
            self.quick_open_loading = false;
            self.quick_open_files.clear();
            return;
        };
        self.quick_open_gen = self.quick_open_gen.wrapping_add(1);
        let gen = self.quick_open_gen;
        self.quick_open_loading = true;
        let show_hidden = self.show_hidden;
        let ignore_noisy = self.ignore_noisy_dirs;
        let task = cx.background_executor().spawn(async move {
            zez::list_editor_files_recursive(&root, 4000, show_hidden, ignore_noisy)
                .unwrap_or_default()
        });
        cx.spawn(async move |this, cx| {
            let files = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.quick_open_gen != gen {
                    return;
                }
                view.quick_open_loading = false;
                view.quick_open_files = files;
                if matches!(view.modal, Some(EditorModal::QuickOpen)) {
                    let q = view.modal_input.read(cx).value().to_string();
                    view.update_quick_open_results(&q);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn update_quick_open_results(&mut self, query: &str) {
        let Some(root) = self.root_dir.as_ref() else {
            self.quick_open_results.clear();
            self.quick_open_selected = 0;
            return;
        };
        self.quick_open_results =
            zez::fuzzy_search_editor_files(&self.quick_open_files, root, query, 40);
        self.quick_open_selected = 0;
    }

    pub(crate) fn open_quick_open_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.root_dir.is_none() {
            return;
        }
        if self.quick_open_files.is_empty() && !self.quick_open_loading {
            self.refresh_quick_open_cache(cx);
        }
        self.update_quick_open_results("");
        let ph = crate::locales::tr("quick_open_placeholder");
        self.modal_input.update(cx, |s, cx| {
            s.set_placeholder(ph, window, cx);
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::QuickOpen);
        cx.notify();
    }

    pub(crate) fn cycle_active_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.tabs.len();
        if len <= 1 {
            return;
        }
        let cur = self.active_tab.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.active_tab = Some(next);
        self.save_current_workspace();
        self.invalidate_tree_rows();
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn close_other_tabs(&mut self, keep_idx: usize, cx: &mut Context<Self>) {
        if keep_idx >= self.tabs.len() {
            return;
        }
        let to_close: Vec<usize> = (0..self.tabs.len())
            .filter(|&i| i != keep_idx)
            .rev()
            .collect();
        for idx in to_close {
            if self.tabs.get(idx).is_some_and(|t| t.dirty) {
                self.request_close_tab(idx, cx);
                return;
            }
            self.force_close_tab(idx, cx);
        }
    }

    pub(crate) fn close_tabs_to_right(&mut self, keep_idx: usize, cx: &mut Context<Self>) {
        if keep_idx + 1 >= self.tabs.len() {
            return;
        }
        let to_close: Vec<usize> = ((keep_idx + 1)..self.tabs.len()).rev().collect();
        for idx in to_close {
            if self.tabs.get(idx).is_some_and(|t| t.dirty) {
                self.request_close_tab(idx, cx);
                return;
            }
            self.force_close_tab(idx, cx);
        }
    }

    pub(crate) fn close_all_tabs(&mut self, cx: &mut Context<Self>) {
        let to_close: Vec<usize> = (0..self.tabs.len()).rev().collect();
        for idx in to_close {
            if self.tabs.get(idx).is_some_and(|t| t.dirty) {
                self.request_close_tab(idx, cx);
                return;
            }
            self.force_close_tab(idx, cx);
        }
    }

    pub(crate) fn open_global_search_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_global_search_panel(window, cx);
    }

    pub(crate) fn run_global_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let q = self.global_search_input.read(cx).value().to_string();
        let rep = self.global_replace_input.read(cx).value().to_string();
        if q.is_empty() {
            return;
        }
        let opts = self.current_search_options();
        let show_hidden = self.show_hidden;
        let ignore_noisy = self.ignore_noisy_dirs;
        self.status_msg = Some((false, crate::locales::tr("running").into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            zez::replace_in_editor_files_ex(&root, &q, &rep, opts, show_hidden, ignore_noisy)
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| match res {
                Ok((files, count)) => {
                    view.status_msg = Some((
                        false,
                        format!("{} dosyada {} değişiklik yapıldı", files, count).into(),
                    ));
                    view.check_external_file_changes(window.is_window_active(), window, cx);
                    view.run_global_search_async(cx);
                }
                Err(err) => {
                    view.status_msg = Some((true, err.to_string().into()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn reload_tab_from_disk(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (path, preview_kind) = {
            let Some(tab) = self.tabs.get(idx) else {
                return;
            };
            (tab.path.clone(), tab.preview_kind)
        };
        if preview_kind.is_some_and(|k| k.is_binary_viewer()) {
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let tab_name = if let Some(tab) = self.tabs.get_mut(idx) {
                tab.size = size;
                tab.dirty = false;
                tab.disk_changed = false;
                tab.last_disk_mtime = mtime;
                if preview_kind == Some(zez::EditorPreviewKind::Pdf) {
                    tab.pdf_state = Some(crate::editor_preview_ui::PdfTabState::default());
                } else {
                    tab.image_meta = None;
                }
                tab.name.clone()
            } else {
                return;
            };
            if preview_kind == Some(zez::EditorPreviewKind::Pdf) {
                self.start_pdf_load(path, cx);
            } else {
                self.start_image_meta_load(path, cx);
            }
            self.status_msg = Some((
                false,
                format!("{}: {}", crate::locales::tr("reloaded_from_disk"), tab_name).into(),
            ));
            cx.notify();
            return;
        }
        let Ok(loaded) = read_editor_file(&path, DEFAULT_MAX_EDITOR_FILE_BYTES) else {
            return;
        };
        let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let tab_name = if let Some(tab) = self.tabs.get_mut(idx) {
            let name = tab.name.clone();
            tab.encoding = loaded.encoding;
            tab.line_ending = loaded.line_ending;
            tab.size = loaded.size;
            tab.dirty = false;
            tab.disk_changed = false;
            tab.last_disk_mtime = mtime;
            tab.preview_revision = tab.preview_revision.wrapping_add(1);
            tab.preview_pending = false;
            let state = tab.state.clone();
            state.update(cx, |s, cx| {
                s.set_value(loaded.content, window, cx);
            });
            name
        } else {
            return;
        };
        // `set_value` change event `dirty` bayrağını true yapabilir; diskten yeni yüklendiği için temizle.
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.dirty = false;
        }
        self.status_msg = Some((
            false,
            format!("{}: {}", crate::locales::tr("reloaded_from_disk"), tab_name).into(),
        ));
        cx.notify();
    }

    pub(crate) fn check_external_file_changes(
        &mut self,
        window_active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ext_check_in_flight {
            return;
        }
        let snapshots: Vec<(PathBuf, Option<std::time::SystemTime>, bool)> = self
            .tabs
            .iter()
            .map(|t| (t.path.clone(), t.last_disk_mtime, t.dirty))
            .collect();

        let git_interval = if !window_active {
            std::time::Duration::from_secs(30)
        } else if self.sidebar_mode == crate::editor_git_ui::EditorSidebarMode::SourceControl {
            std::time::Duration::from_secs(10)
        } else {
            std::time::Duration::from_secs(15)
        };
        let git_due = self.root_dir.is_some() && self.last_git_poll.elapsed() >= git_interval;

        if snapshots.is_empty() {
            if git_due {
                self.refresh_git_status_async(cx);
            }
            return;
        }

        self.ext_check_in_flight = true;
        let task = cx.background_executor().spawn(async move {
            let mut results = Vec::with_capacity(snapshots.len());
            for (path, prev_mtime, dirty) in snapshots {
                let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
                results.push((path, prev_mtime, mtime, dirty));
            }
            results
        });

        cx.spawn_in(window, async move |this, cx| {
            let results = task.await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.ext_check_in_flight = false;
                let mut to_reload = Vec::new();
                let mut any_flagged = false;
                let mut any_disk_change = false;
                for (path, prev_mtime, cur_mtime, was_dirty) in results {
                    let Some(cur) = cur_mtime else {
                        continue;
                    };
                    let Some((idx, tab)) = view
                        .tabs
                        .iter_mut()
                        .enumerate()
                        .find(|(_, t)| t.path == path)
                    else {
                        continue;
                    };
                    if let Some(prev) = prev_mtime {
                        if cur != prev {
                            any_disk_change = true;
                            if tab.dirty || was_dirty {
                                if !tab.disk_changed {
                                    tab.disk_changed = true;
                                    any_flagged = true;
                                }
                            } else {
                                to_reload.push(idx);
                            }
                        }
                    } else if tab.last_disk_mtime.is_none() {
                        tab.last_disk_mtime = Some(cur);
                    }
                }
                if any_disk_change || git_due {
                    view.refresh_git_status_async(cx);
                }
                for idx in to_reload {
                    view.reload_tab_from_disk(idx, window, cx);
                }
                if any_flagged {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_file_at_location(
        &mut self,
        path: PathBuf,
        line_1: u32,
        col_1: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_in_tab(path.clone(), window, cx);
        if let Some(tab) = self.tabs.iter().find(|t| t.path == path) {
            let pos = gpui_kit::component::input::Position {
                line: line_1.saturating_sub(1),
                character: col_1.unwrap_or(1).saturating_sub(1),
            };
            tab.state.update(cx, |s, cx| {
                s.set_cursor_position(pos, window, cx);
                s.focus(window, cx);
            });
            cx.notify();
        }
    }

    pub(crate) fn load_dir_into_cache(&mut self, dir: &PathBuf) {
        match list_editor_dir(dir, self.show_hidden, self.ignore_noisy_dirs) {
            Ok(entries) => {
                self.dir_cache.insert(dir.clone(), entries);
                self.invalidate_tree_rows();
            }
            Err(err) => {
                self.status_msg = Some((true, err.to_string().into()));
            }
        }
    }

    pub(crate) fn toggle_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.expanded_dirs.contains(&dir) {
            self.expanded_dirs.remove(&dir);
        } else {
            self.expanded_dirs.insert(dir.clone());
            if !self.dir_cache.contains_key(&dir) {
                self.load_dir_into_cache(&dir);
            }
        }
        self.save_current_workspace();
        self.invalidate_tree_rows();
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn refresh_tree(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        let expanded: Vec<PathBuf> = self
            .expanded_dirs
            .iter()
            .filter(|p| p.is_dir())
            .cloned()
            .collect();
        self.dir_cache.clear();
        self.expanded_dirs = expanded.into_iter().collect();
        self.expanded_dirs.insert(root);
        let to_load: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
        for dir in to_load {
            self.load_dir_into_cache(&dir);
        }
        self.refresh_search_results();
        self.invalidate_tree_rows();
        self.refresh_quick_open_cache(cx);
        self.refresh_git_status_async(cx);
        cx.notify();
    }

    pub(crate) fn refresh_search_results(&mut self) {
        let q = self.tree_filter_text.trim();
        let Some(root) = self.root_dir.as_ref() else {
            self.search_results.clear();
            return;
        };
        if q.is_empty() {
            self.search_results.clear();
            return;
        }
        self.search_results =
            search_editor_files(root, q, 150, self.show_hidden, self.ignore_noisy_dirs)
                .unwrap_or_default();
    }

    pub(crate) fn open_file_in_tab(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_in_tab_with_mode(path, true, false, window, cx);
    }

    pub(crate) fn open_file_preview_in_tab(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_in_tab_with_mode(path, true, true, window, cx);
    }

    pub(crate) fn open_file_in_tab_internal(
        &mut self,
        path: PathBuf,
        persist: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_in_tab_with_mode(path, persist, false, window, cx);
    }

    fn insert_or_replace_tab(&mut self, tab: EditorTab, is_preview: bool) -> usize {
        if is_preview {
            if let Some(replace_idx) = self.tabs.iter().position(|t| t.is_preview && !t.dirty) {
                let replaced = std::mem::replace(&mut self.tabs[replace_idx], tab);
                if let Some(root) = self.root_dir.as_ref() {
                    zez::notify_lsp_did_close(root, &replaced.path, replaced.language);
                }
                return replace_idx;
            }
        }
        self.tabs.push(tab);
        self.tabs.len() - 1
    }

    fn open_file_in_tab_with_mode(
        &mut self,
        path: PathBuf,
        persist: bool,
        is_preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(existing_idx) = self.tabs.iter().position(|t| t.path == path) {
            if !is_preview {
                if let Some(tab) = self.tabs.get_mut(existing_idx) {
                    tab.is_preview = false;
                }
            }
            self.active_diff = None;
            self.active_tab = Some(existing_idx);
            self.status_msg = None;
            if persist {
                self.save_current_workspace();
                self.emit_config_changed(cx);
            }
            cx.notify();
            return;
        }

        let preview_kind = zez::detect_editor_preview_kind(&path);
        if preview_kind.is_some_and(|k| k.is_binary_viewer()) {
            if !path.exists() {
                self.status_msg = Some((
                    true,
                    format!(
                        "{}: {}",
                        crate::locales::tr("folder_not_found"),
                        path.display()
                    )
                    .into(),
                ));
                cx.notify();
                return;
            }
            if path.is_dir() {
                return;
            }
            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let last_disk_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let state = cx.new(|cx| EditorState::new(window, cx).default_value(""));
            let sub = cx.subscribe_in(&state, window, |_, _, _: &InputEvent, _, _| {});
            let is_pdf = preview_kind == Some(zez::EditorPreviewKind::Pdf);
            let lang_id = if is_pdf { "pdf" } else { "image" };
            let load_path = path.clone();

            let new_tab = EditorTab {
                path,
                name,
                language: lang_id,
                encoding: EditorEncoding::Utf8,
                line_ending: LineEnding::Lf,
                size,
                dirty: false,
                is_preview,
                edit_gen: 0,
                last_disk_mtime,
                disk_changed: false,
                preview_kind,
                preview_mode: crate::editor_preview_ui::EditorPreviewMode::Preview,
                preview_zoom: 1.0,
                preview_revision: 0,
                preview_debounce_gen: 0,
                preview_pending: false,
                preview_cache: std::cell::RefCell::new(
                    crate::editor_preview_ui::PreviewRenderCache::default(),
                ),
                preview_scroll_handle: ScrollHandle::new(),
                image_meta: None,
                image_zoom: None,
                image_show_exif: false,
                pdf_state: is_pdf.then(crate::editor_preview_ui::PdfTabState::default),
                state,
                _subscription: sub,
            };
            let tab_idx = self.insert_or_replace_tab(new_tab, is_preview);
            self.active_diff = None;
            self.active_tab = Some(tab_idx);
            self.status_msg = None;
            if is_pdf {
                self.start_pdf_load(load_path, cx);
            } else {
                self.start_image_meta_load(load_path, cx);
            }
            if persist {
                self.save_current_workspace();
                self.emit_config_changed(cx);
            }
            cx.notify();
            return;
        }

        let loaded = match read_editor_file(&path, DEFAULT_MAX_EDITOR_FILE_BYTES) {
            Ok(data) => data,
            Err(err) => {
                self.status_msg = Some((true, err.to_string().into()));
                cx.notify();
                return;
            }
        };

        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let lang_id = loaded.language;
        let encoding = loaded.encoding;
        let line_ending = loaded.line_ending;
        let content = loaded.content;
        let size = loaded.size;
        let word_wrap = self.word_wrap;
        let show_ln = self.show_line_numbers;

        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(lang_id)
                .line_number(show_ln)
                .soft_wrap(word_wrap)
                .searchable(true)
                .folding(true)
                .default_value(content)
        });

        let tab_path = path.clone();
        let tab_lang = lang_id;
        let last_disk_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let sub = cx.subscribe_in(
            &state,
            window,
            move |this, state_entity, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(root) = this.root_dir.as_ref() {
                        // İlgili (root, language) için aktif LSP oturumu yoksa sıfır tahsisle hemen döner.
                        if zez::has_active_lsp_session(root, tab_lang) {
                            let content = state_entity.read(cx).value().to_string();
                            zez::notify_lsp_did_change(root, &tab_path, tab_lang, &content);
                        }
                    }
                    let mut schedule_preview_gen: Option<(PathBuf, u64)> = None;
                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.path == tab_path) {
                        tab.edit_gen = tab.edit_gen.wrapping_add(1);
                        if tab.preview_kind.is_some_and(|k| k.supports_source_toggle()) {
                            if tab.preview_mode == crate::editor_preview_ui::EditorPreviewMode::Code
                            {
                                tab.preview_revision = tab.preview_revision.wrapping_add(1);
                                tab.preview_pending = false;
                            } else {
                                tab.preview_pending = true;
                                tab.preview_debounce_gen = tab.preview_debounce_gen.wrapping_add(1);
                                schedule_preview_gen =
                                    Some((tab.path.clone(), tab.preview_debounce_gen));
                            }
                        }
                        if !tab.dirty {
                            tab.dirty = true;
                            tab.is_preview = false;
                            cx.notify();
                        } else if tab.is_preview {
                            tab.is_preview = false;
                            cx.notify();
                        }
                    }
                    if let Some((pv_path, pv_gen)) = schedule_preview_gen {
                        cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(
                                    crate::editor_preview_ui::PREVIEW_CONTENT_DEBOUNCE_MS,
                                ))
                                .await;
                            let _ = this.update_in(cx, |view, _, cx| {
                                if let Some(tab) = view.tabs.iter_mut().find(|t| t.path == pv_path)
                                {
                                    if tab.preview_debounce_gen == pv_gen && tab.preview_pending {
                                        tab.preview_pending = false;
                                        tab.preview_revision = tab.preview_revision.wrapping_add(1);
                                        cx.notify();
                                    }
                                }
                            });
                        })
                        .detach();
                    }
                    if this.auto_save {
                        this.auto_save_gen = this.auto_save_gen.wrapping_add(1);
                        let gen = this.auto_save_gen;
                        cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(1500))
                                .await;
                            let _ = this.update_in(cx, |view, window, cx| {
                                if view.auto_save && view.auto_save_gen == gen {
                                    view.save_all_tabs(window, cx);
                                }
                            });
                        })
                        .detach();
                    }
                }
            },
        );

        let new_tab = EditorTab {
            path,
            name,
            language: lang_id,
            encoding,
            line_ending,
            size,
            dirty: false,
            is_preview,
            edit_gen: 0,
            last_disk_mtime,
            disk_changed: false,
            preview_kind,
            preview_mode: crate::editor_preview_ui::EditorPreviewMode::Code,
            preview_zoom: 1.0,
            preview_revision: 0,
            preview_debounce_gen: 0,
            preview_pending: false,
            preview_cache: std::cell::RefCell::new(
                crate::editor_preview_ui::PreviewRenderCache::default(),
            ),
            preview_scroll_handle: ScrollHandle::new(),
            image_meta: None,
            image_zoom: None,
            image_show_exif: false,
            pdf_state: None,
            state,
            _subscription: sub,
        };
        let tab_idx = self.insert_or_replace_tab(new_tab, is_preview);
        self.active_diff = None;
        self.active_tab = Some(tab_idx);
        self.status_msg = None;
        if persist {
            self.save_current_workspace();
            self.emit_config_changed(cx);
        }
        cx.notify();
    }

    pub(crate) fn save_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.active_tab {
            self.save_tab_async(idx, false, window, cx);
        }
    }

    pub(crate) fn save_tab_and_close(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_tab_async(idx, true, window, cx);
    }

    pub(crate) fn save_all_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dirty_paths: Vec<PathBuf> = self
            .tabs
            .iter()
            .filter(|t| t.dirty && !t.is_binary_preview())
            .map(|t| t.path.clone())
            .collect();
        if dirty_paths.is_empty() {
            return;
        }
        let count = dirty_paths.len();
        for path in dirty_paths {
            if let Some(idx) = self.tabs.iter().position(|t| t.path == path) {
                self.save_tab_async(idx, false, window, cx);
            }
        }
        self.status_msg = Some((
            false,
            format!("{} {}", count, crate::locales::tr("file_s_saved")).into(),
        ));
        cx.notify();
    }

    /// Kayıt ve `format_on_save` işlemini UI thread'ini bloklamadan arka planda çalıştırır.
    /// `edit_gen` eşleşmezse kullanıcının kayıt sırasındaki yeni düzenlemesi ezilmez (`dirty` kalır).
    pub(crate) fn save_tab_async(
        &mut self,
        idx: usize,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        let path = tab.path.clone();
        let original_content = tab.state.read(cx).value().to_string();
        let encoding = tab.encoding;
        let line_ending = tab.line_ending;
        let name = tab.name.clone();
        let lang_id = tab.language;
        let start_edit_gen = tab.edit_gen;
        let do_format = self.format_on_save;

        let task_path = path.clone();
        let task_name = name.clone();
        let task_orig = original_content.clone();
        let task_root = self.root_dir.clone();
        let task = cx.background_executor().spawn(async move {
            let mut final_content = task_orig.clone();
            let mut formatted_changed = false;
            if do_format {
                if let Ok((formatted, _)) =
                    format_editor_content_ex(&task_orig, lang_id, line_ending, Some(&task_name))
                {
                    if formatted != task_orig {
                        final_content = formatted;
                        formatted_changed = true;
                    }
                }
            }
            let written_bytes =
                write_editor_file_with_options(&task_path, &final_content, encoding, line_ending)?;
            if let Some(root) = task_root.as_deref() {
                zez::notify_lsp_did_save(root, &task_path, lang_id, &final_content);
            }
            let mtime = fs::metadata(&task_path).and_then(|m| m.modified()).ok();
            Ok::<_, anyhow::Error>((written_bytes, mtime, final_content, formatted_changed))
        });

        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| match res {
                Ok((written_bytes, mtime, final_content, formatted_changed)) => {
                    let Some(cur_idx) = view.tabs.iter().position(|t| t.path == path) else {
                        return;
                    };
                    let still_same_gen = view.tabs[cur_idx].edit_gen == start_edit_gen;
                    if formatted_changed && still_same_gen && !close_after {
                        let state = view.tabs[cur_idx].state.clone();
                        state.update(cx, |s, cx| {
                            s.set_value(final_content, window, cx);
                        });
                        // `set_value` tarafından tetiklenen Change olayının artırdığı edit_gen'i eşle.
                        if let Some(tab) = view.tabs.get_mut(cur_idx) {
                            tab.dirty = false;
                            tab.disk_changed = false;
                            tab.last_disk_mtime = mtime;
                            tab.size = written_bytes;
                            tab.preview_revision = tab.preview_revision.wrapping_add(1);
                            tab.preview_pending = false;
                        }
                    } else if let Some(tab) = view.tabs.get_mut(cur_idx) {
                        if still_same_gen {
                            tab.dirty = false;
                        }
                        tab.disk_changed = false;
                        tab.last_disk_mtime = mtime;
                        tab.size = written_bytes;
                    }
                    if name.eq_ignore_ascii_case("launch.json") {
                        view.reload_launch_configs();
                    }
                    if path == zez::zez_settings_path() || path == zez::zez_keybindings_path() {
                        view.reload_user_preferences(window, cx);
                    }
                    view.status_msg = Some((
                        false,
                        format!(
                            "{}: {} ({}, {})",
                            crate::locales::tr("saved"),
                            name,
                            encoding.label(),
                            line_ending.label()
                        )
                        .into(),
                    ));
                    view.refresh_git_status_async(cx);
                    if close_after && still_same_gen {
                        view.force_close_tab(cur_idx, cx);
                    } else {
                        cx.notify();
                    }
                }
                Err(err) => {
                    view.status_msg = Some((true, err.to_string().into()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn format_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        let path = tab.path.clone();
        let current = tab.state.read(cx).value().to_string();
        let lang_id = tab.language;
        let eol = tab.line_ending;
        let tab_name = tab.name.clone();
        let start_edit_gen = tab.edit_gen;

        let task_current = current.clone();
        let task = cx.background_executor().spawn(async move {
            format_editor_content_ex(&task_current, lang_id, eol, Some(&tab_name))
        });

        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, window, cx| match res {
                Ok((formatted, label)) => {
                    let Some(cur_idx) = view.tabs.iter().position(|t| t.path == path) else {
                        return;
                    };
                    if view.tabs[cur_idx].edit_gen != start_edit_gen {
                        view.status_msg = Some((
                            false,
                            "Dosya biçimlendirme sırasında değişti; işlem iptal edildi.".into(),
                        ));
                        cx.notify();
                        return;
                    }
                    if formatted != current {
                        let state = view.tabs[cur_idx].state.clone();
                        state.update(cx, |s, cx| {
                            s.set_value(formatted, window, cx);
                        });
                        if let Some(tab) = view.tabs.get_mut(cur_idx) {
                            tab.dirty = true;
                            tab.preview_revision = tab.preview_revision.wrapping_add(1);
                            tab.preview_pending = false;
                        }
                        view.status_msg = Some((false, label.into()));
                    } else {
                        view.status_msg = Some((
                            false,
                            crate::locales::tr("file_is_already_formatted").into(),
                        ));
                    }
                    cx.notify();
                }
                Err(err) => {
                    view.status_msg = Some((true, err.to_string().into()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn toggle_active_line_ending(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        let next = tab.line_ending.toggle();
        self.set_active_line_ending(next, window, cx);
    }

    pub(crate) fn set_active_line_ending(
        &mut self,
        ending: LineEnding,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        if tab.line_ending == ending {
            return;
        }
        tab.line_ending = ending;
        tab.dirty = true;
        let current = tab.state.read(cx).value().to_string();
        let converted = convert_line_endings(&current, ending);
        if converted != current {
            tab.preview_revision = tab.preview_revision.wrapping_add(1);
            tab.preview_pending = false;
            tab.state.update(cx, |s, cx| {
                s.set_value(converted, window, cx);
            });
        }
        self.status_msg = Some((
            false,
            format!(
                "{}: {}",
                crate::locales::tr("line_ending_set_to"),
                ending.label()
            )
            .into(),
        ));
        cx.notify();
    }

    pub(crate) fn set_active_encoding(&mut self, encoding: EditorEncoding, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(idx) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        if tab.encoding == encoding {
            return;
        }
        tab.encoding = encoding;
        tab.dirty = true;
        self.status_msg = Some((
            false,
            format!(
                "{}: {} ({})",
                crate::locales::tr("encoding_set_to"),
                encoding.label(),
                crate::locales::tr("save_to_apply")
            )
            .into(),
        ));
        cx.notify();
    }

    pub(crate) fn toggle_word_wrap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.word_wrap = !self.word_wrap;
        let wrap = self.word_wrap;
        for tab in &self.tabs {
            tab.state.update(cx, |s, cx| {
                s.set_soft_wrap(wrap, window, cx);
            });
        }
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn toggle_line_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_line_numbers = !self.show_line_numbers;
        let show = self.show_line_numbers;
        for tab in &self.tabs {
            tab.state.update(cx, |s, cx| {
                s.set_line_number(show, window, cx);
            });
        }
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn adjust_font_size(&mut self, delta: f32, cx: &mut Context<Self>) {
        let next = (self.font_size + delta).clamp(10.0, 28.0);
        if (next - self.font_size).abs() > f32::EPSILON {
            self.font_size = next;
            self.emit_config_changed(cx);
            cx.notify();
        }
    }

    pub(crate) fn reset_font_size(&mut self, cx: &mut Context<Self>) {
        self.font_size = 13.0;
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn open_encoding_modal(&mut self, cx: &mut Context<Self>) {
        if self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .is_some_and(|t| !t.is_binary_preview())
        {
            self.modal = Some(EditorModal::EncodingAndEol);
            cx.notify();
        }
    }

    pub(crate) fn open_go_to_line_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        if tab.is_binary_preview() {
            return;
        }
        let text = tab.state.read(cx).value();
        let max_lines = text.lines().count().max(1);
        let ph = format!("1..{}", max_lines);
        self.modal_input.update(cx, |s, cx| {
            s.set_placeholder(ph, window, cx);
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::GoToLine { max_lines });
        cx.notify();
    }

    pub(crate) fn request_close_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        if tab.dirty {
            self.modal = Some(EditorModal::ConfirmCloseDirty {
                tab_index: idx,
                name: tab.name.clone(),
            });
            cx.notify();
        } else {
            self.force_close_tab(idx, cx);
        }
    }

    pub(crate) fn force_close_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        let closed = self.tabs.remove(idx);
        if let Some(root) = self.root_dir.as_ref() {
            zez::notify_lsp_did_close(root, &closed.path, closed.language);
        }
        if let Some(si) = self.split_tab {
            if si == idx {
                self.split_tab = None;
            } else if si > idx {
                self.split_tab = Some(si - 1);
            }
        }
        self.active_tab = if self.tabs.is_empty() {
            None
        } else if let Some(active) = self.active_tab {
            if active == idx {
                Some(idx.min(self.tabs.len() - 1))
            } else if active > idx {
                Some(active - 1)
            } else {
                Some(active)
            }
        } else {
            Some(0)
        };
        self.save_current_workspace();
        self.invalidate_tree_rows();
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn open_new_file_modal(
        &mut self,
        parent_dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ph = crate::locales::tr("example_rs");
        self.modal_input.update(cx, |s, cx| {
            s.set_placeholder(ph, window, cx);
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::NewFile { parent_dir });
        cx.notify();
    }

    pub(crate) fn open_new_dir_modal(
        &mut self,
        parent_dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ph = crate::locales::tr("new_folder");
        self.modal_input.update(cx, |s, cx| {
            s.set_placeholder(ph, window, cx);
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::NewDir { parent_dir });
        cx.notify();
    }

    pub(crate) fn open_rename_modal(
        &mut self,
        target: PathBuf,
        current_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal_input.update(cx, |s, cx| {
            s.set_value(current_name.clone(), window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(EditorModal::Rename {
            target,
            current_name,
        });
        cx.notify();
    }

    pub(crate) fn open_delete_modal(
        &mut self,
        target: PathBuf,
        name: String,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(EditorModal::ConfirmDelete {
            target,
            name,
            is_dir,
        });
        cx.notify();
    }

    pub(crate) fn submit_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let input_val = self.modal_input.read(cx).value().to_string();

        match modal {
            EditorModal::NewFile { parent_dir } => {
                let name = match validate_entry_name(&input_val) {
                    Ok(n) => n.to_string(),
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                        cx.notify();
                        return;
                    }
                };
                let path = parent_dir.join(&name);
                match create_editor_file(&path) {
                    Ok(()) => {
                        self.expanded_dirs.insert(parent_dir);
                        self.save_current_workspace();
                        self.refresh_tree(cx);
                        self.open_file_in_tab(path, window, cx);
                        self.status_msg = Some((
                            false,
                            format!("{}: {}", crate::locales::tr("created"), name).into(),
                        ));
                    }
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                    }
                }
            }
            EditorModal::NewDir { parent_dir } => {
                let name = match validate_entry_name(&input_val) {
                    Ok(n) => n.to_string(),
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                        cx.notify();
                        return;
                    }
                };
                let path = parent_dir.join(&name);
                match create_editor_dir(&path) {
                    Ok(()) => {
                        self.expanded_dirs.insert(parent_dir);
                        self.expanded_dirs.insert(path);
                        self.save_current_workspace();
                        self.refresh_tree(cx);
                        self.emit_config_changed(cx);
                        self.status_msg = Some((
                            false,
                            format!("{}: {}", crate::locales::tr("folder_created"), name).into(),
                        ));
                    }
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                    }
                }
            }
            EditorModal::Rename { target, .. } => {
                let new_name = match validate_entry_name(&input_val) {
                    Ok(n) => n.to_string(),
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                        cx.notify();
                        return;
                    }
                };
                let Some(parent) = target.parent() else {
                    return;
                };
                let new_path = parent.join(&new_name);
                match rename_editor_entry(&target, &new_path) {
                    Ok(()) => {
                        for tab in &mut self.tabs {
                            if tab.path == target {
                                tab.path = new_path.clone();
                                tab.name = new_name.clone();
                                let new_lang = zez::detect_editor_language(&new_path);
                                tab.language = new_lang;
                                tab.preview_kind = zez::detect_editor_preview_kind(&new_path);
                                tab.preview_revision = tab.preview_revision.wrapping_add(1);
                                tab.preview_pending = false;
                                tab.preview_cache.borrow_mut().clear();
                                tab.state.update(cx, |s, cx| {
                                    s.set_highlighter(new_lang, cx);
                                });
                            } else if tab.path.starts_with(&target) {
                                if let Ok(rel) = tab.path.strip_prefix(&target) {
                                    tab.path = new_path.join(rel);
                                }
                            }
                        }
                        if self.expanded_dirs.remove(&target) {
                            self.expanded_dirs.insert(new_path);
                        }
                        self.save_current_workspace();
                        self.refresh_tree(cx);
                        self.emit_config_changed(cx);
                        self.status_msg = Some((
                            false,
                            format!("{}: {}", crate::locales::tr("renamed"), new_name).into(),
                        ));
                    }
                    Err(e) => {
                        self.status_msg = Some((true, e.to_string().into()));
                    }
                }
            }
            EditorModal::GoToLine { max_lines } => {
                let parsed = input_val.trim().parse::<usize>();
                match parsed {
                    Ok(line_1) if line_1 >= 1 => {
                        let target_line = line_1.min(max_lines);
                        if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
                            let pos = gpui_kit::component::input::Position {
                                line: (target_line - 1) as u32,
                                character: 0,
                            };
                            tab.state.update(cx, |s, cx| {
                                s.set_cursor_position(pos, window, cx);
                            });
                            self.status_msg = Some((
                                false,
                                format!("{} {}", crate::locales::tr("line"), target_line).into(),
                            ));
                        }
                    }
                    _ => {
                        self.status_msg =
                            Some((true, crate::locales::tr("invalid_line_number").into()));
                    }
                }
            }
            EditorModal::QuickOpen => {
                if let Some(entry) = self
                    .quick_open_results
                    .get(self.quick_open_selected)
                    .or_else(|| self.quick_open_results.first())
                {
                    let p = entry.path.clone();
                    self.open_file_in_tab(p, window, cx);
                }
            }
            EditorModal::GitBranchPicker => {
                self.submit_git_branch_picker(window, cx);
            }
            EditorModal::GitCreateBranch { start_point } => {
                self.run_git_create_branch(input_val, start_point, window, cx);
            }
            EditorModal::GitCheckoutDetached => {
                self.run_git_checkout_detached(input_val, window, cx);
            }
            EditorModal::ConfirmDelete { target, name, .. } => match delete_editor_entry(&target) {
                Ok(()) => {
                    let mut idx = self.tabs.len();
                    while idx > 0 {
                        idx -= 1;
                        if self.tabs[idx].path == target || self.tabs[idx].path.starts_with(&target)
                        {
                            self.force_close_tab(idx, cx);
                        }
                    }
                    self.expanded_dirs
                        .retain(|p| p != &target && !p.starts_with(&target));
                    self.save_current_workspace();
                    self.refresh_tree(cx);
                    self.emit_config_changed(cx);
                    self.status_msg = Some((
                        false,
                        format!("{}: {}", crate::locales::tr("deleted"), name).into(),
                    ));
                }
                Err(e) => {
                    self.status_msg = Some((true, e.to_string().into()));
                }
            },
            EditorModal::ConfirmCloseDirty { .. }
            | EditorModal::EncodingAndEol
            | EditorModal::TriggerWorkflow { .. }
            | EditorModal::ConfirmGitDiscard { .. }
            | EditorModal::ActionsLog { .. }
            | EditorModal::ActionsSettingEdit { .. }
            | EditorModal::ConfirmActionsSettingDelete { .. }
            | EditorModal::ToolResult { .. }
            | EditorModal::AskProject
            | EditorModal::LaunchConfigs
            | EditorModal::Preferences => {}
        }
        cx.notify();
    }
}
