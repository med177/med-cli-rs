use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
        label::Label,
        ActiveTheme as _, Sizable as _,
    },
    prelude::FluentBuilder as _,
    *,
};
use zez::{
    check_plugin_requirements, create_sample_plugin, default_plugins_dir, discover_plugins,
    format_plugins_list, plugin_search_dirs, run_plugin,
};

use crate::i18n::Lang;
use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn reload_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.plugins_list = discover_plugins();
        if self.selected_plugin_idx >= self.plugins_list.len() {
            self.selected_plugin_idx = 0;
        }
        self.rebuild_plugin_param_inputs(window, cx);
        cx.notify();
    }

    pub(crate) fn rebuild_plugin_param_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.plugin_param_inputs.clear();
        let Some(plugin) = self.plugins_list.get(self.selected_plugin_idx) else {
            return;
        };
        for param in &plugin.manifest.params {
            let ph = if param.placeholder.is_empty() {
                param.name.clone()
            } else {
                param.placeholder.clone()
            };
            let def = param.default.clone();
            let ent: Entity<InputState> = cx.new(|cx| {
                let st = InputState::new(window, cx).placeholder(ph);
                if def.is_empty() {
                    st
                } else {
                    st.default_value(def)
                }
            });
            self.plugin_param_inputs.push((param.flag.clone(), ent));
        }
    }

    #[inline(never)]
    pub(crate) fn render_plugins_form(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.plugin_manage_mode || self.plugins_list.is_empty() {
            self.render_plugins_manage_view(cx)
        } else {
            self.render_selected_plugin_view(cx)
        }
    }

    #[inline(never)]
    fn render_plugins_manage_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let plugins_dir = default_plugins_dir();
        let search_dirs = plugin_search_dirs();
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("plugin-reload-btn")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .label(self.t("Eklentileri Yenile", "Refresh Plugins"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.reload_plugins(window, cx);
                        let txt = format_plugins_list(&this.plugins_list);
                        this.set_output(false, "Eklentiler Yenilendi", txt, window, cx);
                    })),
            )
            .child(
                Button::new("plugin-init-sample-btn")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label(self.t("Örnek Eklenti Oluştur", "Create Sample Plugin"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        match create_sample_plugin(&default_plugins_dir()) {
                            Ok(dir) => {
                                this.reload_plugins(window, cx);
                                this.set_output(
                                    false,
                                    "Örnek Eklenti Oluşturuldu",
                                    format!(
                                        "Örnek eklenti hazır: {}\n\n{}",
                                        dir.display(),
                                        format_plugins_list(&this.plugins_list)
                                    ),
                                    window,
                                    cx,
                                );
                            }
                            Err(err) => {
                                this.set_output(
                                    true,
                                    "Eklenti Hatası",
                                    err.to_string(),
                                    window,
                                    cx,
                                );
                            }
                        }
                    })),
            );

        let dirs_card = div()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(border)
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Eklenti Arama Dizinleri", "Plugin Search Directories")),
            )
            .children(search_dirs.into_iter().map(|d| {
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("• {}", d.display()))
            }))
            .child(div().pt_1().text_xs().text_color(muted).child(format!(
                        "{}: {}",
                        self.t("Yeni eklenti eklemek için", "To add a new plugin, create"),
                        plugins_dir
                            .join("<eklenti-adi>")
                            .join("plugin.json")
                            .display()
                    )));

        let guide_card = div()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("Nasıl Eklenti Eklenir?", "How to Add a Plugin")),
            )
            .child(div().text_xs().text_color(muted).child(self.t(
                "1. Yukarıdaki klasörlerden birinde yeni bir alt klasör oluşturun (ör. plugins/aracim/).",
                "1. Create a subfolder in one of the directories above (e.g. plugins/my-tool/).",
            )))
            .child(div().text_xs().text_color(muted).child(self.t(
                "2. İçine plugin.json (id, name, command, args, params) ve çalıştırılabilir dosyanızı (.exe / .mjs / .ps1 / .sh) koyun.",
                "2. Place plugin.json (id, name, command, args, params) and your executable (.exe / .mjs / .ps1 / .sh) inside.",
            )))
            .child(div().text_xs().text_color(muted).child(self.t(
                "3. 'Eklentileri Yenile' butonuna tıklayın — sol menüde alt alta otomatik listelenecektir.",
                "3. Click 'Refresh Plugins' — it will appear vertically in the left sidebar automatically.",
            )));

        let list_header = div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(format!(
                "{} ({})",
                self.t("Yüklü Eklentiler", "Installed Plugins"),
                self.plugins_list.len()
            ));

        let rows: Vec<AnyElement> = if self.plugins_list.is_empty() {
            vec![div()
                .text_xs()
                .text_color(muted)
                .child(self.t(
                    "Henüz yüklü eklenti bulunamadı.",
                    "No plugins installed yet.",
                ))
                .into_any_element()]
        } else {
            self.plugins_list
                .iter()
                .enumerate()
                .map(|(idx, p)| {
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(border)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .min_w_0()
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(
                                    format!(
                                        "{} (v{}) — {}",
                                        p.manifest.display_name(is_en),
                                        p.manifest.version,
                                        p.manifest.id
                                    ),
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(p.manifest.display_description(is_en).to_string()),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("plugin-open-{}", idx)))
                                .cursor_pointer()
                                .outline()
                                .small()
                                .label(self.t("Aç", "Open"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.selected_plugin_idx = idx;
                                    this.plugin_manage_mode = false;
                                    this.rebuild_plugin_param_inputs(window, cx);
                                    cx.notify();
                                })),
                        )
                        .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(actions)
            .child(dirs_card)
            .child(guide_card)
            .child(list_header)
            .child(div().flex().flex_col().gap_1p5().children(rows))
            .into_any_element()
    }

    #[inline(never)]
    fn render_selected_plugin_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_en = self.lang == Lang::En;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let selected = &self.plugins_list[self.selected_plugin_idx];
        let env_status = check_plugin_requirements(selected);
        let status_label = if env_status.ready {
            self.t("Kullanıma Hazır", "Ready to Use")
        } else if !env_status.platform_ok {
            self.t("Bu Platformda Desteklenmiyor", "Unsupported Platform")
        } else {
            self.t("Eksik Gereksinim", "Missing Requirement")
        };
        let status_color = if env_status.ready {
            cx.theme().foreground
        } else {
            cx.theme().danger
        };
        let status_border = if env_status.ready {
            border
        } else {
            cx.theme().danger
        };

        let mut dep_items: Vec<String> = env_status
            .present_deps
            .iter()
            .map(|d| format!("✓ {}", d))
            .collect();
        for d in &env_status.missing_deps {
            dep_items.push(format!("✗ {}", d));
        }
        let deps_text = if dep_items.is_empty() {
            self.t(
                "Ek araç gerekmez (yerel binary)",
                "No external runtime needed (local binary)",
            )
            .to_string()
        } else {
            dep_items.join("   ")
        };
        let hint_text = selected.manifest.display_install_hint(is_en);

        let compat_card = div()
            .p_2p5()
            .rounded_md()
            .border_1()
            .border_color(status_border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(format!(
                                "{}  •  {}: {}",
                                status_label,
                                self.t("Mevcut sistem", "Current OS"),
                                env_status.current_platform
                            )),
                    )
                    .child(div().text_xs().text_color(muted).child(format!(
                        "{}: {}",
                        self.t("Platform", "Platforms"),
                        env_status.supported_platforms.join(", ")
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if env_status.missing_deps.is_empty() {
                        muted
                    } else {
                        cx.theme().danger
                    })
                    .child(format!(
                        "{}: {}",
                        self.t("Gereksinimler", "Requirements"),
                        deps_text
                    )),
            )
            .when(!env_status.ready && !hint_text.is_empty(), |el| {
                el.child(div().text_xs().text_color(muted).child(format!(
                    "{}: {}",
                    self.t("Kurulum", "Install"),
                    hint_text
                )))
            });

        let meta_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .p_2p5()
            .rounded_md()
            .border_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!(
                                "id: {}  •  v{}  •  {}",
                                selected.manifest.id,
                                selected.manifest.version,
                                selected.manifest.command
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(format!("{}", selected.manifest_path.display())),
                    ),
            )
            .child(
                Button::new("plugin-back-manage")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label(self.t("Eklenti Yönetimi", "Manage Plugins"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.plugin_manage_mode = true;
                        cx.notify();
                    })),
            );

        let mut param_rows: Vec<AnyElement> = Vec::new();
        for (idx, param) in selected.manifest.params.iter().enumerate() {
            if let Some((_, input_ent)) = self.plugin_param_inputs.get(idx) {
                let label = param.display_label(is_en).to_string();
                let btn_id = format!("plugin-pick-{}-{}", selected.manifest.id, idx);
                let row: AnyElement = match param.effective_kind() {
                    "file" => self
                        .path_field(btn_id, label, input_ent, false, cx)
                        .into_any_element(),
                    "dir" => self
                        .path_field(btn_id, label, input_ent, true, cx)
                        .into_any_element(),
                    "save_file" => {
                        let target = input_ent.clone();
                        let def_name = {
                            let cur = input_ent.read(cx).value().to_string();
                            std::path::Path::new(&cur)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .filter(|s| !s.is_empty())
                        };
                        let pick_lbl = self.t("Kaydet...", "Save As...");
                        let lbl_id = SharedString::from(format!("lbl-plug-save-{}", btn_id));
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                Label::new(label)
                                    .id(lbl_id)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .max_w(px(560.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(180.))
                                            .child(Input::new(input_ent).small()),
                                    )
                                    .child(
                                        Button::new(SharedString::from(btn_id))
                                            .cursor_pointer()
                                            .outline()
                                            .small()
                                            .label(pick_lbl)
                                            .on_click(cx.listener(move |_, _, window, cx| {
                                                let start_dir = std::env::current_dir()
                                                    .unwrap_or_else(|_| {
                                                        std::path::PathBuf::from(".")
                                                    });
                                                let rx = cx.prompt_for_new_path(
                                                    &start_dir,
                                                    def_name.as_deref(),
                                                );
                                                let target = target.clone();
                                                cx.spawn_in(window, async move |_, cx| {
                                                    if let Ok(Ok(Some(chosen))) = rx.await {
                                                        let path_s =
                                                            chosen.to_string_lossy().into_owned();
                                                        let _ = target.update_in(
                                                            cx,
                                                            |st, window, cx| {
                                                                st.set_value(path_s, window, cx);
                                                            },
                                                        );
                                                    }
                                                })
                                                .detach();
                                            })),
                                    ),
                            )
                            .into_any_element()
                    }
                    _ => {
                        let lbl_id = SharedString::from(format!("lbl-plug-{}", label));
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                Label::new(label)
                                    .id(lbl_id)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground),
                            )
                            .child(div().max_w(px(460.)).child(Input::new(input_ent).small()))
                            .into_any_element()
                    }
                };
                param_rows.push(row);
            }
        }

        let extra_row = self.form_field(
            self.t("Ek Argümanlar (opsiyonel)", "Extra Arguments (optional)"),
            div()
                .max_w(px(460.))
                .child(Input::new(&self.plugin_extra_args).small()),
            cx,
        );

        let run_btn = Button::new("plugin-run-btn")
            .cursor_pointer()
            .primary()
            .small()
            .label(self.t("Eklentiyi Çalıştır", "Run Plugin"))
            .on_click(cx.listener(|this, _, window, cx| {
                let Some(plugin) = this.plugins_list.get(this.selected_plugin_idx).cloned() else {
                    return;
                };
                let mut user_args: Vec<String> = Vec::new();
                for (flag, input_ent) in &this.plugin_param_inputs {
                    let val = input_ent.read(cx).value().trim().to_string();
                    if !val.is_empty() {
                        if !flag.trim().is_empty() {
                            user_args.push(flag.clone());
                        }
                        user_args.push(val);
                    }
                }
                let extra_raw = this.plugin_extra_args.read(cx).value().trim().to_string();
                if !extra_raw.is_empty() {
                    user_args.extend(extra_raw.split_whitespace().map(|s| s.to_string()));
                }
                let running_msg = format!("{} çalıştırılıyor...", plugin.manifest.id);
                this.run_blocking_task(
                    running_msg,
                    "Eklenti Tamamlandı",
                    "Eklenti Hatası",
                    move || {
                        let res = run_plugin(&plugin, &user_args)?;
                        let mut out = String::new();
                        if !res.stdout.is_empty() {
                            out.push_str(&res.stdout);
                        }
                        if !res.stderr.is_empty() {
                            if !out.is_empty() {
                                out.push_str("\n--- stderr ---\n");
                            }
                            out.push_str(&res.stderr);
                        }
                        if out.trim().is_empty() {
                            out = format!(
                                "(Çıktı yok — çıkış kodu: {}, süre: {} ms)",
                                res.exit_code, res.elapsed_ms
                            );
                        }
                        if res.exit_code != 0 {
                            anyhow::bail!(
                                "Eklenti çıkış kodu {}: ({} ms)\n\n{}",
                                res.exit_code,
                                res.elapsed_ms,
                                out
                            );
                        }
                        Ok(out)
                    },
                    window,
                    cx,
                );
            }));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(compat_card)
            .child(meta_bar)
            .children(param_rows)
            .child(extra_row)
            .child(div().flex().child(run_btn))
            .into_any_element()
    }
}
