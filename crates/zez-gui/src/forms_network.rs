use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        input::Input,
        label::Label,
        ActiveTheme as _, Disableable as _, Sizable as _,
    },
    *,
};
use tokio::sync::watch;
use zez::{
    format_bytes, format_headers_report, format_ip_report, format_subnet_report, format_tls_report,
    run_dns, run_download, run_headers_inspect, run_ip_info, run_ping, run_port_check, run_request,
    run_serve, run_subnet, run_tls_check, run_whois, DnsRecordType, HttpMethod,
};

use crate::MedCliApp;

impl MedCliApp {
    pub(crate) fn render_request_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let current_method = self.req_method;
            let methods = [
                HttpMethod::Get,
                HttpMethod::Post,
                HttpMethod::Put,
                HttpMethod::Delete,
            ];

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("url", Input::new(&_net_forms.req_url), cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            Label::new(self.tr_ui("http_method"))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .children(methods.into_iter().map(|method| {
                                    let is_active = method == current_method;
                                    let id = format!("method-{}", method.as_str());
                                    let btn = Button::new(SharedString::from(id))
                                        .cursor_pointer()
                                        .small()
                                        .label(method.as_str())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.req_method = method;
                                            cx.notify();
                                        }));
                                    if is_active {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                })),
                        ),
                )
                .child(self.textarea_with_file(
                    "load-req-headers",
                    "headers_optional_key_value_per_line",
                    &_net_forms.req_headers,
                    px(88.),
                    cx,
                ))
                .child(self.textarea_with_file(
                    "load-req-body",
                    "body_optional_default_content_type_application",
                    &_net_forms.req_body,
                    px(110.),
                    cx,
                ))
                .child(
                    div().flex().items_center().gap_2().pt_2().child(
                        Button::new("run-request")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "sending"
                            } else {
                                "send_request"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_request(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_ping_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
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
                        "host_or_ip",
                        Input::new(&_net_forms.ping_host),
                        cx,
                    )))
                    .child(div().w(px(140.)).child(self.form_field(
                        "count_count",
                        Input::new(&_net_forms.ping_count),
                        cx,
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "Not: ICMP ping bazı işletim sistemlerinde yönetici/raw socket izni gerektirebilir.",
                    ),
            )
            .child(
                div().flex().items_center().gap_2().pt_2().child(
                    Button::new("run-ping")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui(if self.is_running {
                            "pinging"
                        } else {
                            "send_ping"
                        }))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_ping(window, cx);
                        })),
                ),
            )
    }.into_any_element()
    }
    pub(crate) fn render_port_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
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
                            "host_or_ip",
                            Input::new(&_net_forms.port_host),
                            cx,
                        )))
                        .child(div().w(px(150.)).child(self.form_field(
                            "timeout_ms",
                            Input::new(&_net_forms.port_timeout),
                            cx,
                        ))),
                )
                .child(self.form_field(
                    "ports_comma_or_range_e_g_22_80_443_8000_8005",
                    Input::new(&_net_forms.port_list),
                    cx,
                ))
                .child(
                    div().flex().items_center().gap_2().pt_2().child(
                        Button::new("run-port")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "checking"
                            } else {
                                "check_ports"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_port_check(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_download_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("file_url", Input::new(&_net_forms.dl_url), cx))
                .child(self.path_field(
                    "pick-dl-out",
                    "destination_path_file_or_folder",
                    &_net_forms.dl_output,
                    true,
                    cx,
                ))
                .child(
                    div().flex().items_center().gap_2().pt_2().child(
                        Button::new("run-download")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "downloading"
                            } else {
                                "start_download"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_download(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_dns_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let current = self.dns_type;
            let types = [
                DnsRecordType::A,
                DnsRecordType::Aaaa,
                DnsRecordType::Cname,
                DnsRecordType::Mx,
                DnsRecordType::Txt,
                DnsRecordType::Ns,
            ];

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
                            "domain_name",
                            Input::new(&_net_forms.dns_domain),
                            cx,
                        )))
                        .child(div().w(px(200.)).child(self.form_field(
                            "dns_server_optional",
                            Input::new(&_net_forms.dns_server),
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            Label::new(self.tr_ui("record_type"))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .children(types.into_iter().map(|rt| {
                                    let id = format!("dns-{}", rt.as_str());
                                    let btn = Button::new(SharedString::from(id))
                                        .cursor_pointer()
                                        .small()
                                        .label(rt.as_str())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.dns_type = rt;
                                            cx.notify();
                                        }));
                                    if rt == current {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                })),
                        ),
                )
                .child(
                    div().flex().items_center().gap_2().pt_2().child(
                        Button::new("run-dns")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "querying"
                            } else {
                                "query_dns"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_dns(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_tls_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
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
                            "domain_name",
                            Input::new(&_net_forms.tls_host),
                            cx,
                        )))
                        .child(div().w(px(120.)).child(self.form_field(
                            "port",
                            Input::new(&_net_forms.tls_port),
                            cx,
                        ))),
                )
                .child(
                    div().pt_2().child(
                        Button::new("run-tls")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "checking"
                            } else {
                                "check_certificate"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_tls(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_headers_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("url", Input::new(&_net_forms.headers_url), cx))
                .child(
                    div().pt_2().child(
                        Button::new("run-headers")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "inspecting"
                            } else {
                                "inspect_headers"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_headers(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_ip_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Checkbox::new("ip-public")
                    .cursor_pointer()
                    .label(self.tr_ui("also_query_public_ip_api_ipify_org"))
                    .checked(self.ip_include_public)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        this.ip_include_public = *checked;
                        cx.notify();
                    })),
            )
            .child(
                div().pt_2().child(
                    Button::new("run-ip")
                        .cursor(if self.is_running {
                            CursorStyle::Arrow
                        } else {
                            CursorStyle::PointingHand
                        })
                        .primary()
                        .label(self.tr_ui(if self.is_running {
                            "fetching"
                        } else {
                            "fetch_network_info"
                        }))
                        .disabled(self.is_running)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.execute_ip(window, cx);
                        })),
                ),
            )
    }

    pub(crate) fn render_subnet_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.form_field("ipv4_cidr_block", Input::new(&_net_forms.subnet_cidr), cx))
                .child(
                    div().pt_2().child(
                        Button::new("run-subnet")
                            .cursor_pointer()
                            .primary()
                            .label(self.tr_ui("calculate"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_subnet(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_whois_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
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
                            "domain_or_ip",
                            Input::new(&_net_forms.whois_query),
                            cx,
                        )))
                        .child(div().w(px(220.)).child(self.form_field(
                            "whois_server_optional",
                            Input::new(&_net_forms.whois_server),
                            cx,
                        ))),
                )
                .child(
                    div().pt_2().child(
                        Button::new("run-whois")
                            .cursor(if self.is_running {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .primary()
                            .label(self.tr_ui(if self.is_running {
                                "querying"
                            } else {
                                "query_whois"
                            }))
                            .disabled(self.is_running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_whois(window, cx);
                            })),
                    ),
                )
        }
        .into_any_element()
    }
    pub(crate) fn render_serve_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        {
            let server_active = self.serve_stop_tx.is_some();
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.path_field(
                    "pick-serve-dir",
                    "directory_to_serve",
                    &_net_forms.serve_dir,
                    true,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_4()
                        .child(div().flex_1().min_w(px(180.)).child(self.form_field(
                            "bind_address",
                            Input::new(&_net_forms.serve_bind),
                            cx,
                        )))
                        .child(div().w(px(140.)).child(self.form_field(
                            "port",
                            Input::new(&_net_forms.serve_port),
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("serve-start")
                                .cursor(if server_active {
                                    CursorStyle::Arrow
                                } else {
                                    CursorStyle::PointingHand
                                })
                                .primary()
                                .label(self.tr_ui("start_server"))
                                .disabled(server_active)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_serve_start(window, cx);
                                })),
                        )
                        .child(
                            Button::new("serve-stop")
                                .cursor(if server_active {
                                    CursorStyle::PointingHand
                                } else {
                                    CursorStyle::Arrow
                                })
                                .outline()
                                .label(self.tr_ui("stop"))
                                .disabled(!server_active)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_serve_stop(window, cx);
                                })),
                        ),
                )
        }
        .into_any_element()
    }
    fn execute_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self
            .net_forms
            .as_deref()
            .map(|f| f.req_url.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let method = self.req_method;
        let headers_raw = self
            .net_forms
            .as_deref()
            .map(|f| f.req_headers.read(cx).value())
            .unwrap_or_default()
            .to_string();
        let body_raw = self
            .net_forms
            .as_deref()
            .map(|f| f.req_body.read(cx).value())
            .unwrap_or_default()
            .to_string();

        if url.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir URL girin.", window, cx);
            return;
        }

        let headers: Vec<String> = headers_raw
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        let body = if body_raw.trim().is_empty() {
            None
        } else {
            Some(body_raw)
        };

        self.is_running = true;
        self.last_status = Some((false, format!("{} gönderiliyor...", method.as_str()).into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move { run_request(&url, method, body, headers).await })
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(resp) => {
                    let is_err = resp.status >= 400;
                    let text = format!("Status: {}\n\nBody:\n{}", resp.status_display, resp.body);
                    this.set_output(
                        is_err,
                        format!("HTTP {}", resp.status_display),
                        text,
                        window,
                        cx,
                    );
                }
                Err(err) => this.set_output(true, "İstek Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_ping(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let host = self
            .net_forms
            .as_deref()
            .map(|f| f.ping_host.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let count_raw = self
            .net_forms
            .as_deref()
            .map(|f| f.ping_count.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        if host.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen bir host veya IP adresi girin.",
                window,
                cx,
            );
            return;
        }
        let count: u32 = match count_raw.parse() {
            Ok(n) if n > 0 => n,
            _ => {
                self.set_output(
                    true,
                    "Geçersiz değer",
                    "Paket sayısı 1 veya daha büyük bir tam sayı olmalıdır.",
                    window,
                    cx,
                );
                return;
            }
        };

        self.run_blocking_task(
            format!("{} pingleniyor...", host),
            "Tamamlandı",
            "Ping Hatası",
            move || Ok(run_ping(&host, count)?.join("\n")),
            window,
            cx,
        );
    }

    fn execute_port_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let host = self
            .net_forms
            .as_deref()
            .map(|f| f.port_host.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let ports = self
            .net_forms
            .as_deref()
            .map(|f| f.port_list.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let timeout_ms: u64 = self
            .net_forms
            .as_deref()
            .map(|f| f.port_timeout.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(500);

        if host.is_empty() || ports.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen host ve port bilgisini girin.",
                window,
                cx,
            );
            return;
        }

        self.run_blocking_task(
            format!("{} taranıyor...", host),
            "Tamamlandı",
            "Port Hatası",
            move || {
                let results = run_port_check(&host, &ports, timeout_ms)?;
                let lines: Vec<String> = results
                    .into_iter()
                    .map(|p| {
                        format!(
                            "{}:{} -> {}",
                            host,
                            p.port,
                            if p.open { "AÇIK" } else { "KAPALI" }
                        )
                    })
                    .collect();
                Ok(lines.join("\n"))
            },
            window,
            cx,
        );
    }

    fn execute_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self
            .net_forms
            .as_deref()
            .map(|f| f.dl_url.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let output = self
            .net_forms
            .as_deref()
            .map(|f| f.dl_output.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        if url.is_empty() || output.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen URL ve hedef yol bilgisini girin.",
                window,
                cx,
            );
            return;
        }

        self.is_running = true;
        self.last_status = Some((false, "İndiriliyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result =
                cx.background_executor()
                    .spawn(async move {
                        runtime.block_on(async move { run_download(&url, &output).await })
                    })
                    .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(res) => {
                    let msg = format!(
                        "✓ İndirildi (HTTP {})\nKonum: {}\nBoyut: {}",
                        res.status_display,
                        res.path.display(),
                        format_bytes(res.bytes)
                    );
                    this.last_output_path = Some(res.path);
                    this.set_output(false, "İndirildi", msg, window, cx);
                }
                Err(err) => this.set_output(true, "İndirme Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_dns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let domain = self
            .net_forms
            .as_deref()
            .map(|f| f.dns_domain.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let server_raw = self
            .net_forms
            .as_deref()
            .map(|f| f.dns_server.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let record_type = self.dns_type;
        if domain.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir alan adı girin.", window, cx);
            return;
        }

        self.run_blocking_task(
            format!("{} sorgulanıyor...", domain),
            "Tamamlandı",
            "DNS Hatası",
            move || {
                let server = if server_raw.is_empty() {
                    None
                } else {
                    Some(server_raw.as_str())
                };
                let records = run_dns(&domain, record_type, server)?;
                let lines: Vec<String> = records
                    .into_iter()
                    .map(|r| {
                        if let Some(ttl) = r.ttl {
                            format!("{:<6}  TTL={}s  {}", r.record_type, ttl, r.value)
                        } else {
                            format!("{:<6}  {}", r.record_type, r.value)
                        }
                    })
                    .collect();
                Ok(lines.join("\n"))
            },
            window,
            cx,
        );
    }

    fn execute_tls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let host = self
            .net_forms
            .as_deref()
            .map(|f| f.tls_host.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let port: u16 = self
            .net_forms
            .as_deref()
            .map(|f| f.tls_port.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(443);
        if host.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir alan adı girin.", window, cx);
            return;
        }

        self.run_blocking_task(
            format!("{} TLS kontrolü...", host),
            "Tamamlandı",
            "TLS Hatası",
            move || Ok(format_tls_report(&run_tls_check(&host, port)?)),
            window,
            cx,
        );
    }

    fn execute_headers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let url = self
            .net_forms
            .as_deref()
            .map(|f| f.headers_url.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        if url.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir URL girin.", window, cx);
            return;
        }

        self.is_running = true;
        self.last_status = Some((false, "İnceleniyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move { run_headers_inspect(&url, 10).await })
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(report) => this.set_output(
                    false,
                    "Tamamlandı",
                    format_headers_report(&report),
                    window,
                    cx,
                ),
                Err(err) => this.set_output(true, "İnceleme Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_ip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let include_public = self.ip_include_public;
        self.is_running = true;
        self.last_status = Some((false, "Alınıyor...".into()));
        cx.notify();

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result =
                cx.background_executor()
                    .spawn(async move {
                        runtime.block_on(async move { run_ip_info(include_public).await })
                    })
                    .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(report) => {
                    this.set_output(false, "Tamamlandı", format_ip_report(&report), window, cx)
                }
                Err(err) => this.set_output(true, "IP Hatası", err.to_string(), window, cx),
            });
        })
        .detach();
    }

    fn execute_subnet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cidr = self
            .net_forms
            .as_deref()
            .map(|f| f.subnet_cidr.read(cx).value())
            .unwrap_or_default()
            .to_string();
        match run_subnet(&cidr) {
            Ok(info) => {
                self.set_output(false, "Hesaplandı", format_subnet_report(&info), window, cx)
            }
            Err(err) => self.set_output(true, "CIDR Hatası", err.to_string(), window, cx),
        }
    }

    fn execute_whois(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_running {
            return;
        }
        let query = self
            .net_forms
            .as_deref()
            .map(|f| f.whois_query.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let server_raw = self
            .net_forms
            .as_deref()
            .map(|f| f.whois_server.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        if query.is_empty() {
            self.set_output(
                true,
                "Eksik alan",
                "Lütfen alan adı veya IP girin.",
                window,
                cx,
            );
            return;
        }

        self.run_blocking_task(
            format!("{} WHOIS sorgulanıyor...", query),
            "Tamamlandı",
            "WHOIS Hatası",
            move || {
                let server = if server_raw.is_empty() {
                    None
                } else {
                    Some(server_raw.as_str())
                };
                run_whois(&query, server)
            },
            window,
            cx,
        );
    }

    fn execute_serve_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.serve_stop_tx.is_some() {
            return;
        }
        let dir = self
            .net_forms
            .as_deref()
            .map(|f| f.serve_dir.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let bind = self
            .net_forms
            .as_deref()
            .map(|f| f.serve_bind.read(cx).value())
            .unwrap_or_default()
            .trim()
            .to_string();
        let port: u16 = self
            .net_forms
            .as_deref()
            .map(|f| f.serve_port.read(cx).value())
            .unwrap_or_default()
            .trim()
            .parse()
            .unwrap_or(8080);
        if dir.is_empty() {
            self.set_output(true, "Eksik alan", "Lütfen bir dizin girin.", window, cx);
            return;
        }

        let (tx, rx) = watch::channel(false);
        self.serve_stop_tx = Some(tx);
        let logs = Arc::new(Mutex::new(Vec::<String>::new()));
        let logs_cb = logs.clone();

        self.set_output(
            false,
            format!("Sunucu çalışıyor (:{})", port),
            format!(
                "HTTP sunucusu başlatılıyor: http://{}:{}\nDizin: {}",
                bind, port, dir
            ),
            window,
            cx,
        );

        let runtime = self.runtime.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    runtime.block_on(async move {
                        run_serve(PathBuf::from(dir), &bind, port, rx, move |line| {
                            if let Ok(mut buf) = logs_cb.lock() {
                                buf.push(line);
                            }
                        })
                        .await
                    })
                })
                .await;

            let summary = logs.lock().map(|b| b.join("\n")).unwrap_or_default();

            let _ = this.update_in(cx, |this, window, cx| {
                this.serve_stop_tx = None;
                match result {
                    Ok(()) => this.set_output(false, "Sunucu durdu", summary, window, cx),
                    Err(err) => this.set_output(
                        true,
                        "Sunucu Hatası",
                        format!("{}\n{}", err, summary),
                        window,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn execute_serve_stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tx) = self.serve_stop_tx.take() {
            let _ = tx.send(true);
            self.last_status = Some((false, "Durduruluyor...".into()));
            cx.notify();
        } else {
            self.set_output(false, "Hazır", "Çalışan bir sunucu yok.", window, cx);
        }
    }
}
