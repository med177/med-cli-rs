use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        Disableable as _,
    },
    *,
};
use zez::{
    format_bench_report, run_bench, run_hmac_sha256_hex, run_lookup, run_mac_format,
    run_mac_generate, run_password_strength, run_pbkdf2_sha256_hex, run_probe, run_ws_send,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_bench_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field("target_url", Input::new(&self.bench_url), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().w(px(160.)).child(self.form_field(
                        "total_requests",
                        Input::new(&self.bench_total),
                        cx,
                    )))
                    .child(div().w(px(160.)).child(self.form_field(
                        "concurrency",
                        Input::new(&self.bench_conc),
                        cx,
                    ))),
            )
            .child(
                div().pt_1().child(
                    Button::new("run-bench")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui(if self.is_running {
                            "benchmark_running"
                        } else {
                            "start_benchmark"
                        }))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_bench(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_lookup_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field(
                "http_status_code_or_tcp_port_e_g_404_429_5432",
                Input::new(&self.lookup_code),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-lookup")
                        .cursor_pointer()
                        .primary()
                        .label(self.tr_ui("query"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let code = this.lookup_code.read(cx).value().to_string();
                            match run_lookup(&code) {
                                Ok(out) => this.set_output(false, "Bulundu", out, window, cx),
                                Err(err) => {
                                    this.set_output(true, "Hata", err.to_string(), window, cx)
                                }
                            }
                        })),
                ),
            )
    }

    pub(crate) fn render_mac_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                        "mac_address_to_format",
                        Input::new(&self.mac_input),
                        cx,
                    )))
                    .child(div().w(px(120.)).child(self.form_field(
                        "count",
                        Input::new(&self.mac_count),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("mac-format")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("format"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let raw = this.mac_input.read(cx).value().to_string();
                                match run_mac_format(&raw) {
                                    Ok(out) => {
                                        this.set_output(false, "Biçimlendirildi", out, window, cx)
                                    }
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    )
                    .child(
                        Button::new("mac-gen")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("generate_random_mac"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let count =
                                    this.mac_count.read(cx).value().trim().parse().unwrap_or(1);
                                match run_mac_generate(count) {
                                    Ok(out) => this.set_output(false, "Üretildi", out, window, cx),
                                    Err(err) => {
                                        this.set_output(true, "Hata", err.to_string(), window, cx)
                                    }
                                }
                            })),
                    ),
            )
    }

    pub(crate) fn render_probe_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.textarea_with_file(
                "load-probe-file",
                "url_list_one_per_line",
                &self.probe_urls,
                px(140.),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-probe")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui(if self.is_running {
                            "checking"
                        } else {
                            "start_batch_probe"
                        }))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_probe(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_ws_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field("websocket_url_ws_wss", Input::new(&self.ws_url), cx))
            .child(self.textarea_with_file(
                "load-ws-file",
                "message_to_send",
                &self.ws_message,
                px(100.),
                cx,
            ))
            .child(
                div().pt_1().child(
                    Button::new("run-ws")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui(if self.is_running {
                            "connecting"
                        } else {
                            "connect_and_send"
                        }))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_ws(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_crypto_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.form_field("message_password", Input::new(&self.crypto_input), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                        "secret_salt",
                        Input::new(&self.crypto_secret),
                        cx,
                    )))
                    .child(div().w(px(160.)).child(self.form_field(
                        "pbkdf2_iterations",
                        Input::new(&self.crypto_iters),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("crypto-hmac")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("hmac_sha256"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let msg = this.crypto_input.read(cx).value().to_string();
                                let sec = this.crypto_secret.read(cx).value().to_string();
                                let out =
                                    format!("HMAC-SHA256: {}", run_hmac_sha256_hex(&sec, &msg));
                                this.set_output(false, "HMAC", out, window, cx);
                            })),
                    )
                    .child(
                        Button::new("crypto-pbkdf2")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("derive_pbkdf2"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let pw = this.crypto_input.read(cx).value().to_string();
                                let salt = this.crypto_secret.read(cx).value().to_string();
                                let iters = this
                                    .crypto_iters
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse()
                                    .unwrap_or(10_000);
                                let out = format!(
                                    "PBKDF2-HMAC-SHA256 ({} iter): {}",
                                    iters,
                                    run_pbkdf2_sha256_hex(&pw, &salt, iters)
                                );
                                this.set_output(false, "PBKDF2", out, window, cx);
                            })),
                    )
                    .child(
                        Button::new("crypto-strength")
                            .cursor_pointer()
                            .outline()
                            .label(self.tr_ui("measure_password_strength"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let pw = this.crypto_input.read(cx).value().to_string();
                                this.set_output(
                                    false,
                                    "Entropi",
                                    run_password_strength(&pw),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    fn execute_bench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self.bench_url.read(cx).value().trim().to_string();
        let total = self
            .bench_total
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(20);
        let conc = self.bench_conc.read(cx).value().trim().parse().unwrap_or(5);
        self.is_running = true;
        self.last_status = Some((false, "Benchmark çalışıyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move { run_bench(&url, total, conc).await })
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(r) => this.set_output(false, "Tamamlandı", format_bench_report(&r), window, cx),
                Err(err) => this.set_output(true, "Bench Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_probe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let urls = self.probe_urls.read(cx).value().to_string();
        self.is_running = true;
        self.last_status = Some((false, "URL'ler kontrol ediliyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { runtime.block_on(async move { run_probe(&urls).await }) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(out) => this.set_output(false, "Tamamlandı", out, window, cx),
                Err(err) => this.set_output(true, "Probe Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_ws(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self.ws_url.read(cx).value().trim().to_string();
        let msg = self.ws_message.read(cx).value().to_string();
        self.is_running = true;
        self.last_status = Some((false, "WebSocket bağlanıyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result =
                cx.background_executor()
                    .spawn(async move {
                        runtime.block_on(async move { run_ws_send(&url, &msg, 5).await })
                    })
                    .await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(out) => this.set_output(false, "Tamamlandı", out, window, cx),
                Err(err) => this.set_output(true, "WS Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }
}
