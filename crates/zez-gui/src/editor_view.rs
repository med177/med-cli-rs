//! Bağımsız yerleşik kod editörü görünümü (`CodeEditorView`).
//!
//! Mevcut 87 araçlı `MedCliApp` araç kutusundan ayrı bir kök görünüm olarak çalışır.
//! Dizin ağacı, çoklu sekme ve `gpui-kit` `Editor` (`tree-sitter`) bileşenini barındırır.

use std::collections::BTreeMap;

use crate::prelude::*;
use zez::{detect_editor_language_label, format_bytes, EditorEncoding, EditorEntry, LineEnding};

pub(crate) const DEFAULT_EDITOR_TREE_WIDTH: f32 = 268.0;
pub(crate) const DEFAULT_EDITOR_TERM_HEIGHT: f32 = 240.0;

pub(crate) fn launch_action_to_str(action: zez::LaunchAction) -> &'static str {
    match action {
        zez::LaunchAction::Run => "run",
        zez::LaunchAction::Build => "build",
        zez::LaunchAction::Test => "test",
    }
}

pub(crate) fn launch_action_from_str(s: Option<&str>) -> zez::LaunchAction {
    match s {
        Some("build") => zez::LaunchAction::Build,
        Some("test") => zez::LaunchAction::Test,
        _ => zez::LaunchAction::Run,
    }
}

/// Kod editörünün üst `AppShell`'e ilettiği tam kalıcı ayar anlık görüntüsü.
#[derive(Clone, Debug)]
pub(crate) struct EditorConfigSnapshot {
    pub(crate) dark_mode: bool,
    pub(crate) lang: Lang,
    pub(crate) recent_editor_dirs: Vec<String>,
    pub(crate) last_editor_dir: Option<String>,
    pub(crate) last_editor_files: Vec<String>,
    pub(crate) last_editor_active_file: Option<String>,
    pub(crate) editor_font_size: f32,
    pub(crate) word_wrap: bool,
    pub(crate) show_line_numbers: bool,
    pub(crate) show_hidden: bool,
    pub(crate) ignore_noisy_dirs: bool,
    pub(crate) tree_width: f32,
    pub(crate) terminal_open: bool,
    pub(crate) terminal_height: f32,
    pub(crate) terminal_shell: Option<String>,
    pub(crate) launch_action: String,
    pub(crate) workspaces: BTreeMap<String, SavedEditorWorkspace>,
}

/// `CodeEditorView` tarafından üst `AppShell`'e iletilen gezinme ve ayar olayları.
#[derive(Clone, Debug)]
pub(crate) enum EditorShellEvent {
    ConfigChanged(Box<EditorConfigSnapshot>),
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
    pub(crate) tree_width: f32,
    pub(crate) terminal_height: f32,
    pub(crate) tree_split_state: Entity<ResizableState>,
    pub(crate) term_split_state: Entity<ResizableState>,
    pub(crate) workspaces: BTreeMap<String, SavedEditorWorkspace>,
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
        cfg: &GuiConfig,
        initial_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let recent_dirs = cfg.recent_editor_dirs.clone();
        let initial_files: Vec<PathBuf> = cfg
            .last_editor_files
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .collect();
        let initial_active_file = cfg.last_editor_active_file.as_ref().map(PathBuf::from);
        let initial_font_size = cfg.editor_font_size.unwrap_or(13.0).clamp(10.0, 28.0);
        let word_wrap = cfg.editor_word_wrap.unwrap_or(false);
        let show_line_numbers = cfg.editor_show_line_numbers.unwrap_or(true);
        let show_hidden = cfg.editor_show_hidden.unwrap_or(false);
        let ignore_noisy_dirs = cfg.editor_ignore_noisy_dirs.unwrap_or(true);
        let tree_width = cfg
            .editor_tree_width
            .unwrap_or(DEFAULT_EDITOR_TREE_WIDTH)
            .clamp(190.0, 520.0);
        let terminal_open = cfg.editor_terminal_open.unwrap_or(false);
        let terminal_height = cfg
            .editor_terminal_height
            .unwrap_or(DEFAULT_EDITOR_TERM_HEIGHT)
            .clamp(120.0, 1200.0);
        let launch_action = launch_action_from_str(cfg.editor_launch_action.as_deref());
        let workspaces = cfg.editor_workspaces.clone();

        let tree_split_state = cx.new(|_| ResizableState::default());
        let term_split_state = cx.new(|_| ResizableState::default());

        let tree_filter = cx
            .new(|cx| InputState::new(window, cx).placeholder(crate::locales::tr("search_files")));
        let modal_input = cx.new(|cx| InputState::new(window, cx));
        let terminal_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::locales::tr(
                "type_a_command_and_press_enter_e_g_git_status",
            ))
        });
        let terminal_output_state = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(crate::locales::tr(
                "type_a_command_below_and_press_enter_to_run_it",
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
        let terminal_selected_shell = cfg
            .editor_terminal_shell
            .as_deref()
            .and_then(|saved| terminal_shells.iter().position(|s| s.label == saved))
            .unwrap_or(0);

        let mut view = Self {
            dark_mode,
            lang,
            root_dir: None,
            recent_dirs,
            expanded_dirs: HashSet::new(),
            dir_cache: HashMap::new(),
            show_hidden,
            ignore_noisy_dirs,
            word_wrap,
            show_line_numbers,
            font_size: initial_font_size,
            tree_width,
            terminal_height,
            tree_split_state,
            term_split_state,
            workspaces,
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
            terminal_open,
            terminal_shells,
            terminal_selected_shell,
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
            selected_launch_action: launch_action,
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
        if let Some(active_path) = initial_active_file {
            if let Some(idx) = view.tabs.iter().position(|t| t.path == active_path) {
                view.active_tab = Some(idx);
            }
        }

        view
    }

    pub(crate) fn reload_icon_theme(&mut self, cx: &mut Context<Self>) {
        self.icon_theme = zez::discover_vscode_icon_theme();
        let msg = if let Some(theme) = &self.icon_theme {
            format!(
                "{}: {}",
                crate::locales::tr("icon_theme_loaded"),
                theme.theme_name
            )
        } else {
            crate::locales::tr("no_installed_vs_code_icon_theme_found_you_can").to_string()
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
            crate::locales::tr("downloading_and_installing_material_icon_theme").into(),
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
                            format!("{}: {}", crate::locales::tr("icon_theme_installed"), name)
                                .into(),
                        ));
                    }
                    Err(err) => {
                        this.status_msg = Some((
                            true,
                            format!(
                                "{}: {}",
                                crate::locales::tr("icon_theme_install_failed"),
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

    pub(crate) fn save_current_workspace(&mut self) {
        let Some(root) = self.root_dir.as_ref() else {
            return;
        };
        let key = root.display().to_string();
        let mut expanded_dirs: Vec<String> = self
            .expanded_dirs
            .iter()
            .filter(|p| p.is_dir())
            .map(|p| p.display().to_string())
            .collect();
        expanded_dirs.sort();
        let open_files: Vec<String> = self
            .tabs
            .iter()
            .map(|t| t.path.display().to_string())
            .collect();
        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.display().to_string());
        self.workspaces.insert(
            key,
            SavedEditorWorkspace {
                expanded_dirs,
                open_files,
                active_file,
            },
        );
    }

    pub(crate) fn config_snapshot(&self) -> EditorConfigSnapshot {
        let mut workspaces = self.workspaces.clone();
        if let Some(root) = self.root_dir.as_ref() {
            let mut expanded_dirs: Vec<String> = self
                .expanded_dirs
                .iter()
                .filter(|p| p.is_dir())
                .map(|p| p.display().to_string())
                .collect();
            expanded_dirs.sort();
            let open_files: Vec<String> = self
                .tabs
                .iter()
                .map(|t| t.path.display().to_string())
                .collect();
            let active_file = self
                .active_tab
                .and_then(|i| self.tabs.get(i))
                .map(|t| t.path.display().to_string());
            workspaces.insert(
                root.display().to_string(),
                SavedEditorWorkspace {
                    expanded_dirs,
                    open_files,
                    active_file,
                },
            );
        }
        EditorConfigSnapshot {
            dark_mode: self.dark_mode,
            lang: self.lang,
            recent_editor_dirs: self.recent_dirs.clone(),
            last_editor_dir: self.root_dir.as_ref().map(|p| p.display().to_string()),
            last_editor_files: self
                .tabs
                .iter()
                .map(|t| t.path.display().to_string())
                .collect(),
            last_editor_active_file: self
                .active_tab
                .and_then(|i| self.tabs.get(i))
                .map(|t| t.path.display().to_string()),
            editor_font_size: self.font_size,
            word_wrap: self.word_wrap,
            show_line_numbers: self.show_line_numbers,
            show_hidden: self.show_hidden,
            ignore_noisy_dirs: self.ignore_noisy_dirs,
            tree_width: self.tree_width,
            terminal_open: self.terminal_open,
            terminal_height: self.terminal_height,
            terminal_shell: self
                .terminal_shells
                .get(self.terminal_selected_shell)
                .map(|s| s.label.clone()),
            launch_action: launch_action_to_str(self.selected_launch_action).to_string(),
            workspaces,
        }
    }

    pub(crate) fn emit_config_changed(&self, cx: &mut Context<Self>) {
        cx.emit(EditorShellEvent::ConfigChanged(Box::new(
            self.config_snapshot(),
        )));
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
        let placeholder = crate::locales::tr("search_files");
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
            .unwrap_or_else(|| crate::locales::tr("no_folder_opened").to_string());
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
                                .label(crate::locales::tr("save"))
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
                                    .label(format!(
                                        "{} ({})",
                                        crate::locales::tr("all"),
                                        dirty_count
                                    ))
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
                            .unwrap_or_else(|| crate::locales::tr("config").to_string());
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
                            zez::LaunchAction::Run => crate::locales::tr("run_3"),
                            zez::LaunchAction::Build => crate::locales::tr("build"),
                            zez::LaunchAction::Test => crate::locales::tr("test_2"),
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
                            .label(crate::locales::tr("terminal_2"))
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
                                        this.save_current_workspace();
                                        this.emit_config_changed(cx);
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
                                    crate::locales::tr("undo_ctrlplus_z"),
                                    !editable,
                                    Box::new(EdUndo),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("redo_ctrlplus_y"),
                                    !editable,
                                    Box::new(EdRedo),
                                )
                                .separator()
                                .menu_with_disabled(
                                    crate::locales::tr("cut_ctrlplus_x"),
                                    !(editable && copyable),
                                    Box::new(EdCut),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("copy_ctrlplus_c"),
                                    !copyable,
                                    Box::new(EdCopy),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("paste_ctrlplus_v"),
                                    !editable,
                                    Box::new(EdPaste),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("select_all_ctrlplus_a"),
                                    !enabled,
                                    Box::new(EdSelectAll),
                                )
                                .separator()
                                .menu_with_disabled(
                                    crate::locales::tr("find_ctrlplus_f"),
                                    !enabled,
                                    Box::new(EdSearch),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("go_to_line_ctrlplus_g"),
                                    !enabled,
                                    Box::new(GoToEditorLine),
                                )
                                .menu_with_disabled(
                                    crate::locales::tr("format_altplus_shiftplus_f"),
                                    !editable,
                                    Box::new(FormatEditorFile),
                                )
                                .separator()
                                .menu_with_disabled(
                                    crate::locales::tr("save_ctrlplus_s"),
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
                    .child(crate::locales::tr("no_open_file")),
            )
            .child(div().text_xs().text_color(muted).child(crate::locales::tr(
                "ctrlplus_s_save_ctrlplus_shiftplus_s_save_all",
            )))
            .child(
                Button::new("ed-empty-open-folder")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(crate::locales::tr("open_folder"))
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
                .child(crate::locales::tr("ready"))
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
                                crate::locales::tr("ln"),
                                line,
                                crate::locales::tr("col"),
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
                            .label(crate::locales::tr("wrap"))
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
                            .label(crate::locales::tr("terminal_2"))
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
                    .child(crate::locales::tr("utf_8_tree_sitter_ready"))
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
                        .child(crate::locales::tr("create_new_file")),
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
                                .label(crate::locales::tr("cancel"))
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
                                .label(crate::locales::tr("create"))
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
                        .child(crate::locales::tr("create_new_folder")),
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
                                .label(crate::locales::tr("cancel"))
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
                                .label(crate::locales::tr("create"))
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
                        .child(crate::locales::tr("rename")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "{}: {}",
                    crate::locales::tr("current"),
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
                                .label(crate::locales::tr("cancel"))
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
                                .label(crate::locales::tr("save"))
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
                        .child(crate::locales::tr("go_to_line_ctrlplus_g_2")),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "1 – {} {}",
                    max_lines,
                    crate::locales::tr("enter_a_line_number")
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
                                .label(crate::locales::tr("cancel"))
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
                                .label(crate::locales::tr("go"))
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
                            .child(crate::locales::tr("encoding_and_line_endings")),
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
                                    .child(crate::locales::tr("character_encoding")),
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
                                    .child(crate::locales::tr("line_ending_eol")),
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
                    .child(div().text_xs().text_color(muted).child(crate::locales::tr(
                        "changes_are_written_to_disk_when_you_save",
                    )))
                    .child(
                        div().flex().justify_end().child(
                            Button::new("ed-modal-close")
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(crate::locales::tr("close"))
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
                            crate::locales::tr("delete_folder")
                        } else {
                            crate::locales::tr("delete_file")
                        }),
                )
                .child(div().text_xs().text_color(muted).child(format!(
                    "'{}' {}",
                    name,
                    crate::locales::tr("will_be_permanently_deleted_this_action_cannot")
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
                                .label(crate::locales::tr("cancel"))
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
                                .label(crate::locales::tr("delete"))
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
                            .child(crate::locales::tr("unsaved_changes")),
                    )
                    .child(div().text_xs().text_color(muted).child(format!(
                        "'{}' {}",
                        name,
                        crate::locales::tr("has_unsaved_changes")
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
                                    .label(crate::locales::tr("cancel"))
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
                                    .label(crate::locales::tr("discard"))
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
                                    .label(crate::locales::tr("save_and_close"))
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
            .size(px(self.tree_width))
            .size_range(px(190.)..px(520.))
            .fixed()
            .child(self.render_tree_sidebar(cx));

        let editor_body = self.render_editor_body(cx);
        let ed_term_resize = cx.entity().clone();
        let editor_panel = resizable_panel()
            .size(px(900.))
            .size_range(px(320.)..px(3000.))
            .child(if self.terminal_open {
                let code_pane = resizable_panel()
                    .size(px(520.))
                    .size_range(px(140.)..px(2400.))
                    .child(editor_body);
                let term_pane = resizable_panel()
                    .size(px(self.terminal_height))
                    .size_range(px(120.)..px(1200.))
                    .fixed()
                    .child(self.render_terminal_panel(cx));
                div()
                    .size_full()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        v_resizable("editor-term-split")
                            .with_state(&self.term_split_state)
                            .on_resize(move |state, _, cx| {
                                if let Some(h) = state.read(cx).sizes().get(1).map(|p| p.as_f32()) {
                                    let clamped = h.clamp(120.0, 1200.0);
                                    ed_term_resize.update(cx, |ed, cx| {
                                        if (ed.terminal_height - clamped).abs() > 0.5 {
                                            ed.terminal_height = clamped;
                                            ed.emit_config_changed(cx);
                                        }
                                    });
                                }
                            })
                            .child(code_pane)
                            .child(term_pane),
                    )
                    .into_any_element()
            } else {
                editor_body
            });
        let ed_tree_resize = cx.entity().clone();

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
                        .with_state(&self.tree_split_state)
                        .on_resize(move |state, _, cx| {
                            if let Some(w) = state.read(cx).sizes().first().map(|p| p.as_f32()) {
                                let clamped = w.clamp(190.0, 520.0);
                                ed_tree_resize.update(cx, |ed, cx| {
                                    if (ed.tree_width - clamped).abs() > 0.5 {
                                        ed.tree_width = clamped;
                                        ed.emit_config_changed(cx);
                                    }
                                });
                            }
                        })
                        .child(tree_panel)
                        .child(editor_panel),
                ),
            )
            .child(self.render_status_bar(cx))
            .children(modal_overlay)
    }
}
