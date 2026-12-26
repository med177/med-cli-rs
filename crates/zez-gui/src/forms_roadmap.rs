//! Yol haritası araçları için masaüstü GUI formları (21 yeni sayfa) ve paylaşılan UX yardımcıları.

use std::path::PathBuf;

use crate::prelude::*;
use zez::{
    csv_to_json, format_bits_report, format_bulk_replace_report, format_csv_table, format_env_diff,
    format_git_stats, format_image_info, format_mail_check_report, format_scan_report,
    format_speedtest_report, format_sync_report, format_traceroute_report, format_tree_report,
    local_rag_ask, local_rag_ingest_dir, local_rag_ingest_file, run_bits, run_bulk_replace,
    run_cidr_scan, run_csv_parse, run_decrypt_file, run_docker_logs, run_docker_ps,
    run_encrypt_file, run_env_diff, run_fake, run_git_stats, run_graphql, run_http_proxy,
    run_http_snippet, run_image_info, run_image_transform, run_mail_check, run_pdf_extract_text,
    run_pdf_info, run_pdf_merge, run_pdf_split, run_pipeline, run_speedtest, run_sync,
    run_traceroute, run_tree, FakeKind, LocalVectorDb, SnippetLang,
};

/// Tek bir yol haritası sayfasının birbirinden bağımsız girdi durumu.
#[derive(Clone)]
pub(crate) struct RoadmapPageData {
    pub(crate) target: String,
    pub(crate) secondary: String,
    pub(crate) opt1: String,
    pub(crate) opt2: String,
    pub(crate) password: String,
    pub(crate) body: String,
    pub(crate) flag: bool,
    pub(crate) fake_kind: FakeKind,
    pub(crate) snippet_lang: SnippetLang,
}

impl Default for RoadmapPageData {
    fn default() -> Self {
        Self {
            target: String::new(),
            secondary: String::new(),
            opt1: String::new(),
            opt2: String::new(),
            password: String::new(),
            body: String::new(),
            flag: false,
            fake_kind: FakeKind::Person,
            snippet_lang: SnippetLang::Rust,
        }
    }
}

/// Verilen sayfa ortak `RoadmapState` kontrol havuzunu kullanan sayfalardan biri mi?
pub(crate) fn is_roadmap_page(page: Page) -> bool {
    matches!(
        page,
        Page::Traceroute
            | Page::Scan
            | Page::Speedtest
            | Page::MailCheck
            | Page::Proxy
            | Page::Graphql
            | Page::Sync
            | Page::Encrypt
            | Page::Image
            | Page::Pdf
            | Page::Tree
            | Page::Replace
            | Page::Csv
            | Page::Bits
            | Page::Fake
            | Page::Snippet
            | Page::Git
            | Page::EnvDiff
            | Page::Docker
            | Page::Pipe
            | Page::LocalRag
    )
}

/// Yol haritası sayfalarının girdi durumlarını sayfa bazlı izole biçimde saklar.
pub(crate) struct RoadmapState {
    pub(crate) rm_target: Entity<InputState>,
    pub(crate) rm_secondary: Entity<InputState>,
    pub(crate) rm_opt1: Entity<InputState>,
    pub(crate) rm_opt2: Entity<InputState>,
    pub(crate) rm_password: Entity<InputState>,
    pub(crate) rm_body: Entity<TextareaState>,
    pub(crate) rm_flag: bool,
    pub(crate) rm_fake_kind: FakeKind,
    pub(crate) rm_snippet_lang: SnippetLang,
    pub(crate) rm_proxy_stop: Option<tokio::sync::watch::Sender<bool>>,
    pub(crate) per_page: HashMap<Page, RoadmapPageData>,
}

impl RoadmapState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<MedCliApp>) -> Self {
        let inp = |ph: &'static str, def: &str, w: &mut Window, cx: &mut Context<MedCliApp>| {
            let def_s = def.to_string();
            cx.new(|cx| {
                let st = InputState::new(w, cx).placeholder(ph);
                if def_s.is_empty() {
                    st
                } else {
                    st.default_value(def_s)
                }
            })
        };
        let ta = |ph: &'static str, w: &mut Window, cx: &mut Context<MedCliApp>| {
            cx.new(|cx| TextareaState::new(w, cx).placeholder(ph))
        };
        Self {
            rm_target: inp("Hedef / Yol / URL...", "", window, cx),
            rm_secondary: inp("İkinci yol / çıktı / parametre...", "", window, cx),
            rm_opt1: inp("Ek seçenek 1...", "", window, cx),
            rm_opt2: inp("Ek seçenek 2...", "", window, cx),
            rm_password: inp("Parola / gizli anahtar...", "", window, cx),
            rm_body: ta(
                "Metin / JSON / CSV / GraphQL sorgusu / pipe adımları...",
                window,
                cx,
            ),
            rm_flag: false,
            rm_fake_kind: FakeKind::Person,
            rm_snippet_lang: SnippetLang::Rust,
            rm_proxy_stop: None,
            per_page: HashMap::new(),
        }
    }

    /// Geçerli yol haritası sayfasının alan değerlerini `per_page` haritasına kaydeder.
    pub(crate) fn save_page(&mut self, page: Page, cx: &App) {
        if !is_roadmap_page(page) {
            return;
        }
        let data = RoadmapPageData {
            target: self.rm_target.read(cx).value().to_string(),
            secondary: self.rm_secondary.read(cx).value().to_string(),
            opt1: self.rm_opt1.read(cx).value().to_string(),
            opt2: self.rm_opt2.read(cx).value().to_string(),
            password: self.rm_password.read(cx).value().to_string(),
            body: self.rm_body.read(cx).value().to_string(),
            flag: self.rm_flag,
            fake_kind: self.rm_fake_kind,
            snippet_lang: self.rm_snippet_lang,
        };
        self.per_page.insert(page, data);
    }

    /// Hedef yol haritası sayfasının kayıtlı değerlerini (yoksa boş varsayılanları) UI alanlarına yükler.
    pub(crate) fn load_page(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<MedCliApp>,
    ) {
        if !is_roadmap_page(page) {
            return;
        }
        let data = self.per_page.get(&page).cloned().unwrap_or_default();
        self.rm_target
            .update(cx, |s, cx| s.set_value(data.target, window, cx));
        self.rm_secondary
            .update(cx, |s, cx| s.set_value(data.secondary, window, cx));
        self.rm_opt1
            .update(cx, |s, cx| s.set_value(data.opt1, window, cx));
        self.rm_opt2
            .update(cx, |s, cx| s.set_value(data.opt2, window, cx));
        self.rm_password
            .update(cx, |s, cx| s.set_value(data.password, window, cx));
        self.rm_body
            .update(cx, |s, cx| s.set_value(data.body, window, cx));
        self.rm_flag = data.flag;
        self.rm_fake_kind = data.fake_kind;
        self.rm_snippet_lang = data.snippet_lang;
    }
}

impl MedCliApp {
    /// Arka plan Tokio görevini iptal bayrağıyla çalıştırır.
    pub(crate) fn run_async_task<Fut>(
        &mut self,
        running_label: impl Into<SharedString>,
        ok_label: &'static str,
        err_label: &'static str,
        fut: Fut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        Fut: std::future::Future<Output = anyhow::Result<String>> + Send + 'static,
    {
        let target_page = self.active_page;
        let running_s: SharedString = running_label.into();
        self.cancel_flag
            .store(false, std::sync::atomic::Ordering::SeqCst);
        self.is_running = true;
        self.last_status = Some((false, running_s));
        cx.notify();

        let runtime = self.runtime.clone();
        let cancel = self.cancel_flag.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { runtime.block_on(fut) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                    this.is_running = false;
                    this.last_status = Some((true, crate::locales::tr("cancelled").into()));
                    cx.notify();
                    return;
                }
                match result {
                    Ok(text) => {
                        this.set_output_for_page(target_page, false, ok_label, text, window, cx)
                    }
                    Err(err) => this.set_output_for_page(
                        target_page,
                        true,
                        err_label,
                        err.to_string(),
                        window,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_roadmap_page(&self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        match page {
            Page::Traceroute => self.form_traceroute(cx),
            Page::Scan => self.form_scan(cx),
            Page::Speedtest => self.form_speedtest(cx),
            Page::MailCheck => self.form_mail_check(cx),
            Page::Proxy => self.form_proxy(cx),
            Page::Graphql => self.form_graphql(cx),
            Page::Sync => self.form_sync(cx),
            Page::Encrypt => self.form_encrypt(cx),
            Page::Image => self.form_image(cx),
            Page::Pdf => self.form_pdf(cx),
            Page::Tree => self.form_tree(cx),
            Page::Replace => self.form_replace(cx),
            Page::Csv => self.form_csv(cx),
            Page::Bits => self.form_bits(cx),
            Page::Fake => self.form_fake(cx),
            Page::Snippet => self.form_snippet(cx),
            Page::Git => self.form_git(cx),
            Page::EnvDiff => self.form_env_diff(cx),
            Page::Docker => self.form_docker(cx),
            Page::Pipe => self.form_pipe(cx),
            Page::LocalRag => self.form_local_rag(cx),
            _ => div().into_any_element(),
        }
    }

    fn rm_col(&self, children: Vec<AnyElement>) -> AnyElement {
        let mut d = div().flex().flex_col().gap_3();
        for c in children {
            d = d.child(c);
        }
        d.into_any_element()
    }

    fn rm_flag_switch(
        &self,
        id: &'static str,
        label_key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Switch::new(id)
            .checked(self.roadmap.as_deref().is_some_and(|r| r.rm_flag))
            .label(crate::locales::tr(label_key))
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                if let Some(rm) = this.roadmap.as_deref_mut() {
                    rm.rm_flag = *checked;
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn form_traceroute(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("target_host_ip_2"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("max_hops"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let btn = Button::new("rm-trace-btn")
            .primary()
            .small()
            .label(crate::locales::tr("run_traceroute"))
            .on_click(cx.listener(|this, _, window, cx| {
                let target = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let target = if target.is_empty() {
                    "1.1.1.1".to_string()
                } else {
                    target
                };
                let hops = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .parse::<u32>()
                    .unwrap_or(20);
                this.run_blocking_task(
                    "Traceroute çalışıyor...",
                    "Tamamlandı",
                    "Hata",
                    move || {
                        Ok(format_traceroute_report(&run_traceroute(
                            &target, hops, 1500,
                        )?))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_scan(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("cidr_range_2"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("ports_e_g_22_80_443_2"),
            Input::new(&_rm.rm_secondary).small(),
            cx,
        );
        let btn = Button::new("rm-scan-btn")
            .primary()
            .small()
            .label(crate::locales::tr("scan_network"))
            .on_click(cx.listener(|this, _, window, cx| {
                let cidr = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let cidr = if cidr.is_empty() {
                    "127.0.0.1/32".to_string()
                } else {
                    cidr
                };
                let ports = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_secondary.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let ports = if ports.is_empty() {
                    "80,443,22".to_string()
                } else {
                    ports
                };
                this.run_async_task(
                    "CIDR taranıyor...",
                    "Tarama Tamamlandı",
                    "Tarama Hatası",
                    async move {
                        Ok(format_scan_report(
                            &run_cidr_scan(&cidr, &ports, 400, 64, 256).await?,
                        ))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_speedtest(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("download_url_empty_cloudflare_2"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("upload_url_optional_2"),
            Input::new(&_rm.rm_secondary).small(),
            cx,
        );
        let btn = Button::new("rm-speed-btn")
            .primary()
            .small()
            .label(crate::locales::tr("run_speed_test"))
            .on_click(cx.listener(|this, _, window, cx| {
                let dl = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let dl = if dl.is_empty() {
                    "https://speed.cloudflare.com/__down?bytes=5000000".to_string()
                } else {
                    dl
                };
                let ul = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_secondary.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                this.run_async_task(
                    "Hız ölçülüyor...",
                    "Ölçüm Tamamlandı",
                    "Hız Testi Hatası",
                    async move {
                        let ul_opt = if ul.is_empty() {
                            None
                        } else {
                            Some(ul.as_str())
                        };
                        Ok(format_speedtest_report(
                            &run_speedtest(&dl, ul_opt, 1024 * 1024).await?,
                        ))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_mail_check(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("domain"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("dkim_selector_optional_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let btn = Button::new("rm-mail-btn")
            .primary()
            .small()
            .label(crate::locales::tr("check_mail_dns"))
            .on_click(cx.listener(|this, _, window, cx| {
                let domain = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let sel = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                this.run_blocking_task(
                    "DNS kontrol ediliyor...",
                    "Kontrol Tamamlandı",
                    "DNS Hatası",
                    move || {
                        let s = if sel.is_empty() {
                            None
                        } else {
                            Some(sel.as_str())
                        };
                        Ok(format_mail_check_report(&run_mail_check(&domain, s, None)?))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_proxy(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("upstream_url"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("local_port_default_8888_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let running = self
            .roadmap
            .as_deref()
            .is_some_and(|r| r.rm_proxy_stop.is_some());
        let row = div()
            .flex()
            .gap_2()
            .when(!running, |d| {
                d.child(
                    Button::new("rm-proxy-start")
                        .primary()
                        .small()
                        .label(crate::locales::tr("start_proxy_10_reqs"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let upstream = this
                                .roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim()
                                .to_string();
                            let port = this
                                .roadmap
                                .as_deref()
                                .map(|r| r.rm_opt1.read(cx).value())
                                .unwrap_or_default()
                                .trim()
                                .parse::<u16>()
                                .unwrap_or(8888);
                            let (tx, rx) = tokio::sync::watch::channel(false);
                            if let Some(rm) = this.roadmap.as_deref_mut() {
                                rm.rm_proxy_stop = Some(tx);
                            }
                            let rt = this.runtime.clone();
                            let target_page = this.active_page;
                            this.is_running = true;
                            this.last_status =
                                Some((false, format!("Proxy dinliyor: 127.0.0.1:{}", port).into()));
                            cx.notify();
                            cx.spawn_in(window, async move |this, cx| {
                                let res = cx
                                    .background_executor()
                                    .spawn(async move {
                                        rt.block_on(async move {
                                            let logs = run_http_proxy(
                                                "127.0.0.1",
                                                port,
                                                &upstream,
                                                10,
                                                rx,
                                                |_| {},
                                            )
                                            .await?;
                                            Ok::<_, anyhow::Error>(zez::format_vector_pretty(
                                                &logs,
                                            )?)
                                        })
                                    })
                                    .await;
                                let _ = this.update_in(cx, |this, window, cx| {
                                    if let Some(rm) = this.roadmap.as_deref_mut() {
                                        rm.rm_proxy_stop = None;
                                    }
                                    match res {
                                        Ok(t) => this.set_output_for_page(
                                            target_page,
                                            false,
                                            "Proxy Durduruldu",
                                            t,
                                            window,
                                            cx,
                                        ),
                                        Err(e) => this.set_output_for_page(
                                            target_page,
                                            true,
                                            "Proxy Hatası",
                                            e.to_string(),
                                            window,
                                            cx,
                                        ),
                                    }
                                });
                            })
                            .detach();
                        })),
                )
            })
            .when(running, |d| {
                d.child(
                    Button::new("rm-proxy-stop")
                        .danger()
                        .small()
                        .label(crate::locales::tr("stop"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(tx) = this
                                .roadmap
                                .as_deref_mut()
                                .and_then(|rm| rm.rm_proxy_stop.take())
                            {
                                let _ = tx.send(true);
                            }
                            cx.notify();
                        })),
                )
            });
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            row.into_any_element(),
        ])
    }

    fn form_graphql(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("graphql_endpoint"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("query_2"),
            Textarea::new(&_rm.rm_body).h(px(140.)),
            cx,
        );
        let f3 = self.form_field(
            crate::locales::tr("variables_json_optional"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let sw = self.rm_flag_switch("rm-gql-intro", "schema_introspection", cx);
        let btn = Button::new("rm-gql-btn")
            .primary()
            .small()
            .label(crate::locales::tr("send"))
            .on_click(cx.listener(|this, _, window, cx| {
                let ep = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let q = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_body.read(cx).value())
                    .unwrap_or_default()
                    .to_string();
                let vars = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let intro = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                this.run_async_task(
                    "GraphQL sorgusu gönderiliyor...",
                    "Yanıt Alındı",
                    "GraphQL Hatası",
                    async move {
                        let v = if vars.is_empty() {
                            None
                        } else {
                            Some(vars.as_str())
                        };
                        let r = run_graphql(&ep, &q, v, &[], intro).await?;
                        Ok(format!(
                            "HTTP {} ({} ms)\n{}",
                            r.status,
                            r.elapsed_ms,
                            zez::format_vector_pretty(&r.body)?
                        ))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            f3.into_any_element(),
            sw,
            btn.into_any_element(),
        ])
    }

    fn form_sync(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-sync-src",
            crate::locales::tr("source_folder"),
            &_rm.rm_target,
            true,
            cx,
        );
        let f2 = self.path_field(
            "rm-sync-dst",
            crate::locales::tr("destination_folder"),
            &_rm.rm_secondary,
            true,
            cx,
        );
        let sw = self.rm_flag_switch("rm-sync-del", "delete_extra_files_in_destination", cx);
        let row = div()
            .flex()
            .gap_2()
            .child(
                Button::new("rm-sync-dry")
                    .outline()
                    .small()
                    .label(crate::locales::tr("preview_dry_run_2"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let s = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let d = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let del = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                        this.run_blocking_task(
                            "Karşılaştırılıyor...",
                            "Önizleme Hazır",
                            "Sync Hatası",
                            move || Ok(format_sync_report(&run_sync(&s, &d, del, false)?)),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-sync-apply")
                    .primary()
                    .small()
                    .label(crate::locales::tr("apply_apply"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let s = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let d = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let del = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                        this.run_blocking_task(
                            "Senkronize ediliyor...",
                            "Sync Tamamlandı",
                            "Sync Hatası",
                            move || Ok(format_sync_report(&run_sync(&s, &d, del, true)?)),
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            sw,
            row.into_any_element(),
        ])
    }

    fn form_encrypt(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-enc-in",
            crate::locales::tr("input_file_2"),
            &_rm.rm_target,
            false,
            cx,
        );
        let f2 = self.path_field(
            "rm-enc-out",
            crate::locales::tr("output_file_2"),
            &_rm.rm_secondary,
            false,
            cx,
        );
        let f3 = self.form_field(
            crate::locales::tr("password"),
            Input::new(&_rm.rm_password).small().mask_toggle(),
            cx,
        );
        let row = div()
            .flex()
            .gap_2()
            .child(
                Button::new("rm-enc-btn")
                    .primary()
                    .small()
                    .label(crate::locales::tr("encrypt"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let inp = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let out = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let pw = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_password.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        this.run_blocking_task(
                            "Şifreleniyor...",
                            "Şifrelendi",
                            "Hata",
                            move || {
                                let b = run_encrypt_file(&inp, &out, &pw)?;
                                Ok(format!("✓ Şifrelendi: {} ({} bayt)", out.display(), b))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-dec-btn")
                    .outline()
                    .small()
                    .label(crate::locales::tr("decrypt"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let inp = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let out = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let pw = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_password.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        this.run_blocking_task(
                            "Çözülüyor...",
                            "Çözüldü",
                            "Hata",
                            move || {
                                let b = run_decrypt_file(&inp, &out, &pw)?;
                                Ok(format!("✓ Çözüldü: {} ({} bayt)", out.display(), b))
                            },
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            f3.into_any_element(),
            row.into_any_element(),
        ])
    }

    fn form_image(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-img-in",
            crate::locales::tr("image_file_2"),
            &_rm.rm_target,
            false,
            cx,
        );
        let f2 = self.path_field(
            "rm-img-out",
            crate::locales::tr("output_file_3"),
            &_rm.rm_secondary,
            false,
            cx,
        );
        let f3 = self.form_field(
            crate::locales::tr("width_optional_px_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let f4 = self.form_field(
            crate::locales::tr("height_optional_px_2"),
            Input::new(&_rm.rm_opt2).small(),
            cx,
        );
        let row = div()
            .flex()
            .gap_2()
            .child(
                Button::new("rm-img-info")
                    .outline()
                    .small()
                    .label(crate::locales::tr("info_and_exif"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let p = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_blocking_task(
                            "Okunuyor...",
                            "Tamamlandı",
                            "Hata",
                            move || Ok(format_image_info(&run_image_info(&p)?)),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-img-conv")
                    .primary()
                    .small()
                    .label(crate::locales::tr("convert_strip_exif"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let inp = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let out = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let w = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .parse::<u32>()
                            .ok();
                        let h = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .parse::<u32>()
                            .ok();
                        this.run_blocking_task(
                            "İşleniyor...",
                            "Kaydedildi",
                            "Hata",
                            move || run_image_transform(&inp, &out, w, h),
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            f3.into_any_element(),
            f4.into_any_element(),
            row.into_any_element(),
        ])
    }

    fn form_pdf(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-pdf-in",
            crate::locales::tr("pdf_file_comma_separated_for_merge"),
            &_rm.rm_target,
            false,
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("output_file_dir"),
            Input::new(&_rm.rm_secondary).small(),
            cx,
        );
        let row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("rm-pdf-info")
                    .outline()
                    .small()
                    .label(crate::locales::tr("info"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let p = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_blocking_task(
                            "PDF okunuyor...",
                            "Tamamlandı",
                            "PDF Hatası",
                            move || {
                                let i = run_pdf_info(&p)?;
                                Ok(format!(
                                    "PDF: {} | Sayfa: {} | Sürüm: {} | Boyut: {} B",
                                    i.path, i.pages, i.version, i.size_bytes
                                ))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-pdf-txt")
                    .primary()
                    .small()
                    .label(crate::locales::tr("extract_text"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let p = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_blocking_task(
                            "Metin çıkarılıyor...",
                            "Tamamlandı",
                            "PDF Hatası",
                            move || run_pdf_extract_text(&p),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-pdf-split")
                    .outline()
                    .small()
                    .label(crate::locales::tr("split_pages"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let p = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let out = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_blocking_task(
                            "Bölünüyor...",
                            "Tamamlandı",
                            "PDF Hatası",
                            move || {
                                let w = run_pdf_split(&p, &out)?;
                                Ok(format!(
                                    "✓ {} sayfa oluşturuldu -> {}",
                                    w.len(),
                                    out.display()
                                ))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-pdf-merge")
                    .outline()
                    .small()
                    .label(crate::locales::tr("merge"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let inputs: Vec<PathBuf> = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_target.read(cx).value())
                            .unwrap_or_default()
                            .split(',')
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty())
                            .map(PathBuf::from)
                            .collect();
                        let out = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_secondary.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_blocking_task(
                            "Birleştiriliyor...",
                            "Birleştirildi",
                            "PDF Hatası",
                            move || run_pdf_merge(&inputs, &out),
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            row.into_any_element(),
        ])
    }

    fn form_tree(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-tree-dir",
            crate::locales::tr("folder_2"),
            &_rm.rm_target,
            true,
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("max_depth_optional"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let sw = self.rm_flag_switch("rm-tree-hidden", "show_hidden_files", cx);
        let btn = Button::new("rm-tree-btn")
            .primary()
            .small()
            .label(crate::locales::tr("show_tree"))
            .on_click(cx.listener(|this, _, window, cx| {
                let raw = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let p = PathBuf::from(if raw.is_empty() { "." } else { &raw });
                let depth = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .parse::<usize>()
                    .ok();
                let hidden = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                this.run_blocking_task(
                    "Taranıyor...",
                    "Tamamlandı",
                    "Hata",
                    move || Ok(format_tree_report(&run_tree(&p, depth, hidden, true)?)),
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            sw,
            btn.into_any_element(),
        ])
    }

    fn form_replace(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-rep-dir",
            crate::locales::tr("folder_2"),
            &_rm.rm_target,
            true,
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("regex_pattern_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let f3 = self.form_field(
            crate::locales::tr("replacement_2"),
            Input::new(&_rm.rm_opt2).small(),
            cx,
        );
        let f4 = self.form_field(
            crate::locales::tr("extensions_e_g_rs_md"),
            Input::new(&_rm.rm_secondary).small(),
            cx,
        );
        let row = div()
            .flex()
            .gap_2()
            .child(
                Button::new("rm-rep-dry")
                    .outline()
                    .small()
                    .label(crate::locales::tr("preview_2"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let root = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let pat = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        let rep = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        let ext = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_secondary.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        this.run_blocking_task(
                            "Önizleme hesaplanıyor...",
                            "Önizleme Hazır",
                            "Hata",
                            move || {
                                let e = if ext.is_empty() {
                                    None
                                } else {
                                    Some(ext.as_str())
                                };
                                Ok(format_bulk_replace_report(&run_bulk_replace(
                                    &root, &pat, &rep, e, false, false,
                                )?))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-rep-apply")
                    .danger()
                    .small()
                    .label(crate::locales::tr("apply_apply"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let root = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        let pat = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        let rep = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        let ext = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_secondary.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        this.run_blocking_task(
                            "Değiştiriliyor...",
                            "Uygulandı",
                            "Hata",
                            move || {
                                let e = if ext.is_empty() {
                                    None
                                } else {
                                    Some(ext.as_str())
                                };
                                Ok(format_bulk_replace_report(&run_bulk_replace(
                                    &root, &pat, &rep, e, true, false,
                                )?))
                            },
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            f3.into_any_element(),
            f4.into_any_element(),
            row.into_any_element(),
        ])
    }

    fn form_csv(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("csv_text"),
            Textarea::new(&_rm.rm_body).h(px(140.)),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("filter_optional"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let sw = self.rm_flag_switch("rm-csv-json", "output_as_json", cx);
        let btn = Button::new("rm-csv-btn")
            .primary()
            .small()
            .label(crate::locales::tr("parse_csv"))
            .on_click(cx.listener(|this, _, window, cx| {
                let raw = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_body.read(cx).value())
                    .unwrap_or_default()
                    .to_string();
                let filter = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let as_json = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                this.run_blocking_task(
                    "CSV işleniyor...",
                    "Tamamlandı",
                    "CSV Hatası",
                    move || {
                        let f = if filter.is_empty() {
                            None
                        } else {
                            Some(filter.as_str())
                        };
                        let rep = run_csv_parse(&raw, ',', f, 200)?;
                        if as_json {
                            Ok(zez::format_vector_pretty(&csv_to_json(&rep))?)
                        } else {
                            Ok(format_csv_table(&rep))
                        }
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            sw,
            btn.into_any_element(),
        ])
    }

    fn form_bits(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("value_2"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("operation_optional"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let f3 = self.form_field(
            crate::locales::tr("operand"),
            Input::new(&_rm.rm_opt2).small(),
            cx,
        );
        let btn = Button::new("rm-bits-btn")
            .primary()
            .small()
            .label(crate::locales::tr("calculate"))
            .on_click(cx.listener(|this, _, window, cx| {
                let v = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let op = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let op2 = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt2.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                this.run_blocking_task(
                    "Hesaplanıyor...",
                    "Tamamlandı",
                    "Hata",
                    move || {
                        let o1 = if op.is_empty() {
                            None
                        } else {
                            Some(op.as_str())
                        };
                        let o2 = if op2.is_empty() {
                            None
                        } else {
                            Some(op2.as_str())
                        };
                        Ok(format_bits_report(&run_bits(&v, o1, o2)?))
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            f3.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_fake(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let kinds = [
            (FakeKind::Person, "Kişi"),
            (FakeKind::Email, "E-posta"),
            (FakeKind::Phone, "Telefon"),
            (FakeKind::Address, "Adres"),
            (FakeKind::Company, "Şirket"),
            (FakeKind::Iban, "IBAN"),
            (FakeKind::Uuid, "UUID"),
            (FakeKind::Lorem, "Lorem"),
        ];
        let mut picker = div().flex().flex_wrap().gap_1();
        for (k, lbl) in kinds {
            let active = self
                .roadmap
                .as_deref()
                .map(|r| r.rm_fake_kind)
                .unwrap_or(FakeKind::Person)
                == k;
            let btn = Button::new(SharedString::from(format!("rm-fk-{}", lbl)))
                .small()
                .when(active, |b| b.primary())
                .when(!active, |b| b.outline())
                .label(lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(rm) = this.roadmap.as_deref_mut() {
                        rm.rm_fake_kind = k;
                    }
                    cx.notify();
                }));
            picker = picker.child(btn);
        }
        let cnt = self.form_field(
            crate::locales::tr("count_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let run = Button::new("rm-fake-btn")
            .primary()
            .small()
            .label(crate::locales::tr("generate"))
            .on_click(cx.listener(|this, _, window, cx| {
                let kind = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_fake_kind)
                    .unwrap_or(FakeKind::Person);
                let n = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .parse::<usize>()
                    .unwrap_or(5);
                this.run_blocking_task(
                    "Üretiliyor...",
                    "Üretildi",
                    "Hata",
                    move || Ok(run_fake(kind, n)?.join("\n")),
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            picker.into_any_element(),
            cnt.into_any_element(),
            run.into_any_element(),
        ])
    }

    fn form_snippet(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let langs = [
            (SnippetLang::Rust, "Rust"),
            (SnippetLang::Python, "Python"),
            (SnippetLang::Js, "JS"),
            (SnippetLang::Go, "Go"),
        ];
        let mut row = div().flex().gap_1();
        for (l, lbl) in langs {
            let active = self
                .roadmap
                .as_deref()
                .map(|r| r.rm_snippet_lang)
                .unwrap_or(SnippetLang::Rust)
                == l;
            row = row.child(
                Button::new(SharedString::from(format!("rm-sn-{}", lbl)))
                    .small()
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.outline())
                    .label(lbl)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(rm) = this.roadmap.as_deref_mut() {
                            rm.rm_snippet_lang = l;
                        }
                        cx.notify();
                    })),
            );
        }
        let f1 = self.form_field(
            crate::locales::tr("curl_command_2"),
            Textarea::new(&_rm.rm_body).h(px(120.)),
            cx,
        );
        let run = Button::new("rm-snip-btn")
            .primary()
            .small()
            .label(crate::locales::tr("convert_to_code"))
            .on_click(cx.listener(|this, _, window, cx| {
                let cmd = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_body.read(cx).value())
                    .unwrap_or_default()
                    .to_string();
                let lang = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_snippet_lang)
                    .unwrap_or(SnippetLang::Rust);
                this.run_blocking_task(
                    "Dönüştürülüyor...",
                    "Hazır",
                    "Hata",
                    move || run_http_snippet(&cmd, lang),
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            row.into_any_element(),
            f1.into_any_element(),
            run.into_any_element(),
        ])
    }

    fn form_git(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-git-dir",
            crate::locales::tr("git_repository"),
            &_rm.rm_target,
            true,
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("large_file_threshold_kb_2"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let btn = Button::new("rm-git-btn")
            .primary()
            .small()
            .label(crate::locales::tr("analyze_repo"))
            .on_click(cx.listener(|this, _, window, cx| {
                let raw = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let p = PathBuf::from(if raw.is_empty() { "." } else { &raw });
                let kb = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_opt1.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .parse::<u64>()
                    .unwrap_or(512);
                this.run_blocking_task(
                    "Git taranıyor...",
                    "Tamamlandı",
                    "Git Hatası",
                    move || Ok(format_git_stats(&run_git_stats(&p, 15, kb)?)),
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_env_diff(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.path_field(
            "rm-env-l",
            crate::locales::tr("left_env_file_2"),
            &_rm.rm_target,
            false,
            cx,
        );
        let f2 = self.path_field(
            "rm-env-r",
            crate::locales::tr("right_env_file_2"),
            &_rm.rm_secondary,
            false,
            cx,
        );
        let sw = self.rm_flag_switch("rm-env-mask", "mask_values", cx);
        let btn = Button::new("rm-env-btn")
            .primary()
            .small()
            .label(crate::locales::tr("diff_env_files"))
            .on_click(cx.listener(|this, _, window, cx| {
                let l = PathBuf::from(
                    this.roadmap
                        .as_deref()
                        .map(|r| r.rm_target.read(cx).value())
                        .unwrap_or_default()
                        .trim(),
                );
                let r = PathBuf::from(
                    this.roadmap
                        .as_deref()
                        .map(|r| r.rm_secondary.read(cx).value())
                        .unwrap_or_default()
                        .trim(),
                );
                let mask = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                this.run_blocking_task(
                    "Karşılaştırılıyor...",
                    "Tamamlandı",
                    "Hata",
                    move || Ok(format_env_diff(&run_env_diff(&l, &r, mask)?)),
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            sw,
            btn.into_any_element(),
        ])
    }

    fn form_docker(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("container_name_id_for_logs_2"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let sw = self.rm_flag_switch("rm-dk-all", "show_stopped_containers_a", cx);
        let row = div()
            .flex()
            .gap_2()
            .child(
                Button::new("rm-dk-ps")
                    .primary()
                    .small()
                    .label(crate::locales::tr("list_containers"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let all = this.roadmap.as_deref().is_some_and(|r| r.rm_flag);
                        this.run_blocking_task(
                            "Docker sorgulanıyor...",
                            "Tamamlandı",
                            "Docker Hatası",
                            move || Ok(zez::format_vector_pretty(&run_docker_ps(all)?)?),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-dk-logs")
                    .outline()
                    .small()
                    .label(crate::locales::tr("last_100_logs"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let c = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_target.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        this.run_blocking_task(
                            "Loglar okunuyor...",
                            "Tamamlandı",
                            "Docker Hatası",
                            move || run_docker_logs(&c, 100),
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![f1.into_any_element(), sw, row.into_any_element()])
    }

    fn form_pipe(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f1 = self.form_field(
            crate::locales::tr("steps_pipe_separated"),
            Input::new(&_rm.rm_target).small(),
            cx,
        );
        let f2 = self.form_field(
            crate::locales::tr("initial_input_2"),
            Textarea::new(&_rm.rm_body).h(px(150.)),
            cx,
        );
        let btn = Button::new("rm-pipe-btn")
            .primary()
            .small()
            .label(crate::locales::tr("run_pipeline"))
            .on_click(cx.listener(|this, _, window, cx| {
                let steps: Vec<String> = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_target.read(cx).value())
                    .unwrap_or_default()
                    .split('|')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let input = this
                    .roadmap
                    .as_deref()
                    .map(|r| r.rm_body.read(cx).value())
                    .unwrap_or_default()
                    .to_string();
                this.run_async_task(
                    "İş akışı çalışıyor...",
                    "Zincir Tamamlandı",
                    "Zincir Hatası",
                    async move {
                        let rep = run_pipeline(&input, &steps).await?;
                        Ok(rep.output)
                    },
                    window,
                    cx,
                );
            }));
        self.rm_col(vec![
            f1.into_any_element(),
            f2.into_any_element(),
            btn.into_any_element(),
        ])
    }

    fn form_local_rag(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_rm) = self.roadmap.as_deref() else {
            return div().into_any_element();
        };
        let f_db = self.form_field(
            crate::locales::tr("sqlite_db_path"),
            Input::new(&_rm.rm_opt1).small(),
            cx,
        );
        let f_col = self.form_field(
            crate::locales::tr("collection"),
            Input::new(&_rm.rm_opt2).small(),
            cx,
        );
        let f_file = self.path_field(
            "rm-lrag-file",
            crate::locales::tr("file_or_folder_to_ingest"),
            &_rm.rm_target,
            false,
            cx,
        );
        let f_q = self.form_field(
            crate::locales::tr("question"),
            Textarea::new(&_rm.rm_body).h(px(100.)),
            cx,
        );
        let row = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("rm-lrag-ing")
                    .primary()
                    .small()
                    .label(crate::locales::tr("ingest_file"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let db = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let db = PathBuf::from(if db.is_empty() {
                            "./zez_vectors.db"
                        } else {
                            &db
                        });
                        let col = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let col = if col.is_empty() {
                            "local_docs".to_string()
                        } else {
                            col
                        };
                        let file = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_async_task(
                            "Yerel DB'ye indeksleniyor...",
                            "İndekslendi",
                            "Hata",
                            async move {
                                let s =
                                    local_rag_ingest_file(&db, &col, &file, 800, 100, None, true)
                                        .await?;
                                Ok(format!(
                                    "✓ {} -> {} ({} parça)",
                                    s.source, s.collection, s.chunks_saved
                                ))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-lrag-ing-dir")
                    .outline()
                    .small()
                    .label(crate::locales::tr("ingest_folder"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let db = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let db = PathBuf::from(if db.is_empty() {
                            "./zez_vectors.db"
                        } else {
                            &db
                        });
                        let col = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let col = if col.is_empty() {
                            "local_docs".to_string()
                        } else {
                            col
                        };
                        let dir = PathBuf::from(
                            this.roadmap
                                .as_deref()
                                .map(|r| r.rm_target.read(cx).value())
                                .unwrap_or_default()
                                .trim(),
                        );
                        this.run_async_task(
                            "Klasör yerel DB'ye indeksleniyor...",
                            "Klasör İndekslendi",
                            "Hata",
                            async move {
                                let exts =
                                    "md,txt,rs,json,csv,toml,yaml,yml,py,js,ts,html,htm,pdf,docx";
                                let s = local_rag_ingest_dir(
                                    &db, &col, &dir, exts, 800, 100, None, true,
                                )
                                .await?;
                                Ok(format!(
                                    "✓ {} -> {} ({}/{} dosya, {} parça)",
                                    s.root_dir,
                                    s.collection,
                                    s.files_indexed,
                                    s.files_scanned,
                                    s.total_chunks
                                ))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-lrag-ask")
                    .primary()
                    .small()
                    .label(crate::locales::tr("hybrid_search"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let db = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let db = PathBuf::from(if db.is_empty() {
                            "./zez_vectors.db"
                        } else {
                            &db
                        });
                        let col = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let col = if col.is_empty() {
                            "local_docs".to_string()
                        } else {
                            col
                        };
                        let q = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_body.read(cx).value())
                            .unwrap_or_default()
                            .to_string();
                        this.run_async_task(
                            "BM25 hibrit arama...",
                            "Tamamlandı",
                            "Hata",
                            async move {
                                let ans = local_rag_ask::<fn(&str)>(
                                    &db,
                                    &col,
                                    &q,
                                    5,
                                    0.5,
                                    true,
                                    None,
                                    None,
                                    &[],
                                    None,
                                )
                                .await?;
                                Ok(ans.answer)
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("rm-lrag-src")
                    .outline()
                    .small()
                    .label(crate::locales::tr("list_sources"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let db = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt1.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let db = PathBuf::from(if db.is_empty() {
                            "./zez_vectors.db"
                        } else {
                            &db
                        });
                        let col = this
                            .roadmap
                            .as_deref()
                            .map(|r| r.rm_opt2.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let col = if col.is_empty() {
                            "local_docs".to_string()
                        } else {
                            col
                        };
                        this.run_blocking_task(
                            "Listeleniyor...",
                            "Tamamlandı",
                            "Hata",
                            move || {
                                let store = LocalVectorDb::open(&db)?;
                                Ok(zez::format_vector_pretty(&store.list_sources(&col)?)?)
                            },
                            window,
                            cx,
                        );
                    })),
            );
        self.rm_col(vec![
            f_db.into_any_element(),
            f_col.into_any_element(),
            f_file.into_any_element(),
            f_q.into_any_element(),
            row.into_any_element(),
        ])
    }
}
