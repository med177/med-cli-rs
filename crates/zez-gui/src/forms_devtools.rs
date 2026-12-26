use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        input::Input,
        label::Label,
        ActiveTheme as _, Sizable as _,
    },
    *,
};
use zez::{
    parse_color_to_rgb, run_convert_color, run_convert_number, run_cron_explain, run_diff_files,
    run_diff_texts, run_encode, run_format_convert, run_gen_password, run_gen_uuid, run_json,
    run_jwt_decode, run_mock, run_qr_detailed, run_regex_test, run_time_from_datetime,
    run_time_from_timestamp, run_time_now, DataFormat, EncodeAction, EncodeKind, JsonAction,
    MockKind, PasswordOptions,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_json_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.textarea_with_file(
                    "load-json-file",
                    "json_input",
                    &_dev_forms.json_input,
                    px(180.),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child(
                            Button::new("json-format")
                                .cursor_pointer()
                                .primary()
                                .label(self.tr_ui("format_pretty"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_json(JsonAction::Format, window, cx);
                                })),
                        )
                        .child(
                            Button::new("json-minify")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("minify"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_json(JsonAction::Minify, window, cx);
                                })),
                        )
                        .child(
                            Button::new("json-validate")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("validate"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_json(JsonAction::Validate, window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_encode_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let current_kind = self.encode_kind;
            let kinds = [EncodeKind::Base64, EncodeKind::Base64Url, EncodeKind::Url];

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            Label::new(self.tr_ui("encoding_kind"))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .children(kinds.into_iter().map(|kind| {
                                    let btn = Button::new(SharedString::from(format!(
                                        "enc-{}",
                                        kind.as_str()
                                    )))
                                    .cursor_pointer()
                                    .small()
                                    .label(kind.as_str())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.encode_kind = kind;
                                        cx.notify();
                                    }));
                                    if kind == current_kind {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                })),
                        ),
                )
                .child(self.textarea_with_file(
                    "load-encode-file",
                    "text",
                    &_dev_forms.encode_input,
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
                            Button::new("enc-run-encode")
                                .cursor_pointer()
                                .primary()
                                .label(self.tr_ui("encode"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_encode(EncodeAction::Encode, window, cx);
                                })),
                        )
                        .child(
                            Button::new("enc-run-decode")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("decode"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_encode(EncodeAction::Decode, window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_jwt_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.textarea_with_file(
                    "load-jwt-file",
                    "jwt_token_optional_bearer_prefix",
                    &_dev_forms.jwt_input,
                    px(140.),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("jwt-decode")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("decode_jwt"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_jwt(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_gen_form(&self, cx: &mut Context<Self>) -> AnyElement {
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
                        .child(div().w(px(140.)).child(self.form_field(
                            "count",
                            Input::new(&_dev_forms.gen_count),
                            cx,
                        )))
                        .child(div().w(px(160.)).child(self.form_field(
                            "password_length",
                            Input::new(&_dev_forms.gen_length),
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(
                            Checkbox::new("gen-upper")
                                .cursor_pointer()
                                .label(self.tr_ui("uppercase_a_z"))
                                .checked(self.gen_upper)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.gen_upper = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Checkbox::new("gen-lower")
                                .cursor_pointer()
                                .label(self.tr_ui("lowercase_a_z"))
                                .checked(self.gen_lower)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.gen_lower = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Checkbox::new("gen-digits")
                                .cursor_pointer()
                                .label(self.tr_ui("digits_0_9"))
                                .checked(self.gen_digits)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.gen_digits = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Checkbox::new("gen-symbols")
                                .cursor_pointer()
                                .label(self.tr_ui("symbols_athash"))
                                .checked(self.gen_symbols)
                                .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                    this.gen_symbols = *checked;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("gen-uuid")
                                .cursor_pointer()
                                .primary()
                                .label(self.tr_ui("generate_uuid_v4"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_gen_uuid(window, cx);
                                })),
                        )
                        .child(
                            Button::new("gen-password")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("generate_password"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_gen_password(window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_time_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field(
                    "unix_timestamp_or_utc_date",
                    Input::new(&_dev_forms.time_input),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child(
                            Button::new("time-convert")
                                .cursor_pointer()
                                .primary()
                                .label(self.tr_ui("convert"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_time_convert(window, cx);
                                })),
                        )
                        .child(
                            Button::new("time-now")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("current_time"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_time_now(window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_regex_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("regex_pattern", Input::new(&_dev_forms.regex_pattern), cx))
                .child(self.textarea_with_file(
                    "load-regex-file",
                    "test_text",
                    &_dev_forms.regex_text,
                    px(140.),
                    cx,
                ))
                .child(
                    Checkbox::new("regex-ignore-case")
                        .cursor_pointer()
                        .label(self.tr_ui("case_insensitive"))
                        .checked(self.regex_ignore_case)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.regex_ignore_case = *checked;
                            cx.notify();
                        })),
                )
                .child(
                    div().pt_1().child(
                        Button::new("run-regex")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("test"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_regex(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_diff_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let files_mode = self.diff_files_mode;
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    Checkbox::new("diff-files-mode")
                        .cursor_pointer()
                        .label(self.tr_ui("compare_as_file_paths"))
                        .checked(files_mode)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.diff_files_mode = *checked;
                            cx.notify();
                        })),
                )
                .child(if files_mode {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().flex_1().min_w(px(180.)).child(self.path_field(
                            "pick-diff-left",
                            "first_file",
                            &_dev_forms.diff_left_file,
                            false,
                            cx,
                        )))
                        .child(div().flex_1().min_w(px(180.)).child(self.path_field(
                            "pick-diff-right",
                            "second_file",
                            &_dev_forms.diff_right_file,
                            false,
                            cx,
                        )))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .child(self.textarea_with_file(
                                    "load-diff-left",
                                    "left_text",
                                    &_dev_forms.diff_left_text,
                                    px(140.),
                                    cx,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(200.))
                                .child(self.textarea_with_file(
                                    "load-diff-right",
                                    "right_text",
                                    &_dev_forms.diff_right_text,
                                    px(140.),
                                    cx,
                                )),
                        )
                        .into_any_element()
                })
                .child(
                    div().pt_1().child(
                        Button::new("run-diff")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("show_diff"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_diff(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_convert_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field(
                    "value_number_255_0xff_0b1010_color_hashff6600",
                    Input::new(&_dev_forms.convert_input),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child(
                            Button::new("conv-num")
                                .cursor_pointer()
                                .primary()
                                .label(self.tr_ui("convert_number_base"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_convert_number(window, cx);
                                })),
                        )
                        .child(
                            Button::new("conv-color")
                                .cursor_pointer()
                                .outline()
                                .label(self.tr_ui("convert_color"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_convert_color(window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_cron_form(&self, cx: &mut Context<Self>) -> AnyElement {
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
                        .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                            "cron_expression_5_fields",
                            Input::new(&_dev_forms.cron_expr),
                            cx,
                        )))
                        .child(div().w(px(140.)).child(self.form_field(
                            "next_count",
                            Input::new(&_dev_forms.cron_count),
                            cx,
                        ))),
                )
                .child(
                    div().pt_1().child(
                        Button::new("run-cron")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("explain_and_calculate"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_cron(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_format_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let formats = [
                DataFormat::Json,
                DataFormat::Toml,
                DataFormat::Yaml,
                DataFormat::Csv,
            ];
            let from_fmt = self.format_from;
            let to_fmt = self.format_to;

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_6()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    Label::new(self.tr_ui("source_format"))
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground),
                                )
                                .child(div().flex().flex_wrap().gap_2().children(
                                    formats.into_iter().map(|f| {
                                        let btn = Button::new(SharedString::from(format!(
                                            "fmt-from-{}",
                                            f.as_str()
                                        )))
                                        .cursor_pointer()
                                        .small()
                                        .label(f.as_str())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.format_from = f;
                                            cx.notify();
                                        }));
                                        if f == from_fmt {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        }
                                    }),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    Label::new(self.tr_ui("target_format"))
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground),
                                )
                                .child(div().flex().flex_wrap().gap_2().children(
                                    formats.into_iter().map(|f| {
                                        let btn = Button::new(SharedString::from(format!(
                                            "fmt-to-{}",
                                            f.as_str()
                                        )))
                                        .cursor_pointer()
                                        .small()
                                        .label(f.as_str())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.format_to = f;
                                            cx.notify();
                                        }));
                                        if f == to_fmt {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        }
                                    }),
                                )),
                        ),
                )
                .child(self.textarea_with_file(
                    "load-format-file",
                    "input_data",
                    &_dev_forms.format_input,
                    px(160.),
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-format")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("convert"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_format(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_qr_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("text_or_url", Input::new(&_dev_forms.qr_content), cx))
                .child(self.path_field(
                    "pick-qr-svg",
                    "svg_output_path_optional_e_g_qr_svg_preview",
                    &_dev_forms.qr_svg_path,
                    true,
                    cx,
                ))
                .child(
                    div().pt_1().child(
                        Button::new("run-qr")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("generate_qr_code"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_qr(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_mock_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_dev_forms) = self.dev_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let current = self.mock_kind;
            let kinds = [
                MockKind::Lorem,
                MockKind::UsersJson,
                MockKind::Emails,
                MockKind::Ips,
            ];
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
                                Button::new(SharedString::from(format!("mock-{}", k.as_str())))
                                    .cursor_pointer()
                                    .small()
                                    .label(k.as_str())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mock_kind = k;
                                        cx.notify();
                                    }));
                            if k == current {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                        })),
                )
                .child(div().w(px(140.)).child(self.form_field(
                    "count",
                    Input::new(&_dev_forms.mock_count),
                    cx,
                )))
                .child(
                    div().pt_1().child(
                        Button::new("run-mock")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("generate"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_mock(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    fn execute_json(&mut self, action: JsonAction, window: &mut Window, cx: &mut Context<Self>) {
        let input = self
            .dev_forms
            .as_deref()
            .map(|f| f.json_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_json(&input, action) {
            Ok(out) => self.set_output(false, action.as_str(), out, window, cx),
            Err(err) => self.set_output(true, "JSON Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_encode(
        &mut self,
        action: EncodeAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self
            .dev_forms
            .as_deref()
            .map(|f| f.encode_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_encode(&input, self.encode_kind, action) {
            Ok(out) => self.set_output(
                false,
                format!("{} {}", self.encode_kind.as_str(), action.as_str()),
                out,
                window,
                cx,
            ),
            Err(err) => self.set_output(true, "Kodlama Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_jwt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self
            .dev_forms
            .as_deref()
            .map(|f| f.jwt_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_jwt_decode(&token) {
            Ok(decoded) => {
                let mut text = format!(
                    "Header:\n{}\n\nPayload:\n{}",
                    decoded.header_pretty, decoded.payload_pretty
                );
                if !decoded.time_notes.is_empty() {
                    text.push_str("\n\nZaman Bilgisi:\n");
                    for note in decoded.time_notes {
                        text.push_str(&format!("- {}\n", note));
                    }
                }
                text.push_str(&format!("\nSignature:\n{}", decoded.signature));
                self.set_output(false, "Çözüldü", text, window, cx);
            }
            Err(err) => self.set_output(true, "JWT Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_gen_uuid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self
            .dev_forms
            .as_deref()
            .map(|f| f.gen_count.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(1);
        match run_gen_uuid(count) {
            Ok(list) => self.set_output(false, "UUID Üretildi", list.join("\n"), window, cx),
            Err(err) => self.set_output(true, "Üretim Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_gen_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self
            .dev_forms
            .as_deref()
            .map(|f| f.gen_count.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(1);
        let length = self
            .dev_forms
            .as_deref()
            .map(|f| f.gen_length.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(20);
        let opts = PasswordOptions {
            length,
            uppercase: self.gen_upper,
            lowercase: self.gen_lower,
            digits: self.gen_digits,
            symbols: self.gen_symbols,
            count,
        };
        match run_gen_password(&opts) {
            Ok(list) => self.set_output(false, "Şifre Üretildi", list.join("\n"), window, cx),
            Err(err) => self.set_output(true, "Üretim Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_time_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let res = run_time_now();
        let text = format!(
            "Unix (sn): {}\nUnix (ms): {}\nUTC ISO  : {}\nUTC      : {}",
            res.unix_seconds, res.unix_millis, res.utc_iso, res.utc_readable
        );
        self.set_output(false, "Şimdiki Zaman", text, window, cx);
    }

    fn execute_time_convert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self
            .dev_forms
            .as_deref()
            .map(|f| f.time_input.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        if raw.is_empty() {
            self.execute_time_now(window, cx);
            return;
        }
        let result = if raw.parse::<i64>().is_ok() {
            run_time_from_timestamp(&raw)
        } else {
            run_time_from_datetime(&raw)
        };
        match result {
            Ok(res) => {
                let text = format!(
                    "Unix (sn): {}\nUnix (ms): {}\nUTC ISO  : {}\nUTC      : {}",
                    res.unix_seconds, res.unix_millis, res.utc_iso, res.utc_readable
                );
                self.set_output(false, "Dönüştürüldü", text, window, cx);
            }
            Err(err) => self.set_output(true, "Tarih Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_regex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pattern = self
            .dev_forms
            .as_deref()
            .map(|f| f.regex_pattern.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let text = self
            .dev_forms
            .as_deref()
            .map(|f| f.regex_text.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_regex_test(&pattern, &text, self.regex_ignore_case) {
            Ok(out) => self.set_output(false, "Tamamlandı", out, window, cx),
            Err(err) => self.set_output(true, "Regex Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.diff_files_mode {
            let left = self
                .dev_forms
                .as_deref()
                .map(|f| f.diff_left_file.read(cx).value())
                .unwrap_or_default()
                .trim()
                .to_string();
            let right = self
                .dev_forms
                .as_deref()
                .map(|f| f.diff_right_file.read(cx).value())
                .unwrap_or_default()
                .trim()
                .to_string();
            match run_diff_files(&left, &right) {
                Ok(out) => self.set_output(false, "Karşılaştırıldı", out, window, cx),
                Err(err) => self.set_output(true, "Diff Hatası", err.to_string(), window, cx),
            }
        } else {
            let left = self
                .dev_forms
                .as_deref()
                .map(|f| f.diff_left_text.read(cx).value())
                .unwrap_or_default()
                .to_string();
            let right = self
                .dev_forms
                .as_deref()
                .map(|f| f.diff_right_text.read(cx).value())
                .unwrap_or_default()
                .to_string();
            let out = run_diff_texts(&left, &right);
            self.set_output(false, "Karşılaştırıldı", out, window, cx);
        }
    }

    fn execute_convert_number(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self
            .dev_forms
            .as_deref()
            .map(|f| f.convert_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        self.color_preview = None;
        match run_convert_number(&raw) {
            Ok(out) => self.set_output(false, "Dönüştürüldü", out, window, cx),
            Err(err) => self.set_output(true, "Dönüşüm Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_convert_color(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self
            .dev_forms
            .as_deref()
            .map(|f| f.convert_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_convert_color(&raw) {
            Ok(out) => {
                self.color_preview = parse_color_to_rgb(&raw).ok();
                self.set_output(false, "Dönüştürüldü", out, window, cx);
            }
            Err(err) => {
                self.color_preview = None;
                self.set_output(true, "Renk Hatası", err.to_string(), window, cx);
            }
        }
    }

    fn execute_cron(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let expr = self
            .dev_forms
            .as_deref()
            .map(|f| f.cron_expr.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let next = self
            .dev_forms
            .as_deref()
            .map(|f| f.cron_count.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(5);
        match run_cron_explain(&expr, next) {
            Ok(out) => self.set_output(false, "Açıklandı", out, window, cx),
            Err(err) => self.set_output(true, "Cron Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self
            .dev_forms
            .as_deref()
            .map(|f| f.format_input.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_format_convert(&input, self.format_from, self.format_to) {
            Ok(out) => self.set_output(
                false,
                format!(
                    "{} → {}",
                    self.format_from.as_str(),
                    self.format_to.as_str()
                ),
                out,
                window,
                cx,
            ),
            Err(err) => self.set_output(true, "Format Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self
            .dev_forms
            .as_deref()
            .map(|f| f.qr_content.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let svg_raw = self
            .dev_forms
            .as_deref()
            .map(|f| f.qr_svg_path.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        // Klasör seçildiyse otomatik olarak `qr.svg` dosya adı ekle
        let svg_resolved = if svg_raw.is_empty() {
            None
        } else {
            let p = std::path::Path::new(&svg_raw);
            if p.is_dir() {
                Some(p.join("qr.svg").to_string_lossy().into_owned())
            } else {
                Some(svg_raw)
            }
        };
        match run_qr_detailed(&content, svg_resolved.as_deref()) {
            Ok(preview) => {
                let saved_path = preview.saved_path.clone();
                let msg = if let Some(ref p) = saved_path {
                    format!(
                        "✓ QR SVG kaydedildi:\n{}\n\nYukarıdaki önizlemeden kontrol edebilir veya 'Dosyayı Aç' / 'Klasörde Göster' ile doğrudan erişebilirsiniz.",
                        p.display()
                    )
                } else {
                    format!(
                        "QR kod üretildi ({} × {} modül).\nSVG dosyası olarak kaydetmek için yukarıdan bir çıktı yolu seçin.",
                        preview.width, preview.width
                    )
                };
                self.last_output_path = saved_path;
                self.qr_preview = Some(preview);
                self.set_output(false, "QR Üretildi", msg, window, cx);
            }
            Err(err) => {
                self.qr_preview = None;
                self.last_output_path = None;
                self.set_output(true, "QR Hatası", err.to_string(), window, cx);
            }
        }
    }

    fn execute_mock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self
            .dev_forms
            .as_deref()
            .map(|f| f.mock_count.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(3);
        match run_mock(self.mock_kind, count) {
            Ok(out) => self.set_output(false, "Üretildi", out, window, cx),
            Err(err) => self.set_output(true, "Üretim Hatası", err.to_string(), window, cx),
        }
    }
}
