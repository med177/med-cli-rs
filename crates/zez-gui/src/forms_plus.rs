use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        ActiveTheme as _, Disableable as _,
    },
    *,
};
use med_cli_rs::{
    available_gitignore_templates, run_cert_inspect, run_gitignore, run_unit_convert,
    run_url_parse,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_url_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field("URL", Input::new(&self.url_parse_input), cx))
            .child(
                div().pt_1().child(
                    Button::new("run-url-parse")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("URL Ayrıştır"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let raw = this.url_parse_input.read(cx).value().to_string();
                            match run_url_parse(&raw) {
                                Ok(out) => this.set_output(false, "Ayrıştırıldı", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "URL Hatası", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_cert_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.path_field(
                "pick-cert-file",
                "Sertifika Dosyası (.pem / .crt / .cer / .der)",
                &self.cert_file,
                false,
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-cert")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(if self.is_running {
                            "Okunuyor..."
                        } else {
                            "Sertifikayı İncele"
                        })
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let path = this.cert_file.read(cx).value().trim().to_string();
                            if path.is_empty() {
                                this.set_output(
                                    true,
                                    "Eksik alan",
                                    "Lütfen bir sertifika dosyası seçin.",
                                    window,
                                    cx,
                                );
                                return;
                            }
                            this.run_blocking_task(
                                "Sertifika okunuyor...",
                                "Tamamlandı",
                                "Sertifika Hatası",
                                move || run_cert_inspect(&path),
                                window,
                                cx,
                            );
                        })),
                ),
            )
    }

    pub(crate) fn render_unit_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(140.)).child(self.form_field(
                        "Değer",
                        Input::new(&self.unit_value),
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "Kaynak Birim",
                        Input::new(&self.unit_from),
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "Hedef Birim",
                        Input::new(&self.unit_to),
                        cx,
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Veri: B, KB, KiB, MB, MiB, GB, GiB, TB, TiB | Süre: ms, s, m, h, d | Uzunluk: mm, cm, m, km, in, ft, mi | Sıcaklık: C, F, K"),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-unit")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Dönüştür"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let val_raw = this.unit_value.read(cx).value().trim().to_string();
                            let from = this.unit_from.read(cx).value().trim().to_string();
                            let to = this.unit_to.read(cx).value().trim().to_string();
                            let val: f64 = match val_raw.parse() {
                                Ok(v) => v,
                                Err(_) => {
                                    this.set_output(
                                        true,
                                        "Geçersiz sayı",
                                        "Lütfen geçerli bir sayısal değer girin.",
                                        window,
                                        cx,
                                    );
                                    return;
                                }
                            };
                            match run_unit_convert(val, &from, &to) {
                                Ok(out) => this.set_output(false, "Dönüştürüldü", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Birim Hatası", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_gitignore_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field(
                "Şablonlar (virgülle ayırın)",
                Input::new(&self.gitignore_templates),
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "Mevcut: {}",
                        available_gitignore_templates().join(", ")
                    )),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-gitignore")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui(".gitignore Oluştur"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let raw = this.gitignore_templates.read(cx).value().to_string();
                            match run_gitignore(&raw) {
                                Ok(out) => this.set_output(false, "Oluşturuldu", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Hata", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }
}
