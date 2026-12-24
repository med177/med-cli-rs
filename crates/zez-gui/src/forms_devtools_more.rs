use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        label::Label,
        ActiveTheme as _, Sizable as _,
    },
    *,
};
use zez::{
    run_chmod, run_curl_parse, run_escape, run_hexdump_file, run_jq, run_jwt_sign, run_jwt_verify,
    run_markdown_to_html, run_semver_compare, run_sql_format, run_text_tool, EscapeKind,
    TextAction,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_jq_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field(
                "Yol Sorgusu (ör. users[0].email veya items.*.id)",
                Input::new(&self.jq_query),
                cx,
            ))
            .child(self.textarea_with_file(
                "load-jq-file",
                "JSON Verisi",
                &self.jq_input,
                px(160.),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-jq")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Sorgula"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let j = this.jq_input.read(cx).value().to_string();
                            let q = this.jq_query.read(cx).value().to_string();
                            match run_jq(&j, &q) {
                                Ok(out) => this.set_output(false, "Eşleşti", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "jq Hatası", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_sql_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-sql-file",
                "SQL Sorgusu",
                &self.sql_input,
                px(160.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("sql-format")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("Formatla"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let s = this.sql_input.read(cx).value().to_string();
                                this.set_output(
                                    false,
                                    "Formatlandı",
                                    run_sql_format(&s, false),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("sql-minify")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("Tek Satıra İndir"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let s = this.sql_input.read(cx).value().to_string();
                                this.set_output(
                                    false,
                                    "Küçültüldü",
                                    run_sql_format(&s, true),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    pub(crate) fn render_curl_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-curl-file",
                "cURL Komutu",
                &self.curl_input,
                px(140.),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-curl")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Çevir"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let cmd = this.curl_input.read(cx).value().to_string();
                            match run_curl_parse(&cmd) {
                                Ok(out) => this.set_output(false, "Çevrildi", out, window, cx),
                                Err(err) => this.set_output(
                                    true,
                                    "cURL Hatası",
                                    err.to_string(),
                                    window,
                                    cx,
                                ),
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_escape_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.escape_kind;
        let kinds = [EscapeKind::Json, EscapeKind::Html, EscapeKind::Unicode];
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(kinds.into_iter().map(|k| {
                        let btn = Button::new(SharedString::from(format!("esc-{}", k.as_str())))
                            .cursor_pointer()
                            .small()
                            .label(k.as_str())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.escape_kind = k;
                                cx.notify();
                            }));
                        if k == current {
                            btn.primary()
                        } else {
                            btn.outline()
                        }
                    })),
            )
            .child(self.textarea_with_file(
                "load-escape-file",
                "Metin",
                &self.escape_input,
                px(140.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("esc-do")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("Escape"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let t = this.escape_input.read(cx).value().to_string();
                                match run_escape(&t, this.escape_kind, false) {
                                    Ok(out) => this.set_output(false, "Escaped", out, window, cx),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("esc-undo")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("Unescape"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let t = this.escape_input.read(cx).value().to_string();
                                match run_escape(&t, this.escape_kind, true) {
                                    Ok(out) => this.set_output(false, "Unescaped", out, window, cx),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
            )
    }

    pub(crate) fn render_text_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = [
            TextAction::Stats,
            TextAction::Sort,
            TextAction::Uniq,
            TextAction::Reverse,
            TextAction::Trim,
            TextAction::Upper,
            TextAction::Lower,
            TextAction::Snake,
            TextAction::Camel,
            TextAction::Kebab,
            TextAction::Pascal,
        ];
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-text-file",
                "Metin",
                &self.text_input,
                px(150.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Label::new(self.tr_ui("İşlemler"))
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(actions.into_iter().map(|act| {
                                Button::new(SharedString::from(format!("txt-{}", act.as_str())))
                                    .cursor_pointer()
                                    .small()
                                    .outline()
                                    .label(act.as_str())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let input = this.text_input.read(cx).value().to_string();
                                        let out = run_text_tool(&input, act);
                                        this.set_output(false, act.as_str(), out, window, cx);
                                    }))
                            })),
                    ),
            )
    }

    pub(crate) fn render_md_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-md-file",
                "Markdown Metni",
                &self.md_input,
                px(170.),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-md")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("HTML'e Dönüştür"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let md = this.md_input.read(cx).value().to_string();
                            this.set_output(
                                false,
                                "Dönüştürüldü",
                                run_markdown_to_html(&md),
                                window,
                                cx,
                            );
                        })),
                ),
            )
    }

    pub(crate) fn render_jwt_sign_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field("Secret Anahtar", Input::new(&self.jwt_sign_secret), cx))
            .child(self.textarea_with_file(
                "load-jwts-file",
                "Payload JSON (imzalamak için) veya JWT Token (doğrulamak için)",
                &self.jwt_sign_input,
                px(140.),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("jwts-sign")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("HS256 İmzala"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let payload = this.jwt_sign_input.read(cx).value().to_string();
                                let secret = this.jwt_sign_secret.read(cx).value().to_string();
                                match run_jwt_sign(&payload, &secret) {
                                    Ok(tok) => this.set_output(false, "İmzalandı", tok, window, cx),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("jwts-verify")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("İmza Doğrula"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let tok = this.jwt_sign_input.read(cx).value().to_string();
                                let secret = this.jwt_sign_secret.read(cx).value().to_string();
                                match run_jwt_verify(&tok, &secret) {
                                    Ok(ok) => this.set_output(
                                        !ok,
                                        if ok { "Geçerli" } else { "Geçersiz" },
                                        if ok {
                                            "✓ JWT imzası doğrulandı."
                                        } else {
                                            "✗ JWT imzası geçersiz!"
                                        },
                                        window,
                                        cx,
                                    ),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
            )
    }

    pub(crate) fn render_chmod_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field(
                "İzin (ör. 755 veya rwxr-xr-x)",
                Input::new(&self.chmod_input),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-chmod")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Hesapla"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let val = this.chmod_input.read(cx).value().to_string();
                            match run_chmod(&val) {
                                Ok(out) => this.set_output(false, "Hesaplandı", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Hata", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_semver_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Sürüm (ör. 1.5.3)",
                        Input::new(&self.semver_left),
                        cx,
                    )))
                    .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                        "Sürüm veya Aralık (ör. ^1.2.0)",
                        Input::new(&self.semver_right),
                        cx,
                    ))),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-semver")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Karşılaştır"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let a = this.semver_left.read(cx).value().to_string();
                            let b = this.semver_right.read(cx).value().to_string();
                            match run_semver_compare(&a, &b) {
                                Ok(out) => this.set_output(false, "Tamamlandı", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Hata", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_hexdump_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(200.)).child(self.path_field(
                        "pick-hexdump-file",
                        "Dosya Yolu",
                        &self.hexdump_file,
                        false,
                        cx,
                    )))
                    .child(div().w(px(150.)).child(self.form_field(
                        "Maks. Byte",
                        Input::new(&self.hexdump_max),
                        cx,
                    ))),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-hexdump")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("Görüntüle"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let file = this.hexdump_file.read(cx).value().trim().to_string();
                            let max_b = this
                                .hexdump_max
                                .read(cx)
                                .value()
                                .trim()
                                .parse()
                                .unwrap_or(512);
                            match run_hexdump_file(&file, max_b) {
                                Ok(out) => this.set_output(false, "Tamamlandı", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Hata", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }
}
