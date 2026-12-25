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
                    let _ = this.update_in(cx, |view, _, cx| {
                        view.set_root_dir(dir, true, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn set_root_dir(&mut self, dir: PathBuf, persist: bool, cx: &mut Context<Self>) {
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
        // Önce mevcut çalışma alanının açık klasör/sekme durumunu sakla.
        self.save_current_workspace();

        self.root_dir = Some(abs.clone());
        self.terminal_cwd = Some(abs.clone());
        self.reload_launch_configs();
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(abs.clone());
        self.dir_cache.clear();
        self.load_dir_into_cache(&abs);

        // Hedef çalışma alanında daha önce açılmış klasörleri geri yükle.
        let dir_str = abs.display().to_string();
        if let Some(saved_ws) = self.workspaces.get(&dir_str).cloned() {
            for d in saved_ws.expanded_dirs {
                let p = PathBuf::from(d);
                if p.is_dir() && p.starts_with(&abs) {
                    self.expanded_dirs.insert(p.clone());
                    self.load_dir_into_cache(&p);
                }
            }
        }
        self.refresh_search_results();

        self.recent_dirs.retain(|d| d != &dir_str);
        self.recent_dirs.insert(0, dir_str);
        self.recent_dirs.truncate(MAX_RECENT_DIRS);

        self.status_msg = Some((
            false,
            format!("{}: {}", crate::locales::tr("opened_folder"), abs.display()).into(),
        ));

        self.save_current_workspace();
        if persist {
            self.emit_config_changed(cx);
        }
    }

    pub(crate) fn load_dir_into_cache(&mut self, dir: &PathBuf) {
        match list_editor_dir(dir, self.show_hidden, self.ignore_noisy_dirs) {
            Ok(entries) => {
                self.dir_cache.insert(dir.clone(), entries);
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
        self.open_file_in_tab_internal(path, true, window, cx);
    }

    pub(crate) fn open_file_in_tab_internal(
        &mut self,
        path: PathBuf,
        persist: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(existing_idx) = self.tabs.iter().position(|t| t.path == path) {
            self.active_tab = Some(existing_idx);
            self.status_msg = None;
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
        let sub = cx.subscribe(&state, move |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(tab) = this.tabs.iter_mut().find(|t| t.path == tab_path) {
                    if !tab.dirty {
                        tab.dirty = true;
                        cx.notify();
                    }
                }
            }
        });

        self.tabs.push(EditorTab {
            path,
            name,
            language: lang_id,
            encoding,
            line_ending,
            size,
            dirty: false,
            state,
            _subscription: sub,
        });
        self.active_tab = Some(self.tabs.len() - 1);
        self.status_msg = None;
        if persist {
            self.save_current_workspace();
            self.emit_config_changed(cx);
        }
        cx.notify();
    }

    pub(crate) fn save_active_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(idx) = self.active_tab {
            self.save_tab(idx, cx);
        }
    }

    pub(crate) fn save_all_tabs(&mut self, cx: &mut Context<Self>) {
        let dirty_indices: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.dirty.then_some(i))
            .collect();
        if dirty_indices.is_empty() {
            return;
        }
        let mut saved = 0usize;
        for idx in dirty_indices {
            if self.save_tab(idx, cx) {
                saved += 1;
            }
        }
        self.status_msg = Some((
            false,
            format!("{} {}", saved, crate::locales::tr("file_s_saved")).into(),
        ));
        cx.notify();
    }

    pub(crate) fn save_tab(&mut self, idx: usize, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tabs.get(idx) else {
            return false;
        };
        let path = tab.path.clone();
        let content = tab.state.read(cx).value().to_string();
        let encoding = tab.encoding;
        let line_ending = tab.line_ending;
        let name = tab.name.clone();

        match write_editor_file_with_options(&path, &content, encoding, line_ending) {
            Ok(written_bytes) => {
                if let Some(tab) = self.tabs.get_mut(idx) {
                    tab.dirty = false;
                    tab.size = written_bytes;
                }
                if name.eq_ignore_ascii_case("launch.json") {
                    self.reload_launch_configs();
                }
                self.status_msg = Some((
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
                cx.notify();
                true
            }
            Err(err) => {
                self.status_msg = Some((true, err.to_string().into()));
                cx.notify();
                false
            }
        }
    }

    pub(crate) fn format_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            return;
        };
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        let current = tab.state.read(cx).value().to_string();
        let lang_id = tab.language;
        let eol = tab.line_ending;
        let tab_name = tab.name.clone();
        let state = tab.state.clone();

        match format_editor_content_ex(&current, lang_id, eol, Some(&tab_name)) {
            Ok((formatted, label)) => {
                if formatted != current {
                    state.update(cx, |s, cx| {
                        s.set_value(formatted, window, cx);
                    });
                    if let Some(tab) = self.tabs.get_mut(idx) {
                        tab.dirty = true;
                    }
                    self.status_msg = Some((false, label.into()));
                } else {
                    self.status_msg = Some((
                        false,
                        crate::locales::tr("file_is_already_formatted").into(),
                    ));
                }
            }
            Err(err) => {
                self.status_msg = Some((true, err.to_string().into()));
            }
        }
        cx.notify();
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
        if tab.line_ending == ending {
            return;
        }
        tab.line_ending = ending;
        tab.dirty = true;
        let current = tab.state.read(cx).value().to_string();
        let converted = convert_line_endings(&current, ending);
        if converted != current {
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
        if self.active_tab.is_some() {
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
        self.tabs.remove(idx);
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
            | EditorModal::LaunchConfigs => {}
        }
        cx.notify();
    }
}
