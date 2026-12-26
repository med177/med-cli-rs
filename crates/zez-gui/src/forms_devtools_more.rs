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
    pub(crate) fn render_jq_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field(
                    "path_query_e_g_users_0_email_or_items_id",
                    Input::new(&_dev_forms.jq_query),
                    cx,
                ))
                .child(self.textarea_with_file(
                    "load-jq-file",
                    "json_data",
                    &_dev_forms.jq_input,
                    px(160.),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-jq")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("query"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let j = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.jq_input.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
                                let q = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.jq_query.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
                                match run_jq(&j, &q) {
                                    Ok(out) => this.set_output(false, "Eşleşti", out, window, cx),
                                    Err(err) => this.set_output(
                                        true,
                                        "jq Hatası",
                                        err.to_string(),
                                        window,
                                        cx,
                                    ),
                                }
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_sql_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.textarea_with_file(
                    "load-sql-file",
                    "sql_query",
                    &_dev_forms.sql_input,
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
                                .label(self.tr_ui("format"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let s = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.sql_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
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
                                .label(self.tr_ui("minify_single_line"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let s = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.sql_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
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
        .into_any_element()
    }
    pub(crate) fn render_curl_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.textarea_with_file(
                    "load-curl-file",
                    "curl_command",
                    &_dev_forms.curl_input,
                    px(140.),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-curl")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("convert"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let cmd = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.curl_input.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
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
        .into_any_element()
    }
    pub(crate) fn render_escape_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                            let btn =
                                Button::new(SharedString::from(format!("esc-{}", k.as_str())))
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
                    "text",
                    &_dev_forms.escape_input,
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
                                .label(self.tr_ui("escape"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let t = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.escape_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
                                    match run_escape(&t, this.escape_kind, false) {
                                        Ok(out) => {
                                            this.set_output(false, "Escaped", out, window, cx)
                                        }
                                        Err(err) => this.set_output(
                                            true,
                                            "Hata",
                                            err.to_string(),
                                            window,
                                            cx,
                                        ),
                                    }
                                })),
                        )
                        .child(
                            Button::new("esc-undo")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("unescape"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let t = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.escape_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
                                    match run_escape(&t, this.escape_kind, true) {
                                        Ok(out) => {
                                            this.set_output(false, "Unescaped", out, window, cx)
                                        }
                                        Err(err) => this.set_output(
                                            true,
                                            "Hata",
                                            err.to_string(),
                                            window,
                                            cx,
                                        ),
                                    }
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_text_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                    "text",
                    &_dev_forms.text_input,
                    px(150.),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            Label::new(self.tr_ui("actions"))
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
                                            let input = this
                                                .dev_forms
                                                .as_deref()
                                                .map(|f| f.text_input.read(cx).value())
                                                .unwrap_or_default()
                                                .to_string();
                                            let out = run_text_tool(&input, act);
                                            this.set_output(false, act.as_str(), out, window, cx);
                                        }))
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_md_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.textarea_with_file(
                    "load-md-file",
                    "markdown_text",
                    &_dev_forms.md_input,
                    px(170.),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-md")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("convert_to_html"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let md = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.md_input.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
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
        .into_any_element()
    }
    pub(crate) fn render_jwt_sign_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("secret_key", Input::new(&_dev_forms.jwt_sign_secret), cx))
                .child(self.textarea_with_file(
                    "load-jwts-file",
                    "payload_json_to_sign_or_jwt_token_to_verify",
                    &_dev_forms.jwt_sign_input,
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
                                .label(self.tr_ui("sign_hs256"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let payload = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.jwt_sign_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
                                    let secret = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.jwt_sign_secret.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
                                    match run_jwt_sign(&payload, &secret) {
                                        Ok(tok) => {
                                            this.set_output(false, "İmzalandı", tok, window, cx)
                                        }
                                        Err(err) => this.set_output(
                                            true,
                                            "Hata",
                                            err.to_string(),
                                            window,
                                            cx,
                                        ),
                                    }
                                })),
                        )
                        .child(
                            Button::new("jwts-verify")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("verify_signature"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let tok = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.jwt_sign_input.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
                                    let secret = this
                                        .dev_forms
                                        .as_deref()
                                        .map(|f| f.jwt_sign_secret.read(cx).value())
                                        .unwrap_or_default()
                                        .to_string();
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
                                        Err(err) => this.set_output(
                                            true,
                                            "Hata",
                                            err.to_string(),
                                            window,
                                            cx,
                                        ),
                                    }
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_chmod_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field(
                    "permission_e_g_755_or_rwxr_xr_x",
                    Input::new(&_dev_forms.chmod_input),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-chmod")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("calculate"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let val = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.chmod_input.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
                                match run_chmod(&val) {
                                    Ok(out) => {
                                        this.set_output(false, "Hesaplandı", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_semver_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                            "version_e_g_1_5_3",
                            Input::new(&_dev_forms.semver_left),
                            cx,
                        )))
                        .child(div().flex_1().min_w(px(160.)).child(self.form_field(
                            "version_or_range_e_g_1_2_0",
                            Input::new(&_dev_forms.semver_right),
                            cx,
                        ))),
                )
                .child(
                    div().pt_1().child(
                        Button::new("run-semver")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("compare"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let a = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.semver_left.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
                                let b = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.semver_right.read(cx).value())
                                    .unwrap_or_default()
                                    .to_string();
                                match run_semver_compare(&a, &b) {
                                    Ok(out) => {
                                        this.set_output(false, "Tamamlandı", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_hexdump_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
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
                            "file_path",
                            &_dev_forms.hexdump_file,
                            false,
                            cx,
                        )))
                        .child(div().w(px(150.)).child(self.form_field(
                            "max_bytes",
                            Input::new(&_dev_forms.hexdump_max),
                            cx,
                        ))),
                )
                .child(
                    div().pt_1().child(
                        Button::new("run-hexdump")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("view"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let file = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.hexdump_file.read(cx).value())
                                    .unwrap_or_default()
                                    .trim()
                                    .to_string();
                                let max_b = this
                                    .dev_forms
                                    .as_deref()
                                    .map(|f| f.hexdump_max.read(cx).value())
                                    .unwrap_or_default()
                                    .trim()
                                    .parse()
                                    .unwrap_or(512);
                                match run_hexdump_file(&file, max_b) {
                                    Ok(out) => {
                                        this.set_output(false, "Tamamlandı", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
                )
        }
        .into_any_element()
    }
}
