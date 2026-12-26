use std::path::PathBuf;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        input::Input,
        switch::Switch,
        Sizable as _,
    },
    *,
};
use zez::{
    format_port_proc_report, format_secrets_report, run_kill_pid, run_port_proc_find,
    run_secrets_scan, run_tail_snapshot, TailOptions,
};

use crate::MedCliApp;

impl MedCliApp {
    #[inline(never)]
    pub(crate) fn render_port_proc_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_net_forms) = self.net_forms.as_deref() else {
            return div().into_any_element();
        };
        let port_field = self.form_field(
            crate::locales::tr("port_number_2"),
            div()
                .max_w(px(160.))
                .child(Input::new(&_net_forms.pp_port).small()),
            cx,
        );
        let pid_field = self.form_field(
            crate::locales::tr("pid_to_kill_optional"),
            div()
                .max_w(px(160.))
                .child(Input::new(&_net_forms.pp_kill_pid).small()),
            cx,
        );
        let row = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_3()
            .child(port_field)
            .child(pid_field);

        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("pp-find-btn")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .label(crate::locales::tr("find_process_by_port"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this
                            .net_forms
                            .as_deref()
                            .map(|f| f.pp_port.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let Ok(port) = raw.parse::<u16>() else {
                            this.set_output(
                                true,
                                "Geçersiz Port",
                                "Lütfen 1-65535 arası geçerli bir port numarası girin.",
                                window,
                                cx,
                            );
                            return;
                        };
                        this.run_blocking_task(
                            format!("Port {} taranıyor...", port),
                            "Port Tarama Tamamlandı",
                            "Port Tarama Hatası",
                            move || {
                                let entries = run_port_proc_find(port)?;
                                Ok(format_port_proc_report(port, &entries))
                            },
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("pp-kill-dry-btn")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label(crate::locales::tr("preview_kill_dry_run"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this
                            .net_forms
                            .as_deref()
                            .map(|f| f.pp_kill_pid.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let Ok(pid) = raw.parse::<u32>() else {
                            this.set_output(
                                true,
                                "Geçersiz PID",
                                "Lütfen geçerli bir PID numarası girin.",
                                window,
                                cx,
                            );
                            return;
                        };
                        this.run_blocking_task(
                            format!("PID {} kontrol ediliyor...", pid),
                            "Önizleme Hazır",
                            "PID Hatası",
                            move || run_kill_pid(pid, false),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("pp-kill-apply-btn")
                    .cursor_pointer()
                    .danger()
                    .small()
                    .label(crate::locales::tr("kill_process_apply"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this
                            .net_forms
                            .as_deref()
                            .map(|f| f.pp_kill_pid.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let Ok(pid) = raw.parse::<u32>() else {
                            this.set_output(
                                true,
                                "Geçersiz PID",
                                "Lütfen geçerli bir PID numarası girin.",
                                window,
                                cx,
                            );
                            return;
                        };
                        this.run_blocking_task(
                            format!("PID {} kapatılıyor...", pid),
                            "Süreç Kapatıldı",
                            "Kapatma Hatası",
                            move || run_kill_pid(pid, true),
                            window,
                            cx,
                        );
                    })),
            );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(row)
            .child(buttons)
            .into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_secrets_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(_files_forms) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        let path_row = self.path_field(
            "secrets-pick-dir",
            crate::locales::tr("file_or_folder_to_scan_2"),
            &_files_forms.secrets_path,
            true,
            cx,
        );
        let max_field = self.form_field(
            crate::locales::tr("max_findings"),
            div()
                .max_w(px(140.))
                .child(Input::new(&_files_forms.secrets_max).small()),
            cx,
        );
        let btn = Button::new("secrets-scan-btn")
            .cursor_pointer()
            .primary()
            .small()
            .label(crate::locales::tr("scan_for_secrets"))
            .on_click(cx.listener(|this, _, window, cx| {
                let raw = this
                    .files_forms
                    .as_deref()
                    .map(|f| f.secrets_path.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let root = PathBuf::from(if raw.is_empty() { "." } else { &raw });
                let max_findings = this
                    .files_forms
                    .as_deref()
                    .map(|f| f.secrets_max.read(cx).value())
                    .unwrap_or_default()
                    .trim()
                    .parse::<usize>()
                    .unwrap_or(100);
                this.run_blocking_task(
                    "Gizli bilgiler taranıyor...",
                    "Tarama Tamamlandı",
                    "Tarama Hatası",
                    move || {
                        let report = run_secrets_scan(&root, max_findings)?;
                        Ok(format_secrets_report(&report))
                    },
                    window,
                    cx,
                );
            }));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(path_row)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(max_field)
                    .child(btn),
            )
            .into_any_element()
    }

    #[inline(never)]
    pub(crate) fn render_tail_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(ff) = self.files_forms.as_deref() else {
            return div().into_any_element();
        };
        let path_row = self.path_field(
            "tail-pick-file",
            crate::locales::tr("log_file_2"),
            &ff.tail_file,
            false,
            cx,
        );
        let lines_field = self.form_field(
            crate::locales::tr("last_n_lines"),
            div()
                .max_w(px(140.))
                .child(Input::new(&ff.tail_lines).small()),
            cx,
        );
        let filter_field = self.form_field(
            crate::locales::tr("filter_regex_optional"),
            div()
                .min_w(px(180.))
                .max_w(px(280.))
                .child(Input::new(&ff.tail_filter).small()),
            cx,
        );
        let ic_switch = Switch::new("tail-ignore-case")
            .checked(self.tail_ignore_case)
            .label(crate::locales::tr("ignore_case"))
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                this.tail_ignore_case = *checked;
                cx.notify();
            }));

        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("tail-read-btn")
                    .cursor_pointer()
                    .primary()
                    .small()
                    .label(crate::locales::tr("read_logs"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this
                            .files_forms
                            .as_deref()
                            .map(|f| f.tail_file.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        if raw.is_empty() {
                            this.set_output(
                                true,
                                "Eksik Dosya",
                                "Lütfen bir log dosyası seçin.",
                                window,
                                cx,
                            );
                            return;
                        }
                        let lines = this
                            .files_forms
                            .as_deref()
                            .map(|f| f.tail_lines.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .parse::<usize>()
                            .unwrap_or(100);
                        let filter_raw = this
                            .files_forms
                            .as_deref()
                            .map(|f| f.tail_filter.read(cx).value())
                            .unwrap_or_default()
                            .trim()
                            .to_string();
                        let opts = TailOptions {
                            path: PathBuf::from(raw),
                            lines,
                            filter: (!filter_raw.is_empty()).then_some(filter_raw),
                            ignore_case: this.tail_ignore_case,
                        };
                        this.run_blocking_task(
                            "Log okunuyor...",
                            "Log Okundu",
                            "Log Hatası",
                            move || run_tail_snapshot(&opts),
                            window,
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("tail-preset-err")
                    .cursor_pointer()
                    .outline()
                    .small()
                    .label("ERROR | WARN")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(ent) =
                            this.files_forms.as_deref().map(|f| f.tail_filter.clone())
                        {
                            ent.update(cx, |st, cx| {
                                st.set_value("ERROR|WARN", window, cx);
                            });
                        }
                        cx.notify();
                    })),
            )
            .child(ic_switch);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(path_row)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_3()
                    .child(lines_field)
                    .child(filter_field),
            )
            .child(buttons)
            .into_any_element()
    }
}
