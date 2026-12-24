//! Kod editörü VS Code `.vscode/launch.json` yükleme, çalıştırma (`F5`),
//! derleme (`Ctrl+Shift+B`), test etme ve sadeleştirilmiş yapılandırma seçici modalı.

use crate::editor_view::{CodeEditorView, EditorModal};
use crate::prelude::*;
use zez::{
    detect_default_launch_configs, load_vscode_launch_configs, resolve_launch_plan, LaunchAction,
};

impl CodeEditorView {
    /// Aktif proje kökündeki `.vscode/launch.json` dosyasını (yoksa varsayılanları) yükler.
    pub(crate) fn reload_launch_configs(&mut self) {
        let Some(root) = self.root_dir.as_ref() else {
            self.launch_configs.clear();
            self.selected_launch_idx = 0;
            return;
        };
        match load_vscode_launch_configs(root) {
            Ok(mut configs) => {
                if configs.is_empty() {
                    configs = detect_default_launch_configs(root);
                }
                self.launch_configs = configs;
                if self.selected_launch_idx >= self.launch_configs.len() {
                    self.selected_launch_idx = 0;
                }
            }
            Err(err) => {
                self.launch_configs = detect_default_launch_configs(root);
                self.selected_launch_idx = 0;
                self.status_msg = Some((true, err.to_string().into()));
            }
        }
    }

    pub(crate) fn open_launch_modal(&mut self, cx: &mut Context<Self>) {
        self.reload_launch_configs();
        self.modal = Some(EditorModal::LaunchConfigs);
        cx.notify();
    }

    /// Seçili veya verilen indeksteki yapılandırmayı (`Run`, `Build`, `Test`)
    /// entegre terminal panelinde çalıştırır.
    pub(crate) fn run_launch_config(
        &mut self,
        idx: Option<usize>,
        action: LaunchAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            self.status_msg = Some((
                true,
                self.t(
                    "Çalıştırmak için önce bir proje klasörü açın.",
                    "Open a project folder before running.",
                )
                .into(),
            ));
            cx.notify();
            return;
        };

        if self.launch_configs.is_empty() {
            self.reload_launch_configs();
        }
        let target_idx = idx.unwrap_or(self.selected_launch_idx);
        let Some(config) = self.launch_configs.get(target_idx).cloned() else {
            self.status_msg = Some((
                true,
                self.t(
                    "Çalıştırılabilir yapılandırma bulunamadı (.vscode/launch.json ekleyin).",
                    "No runnable configuration found (add .vscode/launch.json).",
                )
                .into(),
            ));
            cx.notify();
            return;
        };
        self.selected_launch_idx = target_idx;

        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.clone());

        let plan = match resolve_launch_plan(&config, action, &root, active_file.as_deref()) {
            Ok(p) => p,
            Err(err) => {
                self.status_msg = Some((true, err.to_string().into()));
                cx.notify();
                return;
            }
        };

        // Terminal panelini aç ve yapılandırmanın çalışma dizinine geç.
        self.terminal_open = true;
        if plan.cwd.is_dir() {
            self.terminal_cwd = Some(plan.cwd.clone());
        }
        self.status_msg = Some((false, format!("▶ {} — {}", plan.label, plan.command).into()));
        self.run_terminal_command(plan.command, window, cx);
    }

    pub(crate) fn render_launch_modal_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let active_root = self.root_dir.as_ref();
        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.as_path());
        let selected_action = self.selected_launch_action;

        let has_vscode_file = active_root
            .map(|r| r.join(".vscode").join("launch.json").is_file())
            .unwrap_or(false);

        let action_bar = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(muted)
                    .child(self.t("ÇALIŞTIRMA MODU", "MODE")),
            )
            .child(
                div()
                    .flex()
                    .gap_1p5()
                    .child(
                        Button::new("ed-launch-mode-run")
                            .cursor_pointer()
                            .flex_1()
                            .when(selected_action == LaunchAction::Run, |b| b.primary())
                            .when(selected_action != LaunchAction::Run, |b| b.outline())
                            .small()
                            .label(self.t("Run (Çalıştır)", "Run"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_launch_action = LaunchAction::Run;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("ed-launch-mode-build")
                            .cursor_pointer()
                            .flex_1()
                            .when(selected_action == LaunchAction::Build, |b| b.primary())
                            .when(selected_action != LaunchAction::Build, |b| b.outline())
                            .small()
                            .label("Build")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_launch_action = LaunchAction::Build;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("ed-launch-mode-test")
                            .cursor_pointer()
                            .flex_1()
                            .when(selected_action == LaunchAction::Test, |b| b.primary())
                            .when(selected_action != LaunchAction::Test, |b| b.outline())
                            .small()
                            .label("Test")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.selected_launch_action = LaunchAction::Test;
                                cx.notify();
                            })),
                    ),
            );

        let list_body: AnyElement = if self.launch_configs.is_empty() {
            div()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child(self.t(
                    "Bu klasörde .vscode/launch.json veya bilinen proje dosyası (go.mod, Cargo.toml, package.json) bulunamadı.",
                    "No .vscode/launch.json or known project file (go.mod, Cargo.toml, package.json) found in this folder.",
                ))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child(self.t("YAPILANDIRMA", "CONFIGURATION")),
                )
                .children(self.launch_configs.iter().enumerate().map(|(idx, cfg)| {
                    let is_selected = idx == self.selected_launch_idx;
                    let cmd_preview = active_root
                        .and_then(|root| {
                            resolve_launch_plan(cfg, selected_action, root, active_file).ok()
                        })
                        .map(|p| p.command)
                        .unwrap_or_default();
                    let source_tag = if cfg.is_auto {
                        self.t("Otomatik", "Auto")
                    } else {
                        "launch.json"
                    };
                    let check = if is_selected { "✓ " } else { "" };

                    Button::new(SharedString::from(format!("ed-launch-item-{}", idx)))
                        .cursor_pointer()
                        .ghost()
                        .w_full()
                        .h_auto()
                        .justify_start()
                        .accessibility_label(cfg.name.clone())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w_full()
                                .gap_1()
                                .px_2p5()
                                .py_2()
                                .rounded_md()
                                .border_1()
                                .border_color(if is_selected {
                                    cx.theme().primary
                                } else {
                                    border
                                })
                                .when(is_selected, |el| el.bg(cx.theme().list_active))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .w_full()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .truncate()
                                                .child(format!("{}{}", check, cfg.name)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .child(format!("{} • {}", cfg.kind, source_tag)),
                                        ),
                                )
                                .when(!cmd_preview.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .font_family(cx.theme().mono_font_family.clone())
                                            .text_xs()
                                            .text_color(muted)
                                            .text_left()
                                            .truncate()
                                            .child(format!("$ {}", cmd_preview)),
                                    )
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_launch_idx = idx;
                            this.modal = None;
                            cx.notify();
                        }))
                }))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(self.t("Çalıştırma Seçeneği", "Run Configuration")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .when(has_vscode_file, |el| {
                                el.child(
                                    Button::new("ed-launch-open-json")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label("launch.json")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            if let Some(root) = this.root_dir.clone() {
                                                this.modal = None;
                                                this.open_file_in_tab(
                                                    root.join(".vscode").join("launch.json"),
                                                    window,
                                                    cx,
                                                );
                                            }
                                        })),
                                )
                            })
                            .child(
                                Button::new("ed-launch-reload")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(self.t("Yenile", "Reload"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reload_launch_configs();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(action_bar)
            .child(Separator::horizontal())
            .child(list_body)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_xs().text_color(muted).child(self.t(
                        "Seçip üstteki ▶ Çalıştır veya F5 ile başlatın",
                        "Select an option, then start with ▶ Run or F5",
                    )))
                    .child(
                        Button::new("ed-modal-close")
                            .cursor_pointer()
                            .primary()
                            .small()
                            .label(self.t("Tamam", "Done"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }
}
