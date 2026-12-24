//! İlk açılış yükleme ekranı (startup loader), seçim splash ekranı (launcher)
//! ve iki bağımsız mod (`Araç Kutusu` / `Kod Editörü`) arasındaki kök kabuk (`AppShell`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{progress::Progress, spinner::Spinner};
use zez::{discover_plugins, load_gui_config, GuiConfig, LoadedPlugin};

use crate::editor_view::{CodeEditorView, EditorShellEvent};
use crate::prelude::*;

/// Arka planda toplanıp modlara aktarılan başlangıç verileri.
pub(crate) struct StartupData {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) saved: GuiConfig,
    pub(crate) plugins: Vec<LoadedPlugin>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellMode {
    Loading,
    Launcher,
    Toolkit,
    Editor,
}

/// Uygulama kök görünümü: `Loading → Launcher → (Toolkit | Editor)`.
pub(crate) struct AppShell {
    mode: ShellMode,
    startup_data: Option<StartupData>,
    runtime: Option<Arc<tokio::runtime::Runtime>>,
    dark_mode: bool,
    lang: Lang,
    recent_editor_dirs: Vec<String>,
    last_editor_dir: Option<String>,
    last_editor_files: Vec<String>,
    editor_font_size: Option<f32>,
    toolkit: Option<Entity<MedCliApp>>,
    editor: Option<Entity<CodeEditorView>>,
    stage_label: SharedString,
    progress: f32,
}

impl AppShell {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = Self {
            mode: ShellMode::Loading,
            startup_data: None,
            runtime: None,
            dark_mode: true,
            lang: Lang::Tr,
            recent_editor_dirs: Vec::new(),
            last_editor_dir: None,
            last_editor_files: Vec::new(),
            editor_font_size: None,
            toolkit: None,
            editor: None,
            stage_label: "Sistem hazırlanıyor...".into(),
            progress: 15.,
        };
        let handle = window.window_handle();

        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(24))
                .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Yapılandırma ve eklentiler yükleniyor...".into();
                this.progress = 45.;
                cx.notify();
            });

            let startup_data = cx
                .background_executor()
                .spawn(async move {
                    let runtime = Arc::new(
                        tokio::runtime::Builder::new_multi_thread()
                            .enable_all()
                            .build()
                            .expect("Tokio çalışma zamanı başlatılamadı"),
                    );
                    let saved = load_gui_config();
                    let plugins = discover_plugins();
                    StartupData {
                        runtime,
                        saved,
                        plugins,
                    }
                })
                .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Arayüz hazırlanıyor...".into();
                this.progress = 85.;
                cx.notify();
            });

            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let dark_mode = if !startup_data.saved.language.is_empty() {
                    let mode = if startup_data.saved.dark_mode {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    Theme::change(mode, Some(window), cx);
                    startup_data.saved.dark_mode
                } else {
                    crate::theme::sync_initial_theme(window, cx)
                };
                let lang = Lang::from_code(&startup_data.saved.language);
                crate::tray::set_tray_language(lang);

                this.dark_mode = dark_mode;
                this.lang = lang;
                this.recent_editor_dirs = startup_data.saved.recent_editor_dirs.clone();
                this.last_editor_dir = startup_data.saved.last_editor_dir.clone();
                this.last_editor_files = startup_data.saved.last_editor_files.clone();
                this.editor_font_size = startup_data.saved.editor_font_size;
                this.runtime = Some(startup_data.runtime.clone());
                this.startup_data = Some(startup_data);
                this.progress = 100.;
                this.mode = ShellMode::Launcher;

                let shell_entity = cx.entity().clone();
                let tray_handle = crate::tray::init_tray_and_hotkey(handle, shell_entity, lang, cx);
                std::mem::forget(tray_handle);
                cx.notify();
            });
        })
        .detach();

        shell
    }

    pub(crate) fn open_toolkit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.toolkit.is_none() {
            if let Some(mut data) = self.startup_data.take() {
                data.saved.dark_mode = self.dark_mode;
                data.saved.language = self.lang.code().to_string();
                data.saved.recent_editor_dirs = self.recent_editor_dirs.clone();
                data.saved.last_editor_dir = self.last_editor_dir.clone();
                data.saved.last_editor_files = self.last_editor_files.clone();
                data.saved.editor_font_size = self.editor_font_size;
                let app = cx.new(|cx| MedCliApp::from_startup_data(data, window, cx));
                self.toolkit = Some(app);
            }
        } else if let Some(app) = &self.toolkit {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            let recent = self.recent_editor_dirs.clone();
            let last_dir = self.last_editor_dir.clone();
            let last_files = self.last_editor_files.clone();
            let font_size = self.editor_font_size;
            app.update(cx, |a, cx| {
                a.dark_mode = dark_mode;
                a.lang = lang;
                a.recent_editor_dirs = recent;
                a.last_editor_dir = last_dir;
                a.last_editor_files = last_files;
                a.editor_font_size = font_size;
                cx.notify();
            });
        }
        self.mode = ShellMode::Toolkit;
        cx.notify();
    }

    pub(crate) fn open_editor(
        &mut self,
        initial_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.is_none() {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            let recent = self.recent_editor_dirs.clone();
            let resolved_dir = initial_dir.or_else(|| {
                self.last_editor_dir
                    .as_ref()
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir())
            });
            let restore_files: Vec<PathBuf> = self
                .last_editor_files
                .iter()
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .collect();
            let font_size = self.editor_font_size;
            let editor = cx.new(|cx| {
                CodeEditorView::new(
                    dark_mode,
                    lang,
                    recent,
                    resolved_dir,
                    restore_files,
                    font_size,
                    window,
                    cx,
                )
            });
            cx.subscribe_in(
                &editor,
                window,
                |this, _, event: &EditorShellEvent, _window, cx| match event {
                    EditorShellEvent::ConfigChanged {
                        dark_mode,
                        lang,
                        recent_editor_dirs,
                        last_editor_dir,
                        last_editor_files,
                        editor_font_size,
                    } => {
                        this.dark_mode = *dark_mode;
                        this.lang = *lang;
                        this.recent_editor_dirs = recent_editor_dirs.clone();
                        this.last_editor_dir = last_editor_dir.clone();
                        this.last_editor_files = last_editor_files.clone();
                        this.editor_font_size = Some(*editor_font_size);
                        this.persist_shell_config(cx);
                    }
                },
            )
            .detach();
            self.editor = Some(editor);
        } else if let Some(editor) = &self.editor {
            let dark_mode = self.dark_mode;
            let lang = self.lang;
            // `AppShell` zaten güncellenirken `EditorShellEvent::ConfigChanged` emit edilirse
            // GPUI re-entrant borrow (`0xc000041d`) panic'i oluşur; persist=false geçip
            // yapılandırmayı burada doğrudan kaydediyoruz.
            let updated_snapshot = editor.update(cx, |ed, cx| {
                ed.sync_prefs(dark_mode, lang, window, cx);
                if let Some(dir) = initial_dir {
                    ed.set_root_dir(dir, false, cx);
                    return Some((
                        ed.recent_dirs.clone(),
                        ed.root_dir.as_ref().map(|p| p.display().to_string()),
                        ed.tabs
                            .iter()
                            .map(|t| t.path.display().to_string())
                            .collect::<Vec<_>>(),
                        ed.font_size,
                    ));
                }
                None
            });
            if let Some((recent, last_dir, last_files, font_size)) = updated_snapshot {
                self.recent_editor_dirs = recent;
                self.last_editor_dir = last_dir;
                self.last_editor_files = last_files;
                self.editor_font_size = Some(font_size);
                self.persist_shell_config(cx);
            }
        }
        self.mode = ShellMode::Editor;
        cx.notify();
    }

    pub(crate) fn open_toolkit_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_toolkit(window, cx);
        if let Some(app) = &self.toolkit {
            app.update(cx, |this, cx| {
                this.palette_open = true;
                this.palette_query
                    .update(cx, |s, cx| s.set_value("", window, cx));
                cx.notify();
            });
        }
    }

    fn sync_from_toolkit(&mut self, cx: &App) {
        if let Some(app) = &self.toolkit {
            let a = app.read(cx);
            self.dark_mode = a.dark_mode;
            self.lang = a.lang;
        }
    }

    fn persist_shell_config(&mut self, cx: &App) {
        if let Some(app) = &self.toolkit {
            let dark = self.dark_mode;
            let lang = self.lang;
            let recent = self.recent_editor_dirs.clone();
            let last_dir = self.last_editor_dir.clone();
            let last_files = self.last_editor_files.clone();
            let font_size = self.editor_font_size;
            // `MedCliApp` oluşturulduysa güncel editör ayarlarını diske yaz ve sync et.
            if app.read(cx).recent_editor_dirs != recent
                || app.read(cx).dark_mode != dark
                || app.read(cx).lang != lang
                || app.read(cx).last_editor_dir != last_dir
                || app.read(cx).last_editor_files != last_files
                || app.read(cx).editor_font_size != font_size
            {
                let mut cfg = self
                    .startup_data
                    .as_ref()
                    .map(|d| d.saved.clone())
                    .unwrap_or_else(load_gui_config);
                cfg.dark_mode = dark;
                cfg.language = lang.code().to_string();
                cfg.recent_editor_dirs = recent;
                cfg.last_editor_dir = last_dir;
                cfg.last_editor_files = last_files;
                cfg.editor_font_size = font_size;
                if let Some(rt) = &self.runtime {
                    rt.spawn_blocking(move || {
                        let _ = save_gui_config(&cfg);
                    });
                }
            }
            return;
        }
        if let Some(data) = &mut self.startup_data {
            data.saved.dark_mode = self.dark_mode;
            data.saved.language = self.lang.code().to_string();
            data.saved.recent_editor_dirs = self.recent_editor_dirs.clone();
            data.saved.last_editor_dir = self.last_editor_dir.clone();
            data.saved.last_editor_files = self.last_editor_files.clone();
            data.saved.editor_font_size = self.editor_font_size;
            let cfg = data.saved.clone();
            if let Some(rt) = &self.runtime {
                rt.spawn_blocking(move || {
                    let _ = save_gui_config(&cfg);
                });
            }
        }
    }

    fn render_loading(&self, cx: &Context<Self>) -> AnyElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let card_bg = cx.theme().popover;

        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .w(px(340.))
                    .px_6()
                    .py_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(border)
                    .bg(card_bg)
                    .child(app_icon(56.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).child("zez"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child("Araç Kutusu & Kod Editörü"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Spinner::new().small())
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.stage_label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .child(Progress::new("startup-progress").value(self.progress)),
                    ),
            )
            .into_any_element()
    }

    fn sync_children_prefs(&self, window: &mut Window, cx: &mut Context<Self>) {
        let dark_mode = self.dark_mode;
        let lang = self.lang;
        if let Some(app) = &self.toolkit {
            app.update(cx, |a, cx| {
                a.dark_mode = dark_mode;
                a.lang = lang;
                a.apply_language_placeholders(lang, window, cx);
                cx.notify();
            });
        }
        if let Some(editor) = &self.editor {
            editor.update(cx, |ed, cx| {
                ed.sync_prefs(dark_mode, lang, window, cx);
            });
        }
    }

    fn render_classic_menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};

        let lang = self.lang;
        let is_editor = self.mode == ShellMode::Editor;
        let shell = cx.entity().clone();
        let editor_opt = self.editor.clone();
        let recent_dirs = self.recent_editor_dirs.clone();
        let has_root = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).root_dir.is_some());
        let has_tab = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).active_tab.is_some());
        let word_wrap = editor_opt.as_ref().is_some_and(|e| e.read(cx).word_wrap);
        let show_ln = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).show_line_numbers);
        let term_open = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).terminal_open);
        let icon_theme_name = editor_opt
            .as_ref()
            .and_then(|e| e.read(cx).icon_theme.as_ref().map(|t| t.theme_name.clone()));
        let icon_theme_installing = editor_opt
            .as_ref()
            .is_some_and(|e| e.read(cx).icon_theme_installing);

        // Dosya menüsü (her modda erişilebilir)
        let shell_file = shell.clone();
        let ed_file = editor_opt.clone();
        let recent_for_menu = recent_dirs;
        let file_menu = Button::new("menu-btn-file")
            .cursor_pointer()
            .ghost()
            .xsmall()
            .label(lang.pick("Dosya", "File"))
            .dropdown_menu(move |mut menu, _window, _cx| {
                let s_open = shell_file.clone();
                menu = menu.item(
                    PopupMenuItem::new(lang.pick("Klasör Aç...", "Open Folder..."))
                        .icon(IconName::FolderOpen)
                        .on_click(move |_, window, cx| {
                            s_open.update(cx, |this, cx| {
                                this.open_editor(None, window, cx);
                                if let Some(ed) = &this.editor {
                                    ed.update(cx, |e, cx| {
                                        e.prompt_open_folder(window, cx);
                                    });
                                }
                            });
                        }),
                );

                if let Some(ed) = ed_file.clone() {
                    let ed_nf = ed.clone();
                    let ed_nd = ed.clone();
                    let ed_ref = ed.clone();
                    let ed_save = ed.clone();
                    let ed_save_all = ed.clone();
                    let ed_close = ed;

                    menu = menu
                        .item(
                            PopupMenuItem::new(lang.pick("Yeni Dosya", "New File"))
                                .icon(IconName::FilePlus)
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_nf.update(cx, |e, cx| {
                                        if let Some(root) = e.root_dir.clone() {
                                            e.open_new_file_modal(root, window, cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(lang.pick("Yeni Klasör", "New Folder"))
                                .icon(IconName::FolderPlus)
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_nd.update(cx, |e, cx| {
                                        if let Some(root) = e.root_dir.clone() {
                                            e.open_new_dir_modal(root, window, cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(lang.pick("Ağacı Yenile", "Refresh Explorer"))
                                .icon(IconName::RefreshCw)
                                .disabled(!has_root)
                                .on_click(move |_, _, cx| {
                                    ed_ref.update(cx, |e, cx| {
                                        e.refresh_tree(cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(lang.pick("Kaydet (Ctrl+S)", "Save (Ctrl+S)"))
                                .icon(IconName::Save)
                                .disabled(!has_tab)
                                .on_click(move |_, _, cx| {
                                    ed_save.update(cx, |e, cx| {
                                        e.save_active_tab(cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick(
                                    "Tümünü Kaydet (Ctrl+Shift+S)",
                                    "Save All (Ctrl+Shift+S)",
                                ),
                            )
                            .disabled(!has_tab)
                            .on_click(move |_, _, cx| {
                                ed_save_all.update(cx, |e, cx| {
                                    e.save_all_tabs(cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Sekmeyi Kapat (Ctrl+W)", "Close Tab (Ctrl+W)"),
                            )
                            .disabled(!has_tab)
                            .on_click(move |_, _, cx| {
                                ed_close.update(cx, |e, cx| {
                                    if let Some(idx) = e.active_tab {
                                        e.request_close_tab(idx, cx);
                                    }
                                });
                            }),
                        );
                }

                if !recent_for_menu.is_empty() {
                    menu = menu.separator();
                    for dir_str in recent_for_menu.iter().take(5) {
                        let path = PathBuf::from(dir_str);
                        let short = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| dir_str.clone());
                        let s_rec = shell_file.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format!("{}: {}", lang.pick("Aç", "Open"), short))
                                .icon(IconName::Folder)
                                .on_click(move |_, window, cx| {
                                    let p = path.clone();
                                    s_rec.update(cx, |this, cx| {
                                        this.open_editor(Some(p), window, cx);
                                    });
                                }),
                        );
                    }
                }

                menu
            });

        let mut bar = div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(Separator::vertical())
            .child(file_menu);

        if is_editor {
            if let Some(ed) = editor_opt {
                // Düzen menüsü
                let ed_edit = ed.clone();
                let edit_menu = Button::new("menu-btn-edit")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(lang.pick("Düzen", "Edit"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_fmt = ed_edit.clone();
                        let ed_goto = ed_edit.clone();
                        let ed_enc = ed_edit.clone();
                        menu.item(
                            PopupMenuItem::new(
                                lang.pick("Formatla (Alt+Shift+F)", "Format (Alt+Shift+F)"),
                            )
                            .icon(IconName::Sparkles)
                            .disabled(!has_tab)
                            .on_click(move |_, window, cx| {
                                ed_fmt.update(cx, |e, cx| {
                                    e.format_active_tab(window, cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Satıra Git (Ctrl+G)", "Go to Line (Ctrl+G)"),
                            )
                            .disabled(!has_tab)
                            .on_click(move |_, window, cx| {
                                ed_goto.update(cx, |e, cx| {
                                    e.open_go_to_line_modal(window, cx);
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Kodlama ve Satır Sonu...", "Encoding & Line Endings..."),
                            )
                            .disabled(!has_tab)
                            .on_click(move |_, _, cx| {
                                ed_enc.update(cx, |e, cx| {
                                    e.open_encoding_modal(cx);
                                });
                            }),
                        )
                    });

                // Görünüm menüsü
                let ed_view = ed.clone();
                let icon_name_for_menu = icon_theme_name.clone();
                let view_menu = Button::new("menu-btn-view")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(lang.pick("Görünüm", "View"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_wrap = ed_view.clone();
                        let ed_ln = ed_view.clone();
                        let ed_zin = ed_view.clone();
                        let ed_zout = ed_view.clone();
                        let ed_zrst = ed_view.clone();
                        let ed_term = ed_view.clone();
                        let ed_icon_install = ed_view.clone();
                        let ed_icon_reload = ed_view.clone();
                        let icon_label = if icon_theme_installing {
                            lang.pick(
                                "Material Icon Theme indiriliyor...",
                                "Downloading Material Icon Theme...",
                            )
                            .to_string()
                        } else if let Some(name) = &icon_name_for_menu {
                            format!("{}: {}", lang.pick("Dosya İkonları", "File Icons"), name)
                        } else {
                            lang.pick(
                                "Material Icon Theme İndir ve Kur",
                                "Install Material Icon Theme",
                            )
                            .to_string()
                        };
                        let has_icon_theme = icon_name_for_menu.is_some();
                        menu.item(
                            PopupMenuItem::new(lang.pick("Satır Kaydırma (Sığdır)", "Word Wrap"))
                                .checked(word_wrap)
                                .on_click(move |_, window, cx| {
                                    ed_wrap.update(cx, |e, cx| {
                                        e.toggle_word_wrap(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(lang.pick("Satır Numaraları", "Line Numbers"))
                                .checked(show_ln)
                                .on_click(move |_, window, cx| {
                                    ed_ln.update(cx, |e, cx| {
                                        e.toggle_line_numbers(window, cx);
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Yakınlaştır (Ctrl+=)", "Zoom In (Ctrl+=)"),
                            )
                            .on_click(move |_, _, cx| {
                                ed_zin.update(cx, |e, cx| {
                                    e.adjust_font_size(1.0, cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Uzaklaştır (Ctrl+-)", "Zoom Out (Ctrl+-)"),
                            )
                            .on_click(move |_, _, cx| {
                                ed_zout.update(cx, |e, cx| {
                                    e.adjust_font_size(-1.0, cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Boyutu Sıfırla (Ctrl+0)", "Reset Zoom (Ctrl+0)"),
                            )
                            .on_click(move |_, _, cx| {
                                ed_zrst.update(cx, |e, cx| {
                                    e.reset_font_size(cx);
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(icon_label)
                                .checked(has_icon_theme)
                                .disabled(icon_theme_installing)
                                .on_click(move |_, _, cx| {
                                    ed_icon_install.update(cx, |e, cx| {
                                        if e.icon_theme.is_some() {
                                            e.reload_icon_theme(cx);
                                        } else {
                                            e.install_icon_theme(cx);
                                        }
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("İkon Temasını Yenile", "Reload Icon Theme"),
                            )
                            .icon(IconName::RefreshCw)
                            .disabled(icon_theme_installing)
                            .on_click(move |_, _, cx| {
                                ed_icon_reload.update(cx, |e, cx| {
                                    e.reload_icon_theme(cx);
                                });
                            }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Terminal Paneli (Ctrl+`)", "Terminal Panel (Ctrl+`)"),
                            )
                            .icon(IconName::SquareTerminal)
                            .checked(term_open)
                            .on_click(move |_, window, cx| {
                                ed_term.update(cx, |e, cx| {
                                    e.toggle_terminal(window, cx);
                                });
                            }),
                        )
                    });

                // Çalıştır menüsü
                let ed_run_m = ed;
                let run_menu = Button::new("menu-btn-run")
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .label(lang.pick("Çalıştır", "Run"))
                    .dropdown_menu(move |menu, _, _| {
                        let ed_r = ed_run_m.clone();
                        let ed_b = ed_run_m.clone();
                        let ed_t = ed_run_m.clone();
                        let ed_cfg = ed_run_m.clone();
                        let ed_ext = ed_run_m.clone();
                        menu.item(
                            PopupMenuItem::new(lang.pick("Çalıştır (F5)", "Run (F5)"))
                                .disabled(!has_root)
                                .on_click(move |_, window, cx| {
                                    ed_r.update(cx, |e, cx| {
                                        let action = e.selected_launch_action;
                                        e.run_launch_config(None, action, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Build (Ctrl+Shift+B)", "Build (Ctrl+Shift+B)"),
                            )
                            .disabled(!has_root)
                            .on_click(move |_, window, cx| {
                                ed_b.update(cx, |e, cx| {
                                    e.run_launch_config(None, zez::LaunchAction::Build, window, cx);
                                });
                            }),
                        )
                        .item(PopupMenuItem::new("Test").disabled(!has_root).on_click(
                            move |_, window, cx| {
                                ed_t.update(cx, |e, cx| {
                                    e.run_launch_config(None, zez::LaunchAction::Test, window, cx);
                                });
                            },
                        ))
                        .separator()
                        .item(
                            PopupMenuItem::new(lang.pick(
                                "Çalıştırma Seçeneği... (launch.json)",
                                "Run Configuration... (launch.json)",
                            ))
                            .disabled(!has_root)
                            .on_click(move |_, _, cx| {
                                ed_cfg.update(cx, |e, cx| {
                                    e.open_launch_modal(cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(
                                lang.pick("Dış Terminalde Aç", "Open External Terminal"),
                            )
                            .on_click(move |_, window, cx| {
                                ed_ext.update(cx, |e, cx| {
                                    e.launch_external_terminal(window, cx);
                                });
                            }),
                        )
                    });

                bar = bar.child(edit_menu).child(view_menu).child(run_menu);
            }
        }

        bar
    }

    fn render_shell_nav_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let bg = cx.theme().title_bar;
        let group_bg = cx.theme().background;
        let lang = self.lang;
        let mode = self.mode;

        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .h(px(40.))
            .px_3()
            .border_b_1()
            .border_color(border)
            .bg(bg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_0p5()
                            .p_0p5()
                            .rounded_md()
                            .border_1()
                            .border_color(border)
                            .bg(group_bg)
                            .child(
                                Button::new("shell-tab-launcher")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Launcher, |b| b.primary())
                                    .when(mode != ShellMode::Launcher, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::House)
                                    .label(lang.pick("Ana Ekran", "Home"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sync_from_toolkit(cx);
                                        this.mode = ShellMode::Launcher;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("shell-tab-toolkit")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Toolkit, |b| b.primary())
                                    .when(mode != ShellMode::Toolkit, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::LayoutGrid)
                                    .label(lang.pick("Araç Kutusu", "Toolkit"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_toolkit(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("shell-tab-editor")
                                    .cursor_pointer()
                                    .when(mode == ShellMode::Editor, |b| b.primary())
                                    .when(mode != ShellMode::Editor, |b| b.ghost())
                                    .xsmall()
                                    .icon(IconName::Code)
                                    .label(lang.pick("Kod Editörü", "Code Editor"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.sync_from_toolkit(cx);
                                        this.open_editor(None, window, cx);
                                    })),
                            ),
                    )
                    .child(self.render_classic_menu_bar(cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("shell-toggle-lang")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label(lang.badge())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.lang = this.lang.toggle();
                                crate::tray::set_tray_language(this.lang);
                                this.sync_children_prefs(window, cx);
                                this.persist_shell_config(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("shell-toggle-theme")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(if self.dark_mode {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dark_mode = !this.dark_mode;
                                let mode = if this.dark_mode {
                                    ThemeMode::Dark
                                } else {
                                    ThemeMode::Light
                                };
                                Theme::change(mode, Some(window), cx);
                                this.sync_children_prefs(window, cx);
                                this.persist_shell_config(cx);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_launcher(&self, cx: &mut Context<Self>) -> AnyElement {
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let card_bg = cx.theme().popover;
        let lang = self.lang;

        let recent_section =
            if self.recent_editor_dirs.is_empty() {
                None
            } else {
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .w_full()
                        .pt_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(muted)
                                .child(lang.pick(
                                    "SON AÇILAN KLASÖRLER (EDİTÖR)",
                                    "RECENT FOLDERS (EDITOR)",
                                )),
                        )
                        .child(div().flex().flex_wrap().gap_1p5().children(
                            self.recent_editor_dirs.iter().take(6).enumerate().map(
                                |(idx, dir_str)| {
                                    let path = PathBuf::from(dir_str);
                                    let short = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| dir_str.clone());
                                    Button::new(SharedString::from(format!(
                                        "launch-recent-{}",
                                        idx
                                    )))
                                    .cursor_pointer()
                                    .outline()
                                    .small()
                                    .icon(IconName::Folder)
                                    .label(short)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_editor(Some(path.clone()), window, cx);
                                    }))
                                },
                            ),
                        )),
                )
            };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_6()
                    .pb_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .w(px(720.))
                            .max_w(relative(1.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child(lang.pick(
                                                "Nasıl başlamak istersiniz?",
                                                "How would you like to start?",
                                            )),
                                    )
                                    .child(
                                        div().text_sm().text_color(muted).child(lang.pick(
                                            "Çalışma alanınızı seçin. İstediğiniz zaman üst çubuktan diğer moda geçebilirsiniz.",
                                            "Choose your workspace. You can switch between modes anytime from the top bar.",
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_4()
                                    .w_full()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_4()
                                            .p_5()
                                            .rounded_xl()
                                            .border_1()
                                            .border_color(border)
                                            .bg(card_bg)
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                Icon::new(IconName::LayoutGrid)
                                                                    .size(px(22.)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child(lang.pick(
                                                                        "Araç Kutusu",
                                                                        "Toolkit",
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(muted)
                                                            .child(lang.pick(
                                                                "Ağ, güvenlik, dosya, geliştirici ve yerel RAG olmak üzere 87 yerleşik araç. Ağaç menü, komut paleti ve kayıtlı ön ayarlar.",
                                                                "87 built-in tools across network, security, files, dev utilities, and local RAG. Tree sidebar, command palette, and presets.",
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                Button::new("launch-toolkit-btn")
                                                    .cursor_pointer()
                                                    .primary()
                                                    .w_full()
                                                    .label(lang.pick(
                                                        "Araç Kutusunu Aç",
                                                        "Open Toolkit",
                                                    ))
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.open_toolkit(window, cx);
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(260.))
                                            .flex()
                                            .flex_col()
                                            .justify_between()
                                            .gap_4()
                                            .p_5()
                                            .rounded_xl()
                                            .border_1()
                                            .border_color(border)
                                            .bg(card_bg)
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(
                                                                Icon::new(IconName::Code)
                                                                    .size(px(22.)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_lg()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .child(lang.pick(
                                                                        "Kod Editörü",
                                                                        "Code Editor",
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(muted)
                                                            .child(lang.pick(
                                                                "Dizin ağacı, çoklu sekme ve tree-sitter sözdizimi renklendirme ile sade dosya görüntüleme, düzenleme, kaydetme ve silme.",
                                                                "Clean file browsing, editing, saving, and deleting with folder tree, multi-tab view, and tree-sitter syntax highlighting.",
                                                            )),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap_2()
                                                    .child(
                                                        Button::new("launch-editor-btn")
                                                            .cursor_pointer()
                                                            .primary()
                                                            .flex_1()
                                                            .label(lang.pick(
                                                                "Editörü Aç",
                                                                "Open Editor",
                                                            ))
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.open_editor(
                                                                        None, window, cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        Button::new("launch-editor-folder-btn")
                                                            .cursor_pointer()
                                                            .outline()
                                                            .icon(IconName::FolderOpen)
                                                            .label(lang.pick("Klasör", "Folder"))
                                                            .on_click(cx.listener(
                                                                |this, _, window, cx| {
                                                                    this.open_editor(
                                                                        None, window, cx,
                                                                    );
                                                                    if let Some(ed) = &this.editor {
                                                                        ed.update(cx, |e, cx| {
                                                                            e.prompt_open_folder(
                                                                                window, cx,
                                                                            );
                                                                        });
                                                                    }
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    ),
                            )
                            .children(recent_section),
                    ),
            )
            .into_any_element()
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.mode == ShellMode::Loading {
            return self.render_loading(cx);
        }

        let body = match self.mode {
            ShellMode::Loading => unreachable!(),
            ShellMode::Launcher => self.render_launcher(cx),
            ShellMode::Toolkit => self
                .toolkit
                .clone()
                .map(|a| a.into_any_element())
                .unwrap_or_else(|| self.render_launcher(cx)),
            ShellMode::Editor => self
                .editor
                .clone()
                .map(|e| e.into_any_element())
                .unwrap_or_else(|| self.render_launcher(cx)),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_shell_nav_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
            .into_any_element()
    }
}
