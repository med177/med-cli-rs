//! Bağımsız yerleşik kod editörü görünümü (`CodeEditorView`).
//!
//! Mevcut 87 araçlı `MedCliApp` araç kutusundan ayrı bir kök görünüm olarak çalışır.
//! Dizin ağacı, çoklu sekme ve `gpui-kit` `Editor` (`tree-sitter`) bileşenini barındırır.

use crate::prelude::*;
use zez::{detect_editor_language_label, format_bytes, EditorEncoding, EditorEntry, LineEnding};

/// `CodeEditorView` tarafından üst `AppShell`'e iletilen gezinme ve ayar olayları.
#[derive(Clone, Debug)]
pub(crate) enum EditorShellEvent {
    ConfigChanged {
        dark_mode: bool,
        lang: Lang,
        recent_editor_dirs: Vec<String>,
        last_editor_dir: Option<String>,
        last_editor_files: Vec<String>,
        editor_font_size: f32,
    },
}

/// Editörde açık olan tek bir dosya sekmesi.
pub(crate) struct EditorTab {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) language: &'static str,
    pub(crate) encoding: EditorEncoding,
    pub(crate) line_ending: LineEnding,
    pub(crate) size: u64,
    pub(crate) dirty: bool,
    pub(crate) state: Entity<EditorState>,
    pub(crate) _subscription: Subscription,
}

/// Editör içi modal diyalog türleri.
pub(crate) enum EditorModal {
    NewFile {
        parent_dir: PathBuf,
    },
    NewDir {
        parent_dir: PathBuf,
    },
    Rename {
        target: PathBuf,
        current_name: String,
    },
    ConfirmDelete {
        target: PathBuf,
        name: String,
        is_dir: bool,
    },
    ConfirmCloseDirty {
        tab_index: usize,
        name: String,
    },
    GoToLine {
        max_lines: usize,
    },
    EncodingAndEol,
    LaunchConfigs,
}

/// Ağaç satırı için düzleştirilmiş görünüm modeli.
pub(crate) struct FlatTreeRow {
    pub(crate) entry: EditorEntry,
    pub(crate) depth: usize,
    pub(crate) is_expanded: bool,
    pub(crate) display_rel: Option<String>,
}

pub(crate) struct CodeEditorView {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) root_dir: Option<PathBuf>,
    pub(crate) recent_dirs: Vec<String>,
    pub(crate) expanded_dirs: HashSet<PathBuf>,
    pub(crate) dir_cache: HashMap<PathBuf, Vec<EditorEntry>>,
    pub(crate) show_hidden: bool,
    pub(crate) ignore_noisy_dirs: bool,
    pub(crate) word_wrap: bool,
    pub(crate) show_line_numbers: bool,
    pub(crate) font_size: f32,
    pub(crate) tree_filter: Entity<InputState>,
    pub(crate) tree_filter_text: String,
    pub(crate) search_results: Vec<EditorEntry>,
    pub(crate) _filter_sub: Subscription,

    pub(crate) tabs: Vec<EditorTab>,
    pub(crate) active_tab: Option<usize>,

    pub(crate) modal: Option<EditorModal>,
    pub(crate) modal_input: Entity<InputState>,
    pub(crate) status_msg: Option<(bool, SharedString)>,
    pub(crate) _modal_input_sub: Subscription,

    // Alt entegre terminal paneli durumu
    pub(crate) terminal_open: bool,
    pub(crate) terminal_shells: Vec<zez::TerminalShell>,
    pub(crate) terminal_selected_shell: usize,
    pub(crate) terminal_cwd: Option<PathBuf>,
    pub(crate) terminal_input: Entity<InputState>,
    pub(crate) terminal_output: Vec<crate::editor_terminal::TerminalLine>,
    pub(crate) terminal_output_state: Entity<TextareaState>,
    pub(crate) terminal_history: Vec<String>,
    pub(crate) terminal_running: bool,
    pub(crate) terminal_cancel: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) terminal_last_result: Option<(bool, String)>,
    pub(crate) _terminal_input_sub: Subscription,

    // VS Code `.vscode/launch.json` / otomatik çalıştırma yapılandırmaları
    pub(crate) launch_configs: Vec<zez::LaunchConfig>,
    pub(crate) selected_launch_idx: usize,
    pub(crate) selected_launch_action: zez::LaunchAction,

    // VS Code dosya ikonu teması (ör. Material Icon Theme)
    pub(crate) icon_theme: Option<zez::VsCodeIconTheme>,
    pub(crate) icon_theme_installing: bool,
}

impl EventEmitter<EditorShellEvent> for CodeEditorView {}

impl CodeEditorView {
    pub(crate) fn new(
        dark_mode: bool,
        lang: Lang,
        recent_dirs: Vec<String>,
        initial_dir: Option<PathBuf>,
        initial_files: Vec<PathBuf>,
        initial_font_size: Option<f32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tree_filter = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick("Dosya ara...", "Search files..."))
        });
        let modal_input = cx.new(|cx| InputState::new(window, cx));
        let terminal_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Komut yazıp Enter'a basın (ör. git status, cargo check)...",
                "Type a command and press Enter (e.g. git status, cargo check)...",
            ))
        });
        let terminal_output_state = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(lang.pick(
                "Aktif proje dizininde komut çalıştırmak için aşağıya yazıp Enter'a basın (ör. git status, cargo check, npm run dev).",
                "Type a command below and press Enter to run it in the current project folder (e.g. git status, cargo check, npm run dev).",
            ))
        });

        let filter_sub = cx.subscribe(&tree_filter, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let q = state.read(cx).value().to_string();
                this.tree_filter_text = q;
                this.refresh_search_results();
                cx.notify();
            }
        });

        let modal_input_sub = cx.subscribe_in(
            &modal_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_modal(window, cx);
                }
            },
        );

        let terminal_input_sub = cx.subscribe_in(
            &terminal_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.run_terminal_input(window, cx);
                }
            },
        );

        let terminal_shells = zez::detect_available_shells();

        let mut view = Self {
            dark_mode,
            lang,
            root_dir: None,
            recent_dirs,
            expanded_dirs: HashSet::new(),
            dir_cache: HashMap::new(),
            show_hidden: false,
            ignore_noisy_dirs: true,
            word_wrap: false,
            show_line_numbers: true,
            font_size: initial_font_size.unwrap_or(13.0).clamp(10.0, 28.0),
            tree_filter,
            tree_filter_text: String::new(),
            search_results: Vec::new(),
            _filter_sub: filter_sub,
            tabs: Vec::new(),
            active_tab: None,
            modal: None,
            modal_input,
            status_msg: None,
            _modal_input_sub: modal_input_sub,
            terminal_open: false,
            terminal_shells,
            terminal_selected_shell: 0,
            terminal_cwd: None,
            terminal_input,
            terminal_output: Vec::new(),
            terminal_output_state,
            terminal_history: Vec::new(),
            terminal_running: false,
            terminal_cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            terminal_last_result: None,
            _terminal_input_sub: terminal_input_sub,
            launch_configs: Vec::new(),
            selected_launch_idx: 0,
            selected_launch_action: zez::LaunchAction::Run,
            icon_theme: zez::discover_vscode_icon_theme(),
            icon_theme_installing: false,
        };

        if let Some(dir) = initial_dir {
            view.set_root_dir(dir, false, cx);
        }
        for file in initial_files {
            if file.is_file() {
                view.open_file_in_tab_internal(file, false, window, cx);
            }
        }

        view
    }

    pub(crate) fn t(&self, tr: &'static str, en: &'static str) -> &'static str {
        self.lang.pick(tr, en)
    }

    pub(crate) fn reload_icon_theme(&mut self, cx: &mut Context<Self>) {
        self.icon_theme = zez::discover_vscode_icon_theme();
        let msg = if let Some(theme) = &self.icon_theme {
            format!(
                "{}: {}",
                self.t("İkon teması yüklendi", "Icon theme loaded"),
                theme.theme_name
            )
        } else {
            self.t(
                "Kurulu VS Code ikon teması bulunamadı. Görünüm menüsünden indirebilirsiniz.",
                "No installed VS Code icon theme found. You can download it from the View menu.",
            )
            .to_string()
        };
        self.status_msg = Some((self.icon_theme.is_none(), msg.into()));
        cx.notify();
    }

    pub(crate) fn install_icon_theme(&mut self, cx: &mut Context<Self>) {
        if self.icon_theme_installing {
            return;
        }
        self.icon_theme_installing = true;
        self.status_msg = Some((
            false,
            self.t(
                "Material Icon Theme indiriliyor ve kuruluyor...",
                "Downloading and installing Material Icon Theme...",
            )
            .into(),
        ));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { zez::install_material_icon_theme() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.icon_theme_installing = false;
                match result {
                    Ok(theme) => {
                        let name = theme.theme_name.clone();
                        this.icon_theme = Some(theme);
                        this.status_msg = Some((
                            false,
                            format!(
                                "{}: {}",
                                this.t("İkon teması kuruldu", "Icon theme installed"),
                                name
                            )
                            .into(),
                        ));
                    }
                    Err(err) => {
                        this.status_msg = Some((
                            true,
                            format!(
                                "{}: {}",
                                this.t("İkon teması kurulum hatası", "Icon theme install failed"),
                                err
                            )
                            .into(),
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn emit_config_changed(&self, cx: &mut Context<Self>) {
        cx.emit(EditorShellEvent::ConfigChanged {
            dark_mode: self.dark_mode,
            lang: self.lang,
            recent_editor_dirs: self.recent_dirs.clone(),
            last_editor_dir: self.root_dir.as_ref().map(|p| p.display().to_string()),
            last_editor_files: self
                .tabs
                .iter()
                .map(|t| t.path.display().to_string())
                .collect(),
            editor_font_size: self.font_size,
        });
    }

    pub(crate) fn sync_prefs(
        &mut self,
        dark_mode: bool,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dark_mode = dark_mode;
        self.lang = lang;
        let placeholder = lang.pick("Dosya ara...", "Search files...");
        self.tree_filter.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
        });
        cx.notify();
    }

    fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let root_label = self
            .root_dir
            .as_ref()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| self.t("Klasör Seçilmedi", "No Folder Opened").to_string());
        let dirty_count = self.tabs.iter().filter(|t| t.dirty).count();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(border)
            .bg(cx.theme().title_bar)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(root_label),
                    )
                    .when(self.root_dir.is_some(), |el| {
                        el.child(
                            Button::new("ed-refresh-tree")
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_tree(cx);
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .when(self.active_tab.is_some() && dirty_count > 0, |el| {
                        el.child(
                            Button::new("ed-save-btn")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .icon(IconName::Save)
                                .label(self.t("Kaydet", "Save"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_active_tab(cx);
                                })),
                        )
                        .when(dirty_count >= 2, |row| {
                            row.child(
                                Button::new("ed-save-all-btn")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(format!("{} ({})", self.t("Tümü", "All"), dirty_count))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_all_tabs(cx);
                                    })),
                            )
                        })
                    })
                    .when(self.root_dir.is_some(), |el| {
                        let active_cfg_name = self
                            .launch_configs
                            .get(self.selected_launch_idx)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| self.t("Yapılandırma", "Config").to_string());
                        let action_tag = match self.selected_launch_action {
                            zez::LaunchAction::Run => "Run",
                            zez::LaunchAction::Build => "Build",
                            zez::LaunchAction::Test => "Test",
                        };
                        let short_cfg: String = if active_cfg_name.chars().count() > 18 {
                            format!(
                                "{}… ({}) ▾",
                                active_cfg_name.chars().take(17).collect::<String>(),
                                action_tag
                            )
                        } else {
                            format!("{} ({}) ▾", active_cfg_name, action_tag)
                        };
                        let run_label = match self.selected_launch_action {
                            zez::LaunchAction::Run => self.t("▶ Çalıştır", "▶ Run"),
                            zez::LaunchAction::Build => self.t("▶ Build", "▶ Build"),
                            zez::LaunchAction::Test => self.t("▶ Test", "▶ Test"),
                        };
                        el.child(
                            Button::new("ed-launch-picker")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(short_cfg)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_launch_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("ed-launch-run")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(run_label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let action = this.selected_launch_action;
                                    this.run_launch_config(None, action, window, cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("ed-toggle-terminal")
                            .cursor_pointer()
                            .when(self.terminal_open, |b| b.primary())
                            .when(!self.terminal_open, |b| b.outline())
                            .small()
                            .icon(IconName::SquareTerminal)
                            .label(self.t("Terminal", "Terminal"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_terminal(window, cx);
                            })),
                    ),
            )
    }

    fn render_tabs_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let active_bg = cx.theme().background;
        let primary = cx.theme().primary;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;

        div()
            .flex_none()
            .w_full()
            .h(px(38.))
            .border_b_1()
            .border_color(border)
            .bg(cx.theme().tab_bar)
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .w_full()
                    .overflow_x_scrollbar()
                    .id("ed-tabs-scroll")
                    .children(self.tabs.iter().enumerate().map(|(idx, tab)| {
                        let is_active = self.active_tab == Some(idx);
                        let title = if tab.dirty {
                            format!("● {}", tab.name)
                        } else {
                            tab.name.clone()
                        };
                        div()
                            .relative()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap_1()
                            .h(px(37.))
                            .px_2p5()
                            .border_r_1()
                            .border_color(border)
                            .when(is_active, |el| el.bg(active_bg))
                            .child(
                                Button::new(SharedString::from(format!("ed-tab-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(title)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.active_tab = Some(idx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-tab-close-{}", idx)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_close_tab(idx, cx);
                                    })),
                            )
                            .when(is_active, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .h(px(2.))
                                        .bg(primary),
                                )
                            })
                            .text_color(if is_active { fg } else { muted })
                    })),
            )
    }

    fn render_editor_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(idx) = self.active_tab else {
            return self.render_empty_editor(cx).into_any_element();
        };
        let Some(tab) = self.tabs.get(idx) else {
            return self.render_empty_editor(cx).into_any_element();
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(self.render_tabs_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .child({
                        let state_for_menu = tab.state.clone();
                        let lang = self.lang;
                        let is_dirty = tab.dirty;
                        Editor::new(&tab.state)
                            .bordered(false)
                            .text_size(px(self.font_size))
                            .h(relative(1.0))
                            .context_menu(move |menu, _, cx| {
                                use gpui_kit::component::input::{
                                    Copy as EdCopy, Cut as EdCut, Paste as EdPaste, Redo as EdRedo,
                                    Search as EdSearch, SelectAll as EdSelectAll, Undo as EdUndo,
                                };
                                let caps = state_for_menu.read(cx).context_menu_capabilities();
                                let enabled = !caps.is_disabled();
                                let editable = enabled && !caps.is_readonly();
                                let copyable = caps.is_copyable();
                                menu.menu_with_disabled(
                                    lang.pick("Geri Al (Ctrl+Z)", "Undo (Ctrl+Z)"),
                                    !editable,
                                    Box::new(EdUndo),
                                )
                                .menu_with_disabled(
                                    lang.pick("Yinele (Ctrl+Y)", "Redo (Ctrl+Y)"),
                                    !editable,
                                    Box::new(EdRedo),
                                )
                                .separator()
                                .menu_with_disabled(
                                    lang.pick("Kes (Ctrl+X)", "Cut (Ctrl+X)"),
                                    !(editable && copyable),
                                    Box::new(EdCut),
                                )
                                .menu_with_disabled(
                                    lang.pick("Kopyala (Ctrl+C)", "Copy (Ctrl+C)"),
                                    !copyable,
                                    Box::new(EdCopy),
                                )
                                .menu_with_disabled(
                                    lang.pick("Yapıştır (Ctrl+V)", "Paste (Ctrl+V)"),
                                    !editable,
                                    Box::new(EdPaste),
                                )
                                .menu_with_disabled(
                                    lang.pick("Tümünü Seç (Ctrl+A)", "Select All (Ctrl+A)"),
                                    !enabled,
                                    Box::new(EdSelectAll),
                                )
                                .separator()
                                .menu_with_disabled(
                                    lang.pick("Bul... (Ctrl+F)", "Find... (Ctrl+F)"),
                                    !enabled,
                                    Box::new(EdSearch),
                                )
                                .menu_with_disabled(
                                    lang.pick("Satıra Git... (Ctrl+G)", "Go to Line... (Ctrl+G)"),
                                    !enabled,
                                    Box::new(GoToEditorLine),
                                )
                                .menu_with_disabled(
                                    lang.pick("Formatla (Alt+Shift+F)", "Format (Alt+Shift+F)"),
                                    !editable,
                                    Box::new(FormatEditorFile),
                                )
                                .separator()
                                .menu_with_disabled(
                                    lang.pick("Kaydet (Ctrl+S)", "Save (Ctrl+S)"),
                                    !(editable && is_dirty),
                                    Box::new(SaveEditorFile),
                                )
                            })
                    }),
            )
            .into_any_element()
    }

    fn render_empty_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_col()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(cx.theme().background)
            .child(app_icon(48.))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Açık dosya yok", "No open file")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(self.t(
                        "Ctrl+S Kaydet • Ctrl+Shift+S Tümü • Ctrl+W Kapat • Ctrl+F Bul • Ctrl+G Satıra Git • Alt+Shift+F Formatla",
                        "Ctrl+S Save • Ctrl+Shift+S Save All • Ctrl+W Close • Ctrl+F Find • Ctrl+G Go to Line • Alt+Shift+F Format",
                    )),
            )
            .child(
                Button::new("ed-empty-open-folder")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(self.t("Klasör Aç", "Open Folder"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.prompt_open_folder(window, cx);
                    })),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;

        let left_info = if let Some((is_err, msg)) = &self.status_msg {
            div()
                .text_xs()
                .text_color(if *is_err {
                    danger
                } else {
                    cx.theme().foreground
                })
                .truncate()
                .child(msg.clone())
        } else if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
            div()
                .text_xs()
                .text_color(muted)
                .truncate()
                .child(tab.path.display().to_string())
        } else {
            div()
                .text_xs()
                .text_color(muted)
                .child(self.t("Hazır", "Ready"))
        };

        let right_controls: AnyElement =
            if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
                let pos = tab.state.read(cx).cursor_position();
                let line = pos.line + 1;
                let col = pos.character + 1;
                let lang_label = detect_editor_language_label(tab.language);
                let size_label = format_bytes(tab.size);
                let eol_label = tab.line_ending.label();
                let enc_label = tab.encoding.label();

                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("ed-sb-goto")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label(format!(
                                "{}: {}, {}: {}",
                                self.t("Satır", "Ln"),
                                line,
                                self.t("Sütun", "Col"),
                                col
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_go_to_line_modal(window, cx);
                            })),
                    )
                    .child(
                        Button::new("ed-sb-wrap")
                            .cursor_pointer()
                            .when(self.word_wrap, |b| b.primary())
                            .when(!self.word_wrap, |b| b.ghost())
                            .xsmall()
                            .label(self.t("Sığdır", "Wrap"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_word_wrap(window, cx);
                            })),
                    )
                    .child(
                        Button::new("ed-sb-ln")
                            .cursor_pointer()
                            .when(self.show_line_numbers, |b| b.outline())
                            .when(!self.show_line_numbers, |b| b.ghost())
                            .xsmall()
                            .label("#")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_line_numbers(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_0p5()
                            .child(
                                Button::new("ed-sb-zoom-out")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("A-")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_font_size(-1.0, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-sb-zoom-reset")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label(format!("{:.0}px", self.font_size))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reset_font_size(cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-sb-zoom-in")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("A+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adjust_font_size(1.0, cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("ed-sb-eol")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label(eol_label)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_active_line_ending(window, cx);
                            })),
                    )
                    .child(
                        Button::new("ed-sb-enc")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label(enc_label)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_encoding_modal(cx);
                            })),
                    )
                    .child(
                        Button::new("ed-sb-term")
                            .cursor_pointer()
                            .when(self.terminal_open, |b| b.primary())
                            .when(!self.terminal_open, |b| b.ghost())
                            .xsmall()
                            .label(self.t("Terminal", "Terminal"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_terminal(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{} • {}", size_label, lang_label)),
                    )
                    .into_any_element()
            } else {
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(self.t("UTF-8 • tree-sitter hazır", "UTF-8 • tree-sitter ready"))
                    .into_any_element()
            };

        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(border)
            .bg(cx.theme().status_bar)
            .child(div().flex_1().min_w_0().child(left_info))
            .child(div().flex_none().child(right_controls))
    }

    fn render_modal_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let card_bg = cx.theme().popover;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let body: AnyElement = match modal {
            EditorModal::NewFile { parent_dir } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(self.t("Yeni Dosya Oluştur", "Create New File")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .truncate()
                        .child(parent_dir.display().to_string()),
                )
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("İptal", "Cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(self.t("Oluştur", "Create"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::NewDir { parent_dir } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(self.t("Yeni Klasör Oluştur", "Create New Folder")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .truncate()
                        .child(parent_dir.display().to_string()),
                )
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("İptal", "Cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(self.t("Oluştur", "Create"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::Rename { current_name, .. } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(self.t("Yeniden Adlandır", "Rename")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "{}: {}",
                    self.t("Mevcut", "Current"),
                    current_name
                )))
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("İptal", "Cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(self.t("Kaydet", "Save"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::GoToLine { max_lines } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(self.t("Satıra Git (Ctrl+G)", "Go to Line (Ctrl+G)")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "1 – {} {}",
                    max_lines,
                    self.t("arası bir satır numarası girin", "enter a line number")
                )))
                .child(Input::new(&self.modal_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("İptal", "Cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-ok")
                                .cursor_pointer()
                                .primary()
                                .small()
                                .label(self.t("Git", "Go"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::EncodingAndEol => {
                let (cur_enc, cur_eol) = self
                    .active_tab
                    .and_then(|i| self.tabs.get(i))
                    .map(|t| (t.encoding, t.line_ending))
                    .unwrap_or((EditorEncoding::Utf8, LineEnding::Lf));

                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(self.t("Kodlama ve Satır Sonu", "Encoding & Line Endings")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(self.t("KARAKTER KODLAMASI", "CHARACTER ENCODING")),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(
                                EditorEncoding::ALL.iter().enumerate().map(|(i, &enc)| {
                                    let active = enc == cur_enc;
                                    Button::new(SharedString::from(format!("ed-enc-opt-{}", i)))
                                        .cursor_pointer()
                                        .when(active, |b| b.primary())
                                        .when(!active, |b| b.outline())
                                        .small()
                                        .label(enc.label())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_active_encoding(enc, cx);
                                        }))
                                }),
                            )),
                    )
                    .child(Separator::horizontal())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(self.t("SATIR SONU (EOL)", "LINE ENDING (EOL)")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1p5()
                                    .child(
                                        Button::new("ed-eol-lf")
                                            .cursor_pointer()
                                            .when(cur_eol == LineEnding::Lf, |b| b.primary())
                                            .when(cur_eol != LineEnding::Lf, |b| b.outline())
                                            .small()
                                            .label("LF (Unix / macOS)")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_active_line_ending(
                                                    LineEnding::Lf,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("ed-eol-crlf")
                                            .cursor_pointer()
                                            .when(cur_eol == LineEnding::Crlf, |b| b.primary())
                                            .when(cur_eol != LineEnding::Crlf, |b| b.outline())
                                            .small()
                                            .label("CRLF (Windows)")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.set_active_line_ending(
                                                    LineEnding::Crlf,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
                    .child(div().text_xs().text_color(muted).child(self.t(
                        "Değişiklikler dosyayı kaydettiğinizde (Ctrl+S) uygulanır.",
                        "Changes are written to disk when you save (Ctrl+S).",
                    )))
                    .child(
                        div().flex().justify_end().child(
                            Button::new("ed-modal-close")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("Kapat", "Close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        ),
                    )
                    .into_any_element()
            }
            EditorModal::LaunchConfigs => self.render_launch_modal_body(cx),
            EditorModal::ConfirmDelete { name, is_dir, .. } => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(if *is_dir {
                            self.t("Klasörü Sil", "Delete Folder")
                        } else {
                            self.t("Dosyayı Sil", "Delete File")
                        }),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "'{}' {}",
                    name,
                    self.t(
                        "kalıcı olarak silinecek. Bu işlem geri alınamaz.",
                        "will be permanently deleted. This action cannot be undone."
                    )
                )))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("ed-modal-cancel")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("İptal", "Cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ed-modal-delete")
                                .cursor_pointer()
                                .danger()
                                .small()
                                .label(self.t("Sil", "Delete"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_modal(window, cx);
                                })),
                        ),
                )
                .into_any_element(),
            EditorModal::ConfirmCloseDirty { tab_index, name } => {
                let tab_idx = *tab_index;
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(self.t("Kaydedilmemiş Değişiklikler", "Unsaved Changes")),
                    )
                    .child(div().text_xs().text_color(muted).child(format!(
                        "'{}' {}",
                        name,
                        self.t(
                            "dosyasında kaydedilmemiş değişiklikler var.",
                            "has unsaved changes."
                        )
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("ed-modal-cancel")
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .label(self.t("İptal", "Cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-modal-discard")
                                    .cursor_pointer()
                                    .danger()
                                    .small()
                                    .label(self.t("Kaydetmeden Kapat", "Discard"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal = None;
                                        this.force_close_tab(tab_idx, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-modal-save-close")
                                    .cursor_pointer()
                                    .primary()
                                    .small()
                                    .label(self.t("Kaydet & Kapat", "Save & Close"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.save_tab(tab_idx, cx) {
                                            this.modal = None;
                                            this.force_close_tab(tab_idx, cx);
                                        }
                                    })),
                            ),
                    )
                    .into_any_element()
            }
        };

        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(hsla(0.0, 0.0, 0.0, 0.45))
                .child(
                    div()
                        .w(px(400.))
                        .max_w(relative(0.92))
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_color(border)
                        .bg(card_bg)
                        .child(body),
                )
                .into_any_element(),
        )
    }
}

impl Render for CodeEditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let modal_overlay = self.render_modal_overlay(cx);

        let tree_panel = resizable_panel()
            .size(px(268.))
            .size_range(px(190.)..px(520.))
            .child(self.render_tree_sidebar(cx));

        let editor_body = self.render_editor_body(cx);
        let editor_panel = resizable_panel()
            .size(px(900.))
            .size_range(px(320.)..px(3000.))
            .child(if self.terminal_open {
                let code_pane = resizable_panel()
                    .size(px(520.))
                    .size_range(px(140.)..px(2400.))
                    .child(editor_body);
                let term_pane = resizable_panel()
                    .size(px(240.))
                    .size_range(px(120.)..px(1200.))
                    .child(self.render_terminal_panel(cx));
                div()
                    .size_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        v_resizable("editor-term-split")
                            .child(code_pane)
                            .child(term_pane),
                    )
                    .into_any_element()
            } else {
                editor_body
            });

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .on_action(cx.listener(|this, _: &SaveEditorFile, _, cx| {
                this.save_active_tab(cx);
            }))
            .on_action(cx.listener(|this, _: &SaveAllEditorFiles, _, cx| {
                this.save_all_tabs(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseEditorTab, _, cx| {
                if let Some(idx) = this.active_tab {
                    this.request_close_tab(idx, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FormatEditorFile, window, cx| {
                this.format_active_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToEditorLine, window, cx| {
                this.open_go_to_line_modal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomInEditor, _, cx| {
                this.adjust_font_size(1.0, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomOutEditor, _, cx| {
                this.adjust_font_size(-1.0, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomResetEditor, _, cx| {
                this.reset_font_size(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleEditorTerminal, window, cx| {
                this.toggle_terminal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RunLaunchConfig, window, cx| {
                let action = this.selected_launch_action;
                this.run_launch_config(None, action, window, cx);
            }))
            .on_action(cx.listener(|this, _: &BuildLaunchConfig, window, cx| {
                this.run_launch_config(None, zez::LaunchAction::Build, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClosePalette, _, cx| {
                if this.modal.is_some() {
                    this.modal = None;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(first) = paths.paths().first() {
                    if first.is_dir() {
                        this.set_root_dir(first.clone(), true, cx);
                        cx.notify();
                    } else if first.is_file() {
                        this.open_file_in_tab(first.clone(), window, cx);
                    }
                }
            }))
            .child(self.render_top_bar(cx))
            .child(
                div().flex_1().min_h_0().w_full().overflow_hidden().child(
                    h_resizable("editor-split")
                        .child(tree_panel)
                        .child(editor_panel),
                ),
            )
            .child(self.render_status_bar(cx))
            .children(modal_overlay)
    }
}
