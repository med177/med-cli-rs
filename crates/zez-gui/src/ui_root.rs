//! Kök `Render` uygulaması.

use crate::prelude::*;

impl Render for MedCliApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_w = viewport.width.as_f32();
        let viewport_h = viewport.height.as_f32();
        let sidebar_collapsed = self
            .sidebar_collapsed
            .unwrap_or(viewport_w < SIDEBAR_AUTO_COLLAPSE_PX);
        let content_w = (viewport_w
            - if sidebar_collapsed {
                0.
            } else {
                SIDEBAR_WIDTH_PX
            })
        .max(0.);
        let is_compact = viewport_w < COMPACT_BREAKPOINT_PX;
        let is_split = self
            .split_layout
            .unwrap_or(content_w >= SPLIT_BREAKPOINT_PX);
        let pad = if is_compact {
            px(16.)
        } else if content_w >= WIDE_PADDING_BREAKPOINT_PX {
            px(28.)
        } else {
            px(24.)
        };

        let page = self.active_page;
        let is_fav = self.favorites.contains(&page);
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;

        let form_content = match page {
            Page::Request => self.render_request_form(cx).into_any_element(),
            Page::Ping => self.render_ping_form(cx).into_any_element(),
            Page::Port => self.render_port_form(cx).into_any_element(),
            Page::Download => self.render_download_form(cx).into_any_element(),
            Page::Dns => self.render_dns_form(cx).into_any_element(),
            Page::Tls => self.render_tls_form(cx).into_any_element(),
            Page::Headers => self.render_headers_form(cx).into_any_element(),
            Page::Ip => self.render_ip_form(cx).into_any_element(),
            Page::Subnet => self.render_subnet_form(cx).into_any_element(),
            Page::Whois => self.render_whois_form(cx).into_any_element(),
            Page::Serve => self.render_serve_form(cx).into_any_element(),
            Page::Bench => self.render_bench_form(cx).into_any_element(),
            Page::Lookup => self.render_lookup_form(cx).into_any_element(),
            Page::Mac => self.render_mac_form(cx).into_any_element(),
            Page::Probe => self.render_probe_form(cx).into_any_element(),
            Page::Ws => self.render_ws_form(cx).into_any_element(),
            Page::Crypto => self.render_crypto_form(cx).into_any_element(),
            Page::PortProc => self.render_port_proc_form(cx),
            Page::Copy => self.render_copy_form(cx).into_any_element(),
            Page::Hash => self.render_hash_form(cx).into_any_element(),
            Page::Search => self.render_search_form(cx).into_any_element(),
            Page::Du => self.render_du_form(cx).into_any_element(),
            Page::Archive => self.render_archive_form(cx).into_any_element(),
            Page::Dedup => self.render_dedup_form(cx).into_any_element(),
            Page::Rename => self.render_rename_form(cx).into_any_element(),
            Page::Watch => self.render_watch_form(cx).into_any_element(),
            Page::Sysinfo => self.render_sysinfo_form(cx).into_any_element(),
            Page::Env => self.render_env_form(cx).into_any_element(),
            Page::Eol => self.render_eol_form(cx).into_any_element(),
            Page::Loc => self.render_loc_form(cx).into_any_element(),
            Page::Split => self.render_split_form(cx).into_any_element(),
            Page::Ps => self.render_ps_form(cx).into_any_element(),
            Page::Clean => self.render_clean_form(cx).into_any_element(),
            Page::Clip => self.render_clip_form(cx).into_any_element(),
            Page::Secrets => self.render_secrets_form(cx),
            Page::Tail => self.render_tail_form(cx),
            Page::Json => self.render_json_form(cx).into_any_element(),
            Page::Encode => self.render_encode_form(cx).into_any_element(),
            Page::Jwt => self.render_jwt_form(cx).into_any_element(),
            Page::JwtSign => self.render_jwt_sign_form(cx).into_any_element(),
            Page::Gen => self.render_gen_form(cx).into_any_element(),
            Page::Time => self.render_time_form(cx).into_any_element(),
            Page::Regex => self.render_regex_form(cx).into_any_element(),
            Page::Diff => self.render_diff_form(cx).into_any_element(),
            Page::Convert => self.render_convert_form(cx).into_any_element(),
            Page::Cron => self.render_cron_form(cx).into_any_element(),
            Page::Format => self.render_format_form(cx).into_any_element(),
            Page::Qr => self.render_qr_form(cx).into_any_element(),
            Page::Mock => self.render_mock_form(cx).into_any_element(),
            Page::Jq => self.render_jq_form(cx).into_any_element(),
            Page::Sql => self.render_sql_form(cx).into_any_element(),
            Page::Curl => self.render_curl_form(cx).into_any_element(),
            Page::Escape => self.render_escape_form(cx).into_any_element(),
            Page::Text => self.render_text_form(cx).into_any_element(),
            Page::Md => self.render_md_form(cx).into_any_element(),
            Page::Chmod => self.render_chmod_form(cx).into_any_element(),
            Page::Semver => self.render_semver_form(cx).into_any_element(),
            Page::Hexdump => self.render_hexdump_form(cx).into_any_element(),
            Page::Url => self.render_url_form(cx).into_any_element(),
            Page::Cert => self.render_cert_form(cx).into_any_element(),
            Page::Unit => self.render_unit_form(cx).into_any_element(),
            Page::Gitignore => self.render_gitignore_form(cx).into_any_element(),
            Page::VectorChat => self.render_vector_chat_page(cx),
            Page::VectorIngest => self.render_vector_ingest_page(cx),
            Page::VectorManage => self.render_vector_manage_page(cx),
            Page::Plugins => self.render_plugins_form(cx),
            p => self.render_roadmap_page(p, cx),
        };

        let palette_overlay = if self.palette_open {
            Some(self.render_command_palette(viewport_h, cx))
        } else {
            None
        };

        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(self.render_header(page, is_fav, sidebar_collapsed, is_split, is_compact, cx))
            .child(self.render_tabs_bar(cx))
            .child(self.render_presets_bar(page, cx));

        let main_pane = if is_split {
            let form_initial_w = self
                .main_split_width
                .unwrap_or(content_w * 0.45)
                .clamp(340., 960.);
            let output_initial_w = (content_w - form_initial_w).max(360.);
            let app_resize = cx.entity().clone();
            let form_panel = resizable_panel()
                .size(px(form_initial_w))
                .size_range(px(340.)..px(960.))
                .child(
                    div().size_full().min_w_0().overflow_y_scrollbar().child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .w_full()
                            .p(pad)
                            .child(form_content),
                    ),
                );
            let output_panel = resizable_panel()
                .size(px(output_initial_w))
                .size_range(px(360.)..px(2400.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .min_w_0()
                        .min_h_0()
                        .p(pad)
                        .child(self.render_output_panel(true, is_compact, viewport_h, cx)),
                );

            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .min_h_0()
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .px(pad)
                        .pt(px(20.))
                        .pb(px(16.))
                        .child(header),
                )
                .child(Separator::horizontal())
                .child(
                    div().flex_1().min_h_0().w_full().child(
                        h_resizable("main-split")
                            .with_state(&self.main_split_state)
                            .on_resize(move |state, _, cx| {
                                if let Some(w) = state.read(cx).sizes().first().map(|p| p.as_f32())
                                {
                                    let clamped = w.clamp(340., 960.);
                                    app_resize.update(cx, |a, cx| {
                                        a.main_split_width = Some(clamped);
                                        a.persist_config(cx);
                                    });
                                }
                            })
                            .child(form_panel)
                            .child(output_panel),
                    ),
                )
                .into_any_element()
        } else {
            let output_section = self.render_output_panel(false, is_compact, viewport_h, cx);
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scrollbar()
                .child(
                    div().w_full().flex().justify_center().child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_5()
                            .p(pad)
                            .w_full()
                            .when(content_w >= SPLIT_BREAKPOINT_PX, |el| el.max_w(px(1160.)))
                            .child(header)
                            .child(Separator::horizontal())
                            .child(form_content)
                            .child(Separator::horizontal())
                            .child(output_section),
                    ),
                )
                .into_any_element()
        };

        div()
            .relative()
            .flex()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.palette_open = !this.palette_open;
                if this.palette_open {
                    this.palette_query.update(cx, |s, cx| {
                        s.set_value("", window, cx);
                    });
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ClosePalette, _, cx| {
                if this.palette_open {
                    this.palette_open = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ClearOutput, window, cx| {
                this.clear_output(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleHistory, _, cx| {
                this.show_history = !this.show_history;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyOutput, _, cx| {
                this.copy_output(cx);
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.handle_external_drop(paths.paths(), window, cx);
            }))
            .child(self.render_sidebar(sidebar_collapsed, cx))
            .child(main_pane)
            .children(palette_overlay)
    }
}
