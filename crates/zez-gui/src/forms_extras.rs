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
        let port_field = self.form_field(
            self.t("Port Numarası", "Port Number"),
            div()
                .max_w(px(160.))
                .child(Input::new(&self.pp_port).small()),
            cx,
        );
        let pid_field = self.form_field(
            self.t("Sonlandırılacak PID (opsiyonel)", "PID to Kill (optional)"),
            div()
                .max_w(px(160.))
                .child(Input::new(&self.pp_kill_pid).small()),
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
                    .label(self.t("Portu Kullananları Bul", "Find Process by Port"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this.pp_port.read(cx).value().trim().to_string();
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
                    .label(self.t("Önizleme (Kill Dry-Run)", "Preview (Kill Dry-Run)"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this.pp_kill_pid.read(cx).value().trim().to_string();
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
                    .label(self.t("Süreci Kapat (--apply)", "Kill Process (--apply)"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this.pp_kill_pid.read(cx).value().trim().to_string();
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
        let path_row = self.path_field(
            "secrets-pick-dir",
            self.t("Taranacak Dosya veya Klasör", "File or Folder to Scan"),
            &self.secrets_path,
            true,
            cx,
        );
        let max_field = self.form_field(
            self.t("Maks. Bulgu", "Max Findings"),
            div()
                .max_w(px(140.))
                .child(Input::new(&self.secrets_max).small()),
            cx,
        );
        let btn = Button::new("secrets-scan-btn")
            .cursor_pointer()
            .primary()
            .small()
            .label(self.t("Gizli Bilgileri Tara", "Scan for Secrets"))
            .on_click(cx.listener(|this, _, window, cx| {
                let raw = this.secrets_path.read(cx).value().trim().to_string();
                let root = PathBuf::from(if raw.is_empty() { "." } else { &raw });
                let max_findings = this
                    .secrets_max
                    .read(cx)
                    .value()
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
        let path_row = self.path_field(
            "tail-pick-file",
            self.t("Log Dosyası", "Log File"),
            &self.tail_file,
            false,
            cx,
        );
        let lines_field = self.form_field(
            self.t("Son Satır Sayısı", "Last N Lines"),
            div()
                .max_w(px(140.))
                .child(Input::new(&self.tail_lines).small()),
            cx,
        );
        let filter_field = self.form_field(
            self.t("Filtre / Regex (opsiyonel)", "Filter / Regex (optional)"),
            div()
                .min_w(px(180.))
                .max_w(px(280.))
                .child(Input::new(&self.tail_filter).small()),
            cx,
        );
        let ic_switch = Switch::new("tail-ignore-case")
            .checked(self.tail_ignore_case)
            .label(self.t("Büyük/küçük harf duyarsız", "Ignore case"))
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
                    .label(self.t("Logları Getir", "Read Logs"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let raw = this.tail_file.read(cx).value().trim().to_string();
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
                            .tail_lines
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<usize>()
                            .unwrap_or(100);
                        let filter_raw = this.tail_filter.read(cx).value().trim().to_string();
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
                        this.tail_filter.update(cx, |st, cx| {
                            st.set_value("ERROR|WARN", window, cx);
                        });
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
