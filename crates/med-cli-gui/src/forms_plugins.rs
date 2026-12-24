use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
        label::Label,
        ActiveTheme as _, Sizable as _,
    },
    *,
};
use med_cli_rs::{
    create_sample_plugin, default_plugins_dir, discover_plugins, format_plugins_list, run_plugin,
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
        let is_en = self.lang == Lang::En;
        let plugins_dir = default_plugins_dir();
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let top_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("plugin-reload-btn")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label(self.t("Yenile", "Refresh"))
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
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!(
                        "{}: {}",
                        self.t("Dizin", "Dir"),
                        plugins_dir.display()
                    )),
            );

        if self.plugins_list.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .child(top_bar)
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(border)
                        .text_xs()
                        .text_color(muted)
                        .child(self.t(
                            "Henüz yüklü eklenti bulunamadı. 'plugins/<ad>/plugin.json' ekleyip 'Yenile' butonuna tıklayın veya 'Örnek Eklenti Oluştur' ile başlayın.",
                            "No plugins found yet. Add 'plugins/<name>/plugin.json' and click 'Refresh', or start with 'Create Sample Plugin'.",
                        )),
                )
                .into_any_element();
        }

        let selector_chips = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .children(self.plugins_list.iter().enumerate().map(|(idx, p)| {
                let selected = idx == self.selected_plugin_idx;
                let btn = Button::new(SharedString::from(format!("plugin-sel-{}", idx)))
                    .cursor_pointer()
                    .small()
                    .label(p.manifest.display_name(is_en).to_string())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected_plugin_idx = idx;
                        this.rebuild_plugin_param_inputs(window, cx);
                        cx.notify();
                    }));
                if selected {
                    btn.primary().into_any_element()
                } else {
                    btn.outline().into_any_element()
                }
            }));

        let selected = &self.plugins_list[self.selected_plugin_idx];
        let info_card = div()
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
                    .child(format!(
                        "{} (v{}) — {}",
                        selected.manifest.display_name(is_en),
                        selected.manifest.version,
                        selected.manifest.id
                    )),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(selected.manifest.display_description(is_en).to_string()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{}", selected.manifest_path.display())),
            );

        let mut param_rows: Vec<AnyElement> = Vec::new();
        for (idx, param) in selected.manifest.params.iter().enumerate() {
            if let Some((_, input_ent)) = self.plugin_param_inputs.get(idx) {
                let label = param.display_label(is_en).to_string();
                param_rows.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            Label::new(label)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground),
                        )
                        .child(div().max_w(px(460.)).child(Input::new(input_ent).small()))
                        .into_any_element(),
                );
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
            .child(top_bar)
            .child(selector_chips)
            .child(info_card)
            .children(param_rows)
            .child(extra_row)
            .child(div().flex().child(run_btn))
            .into_any_element()
    }
}
