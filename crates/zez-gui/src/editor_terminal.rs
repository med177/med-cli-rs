//! Kod editörü altı entegre terminal paneli.
//!
//! Aktif proje dizininde (`root_dir` / seçili `cwd`) sistemdeki mevcut kabukları
//! (`PowerShell`, `PS 7`, `CMD`, `Git Bash`, `WSL`, `Bash`/`Zsh`/`sh`) çalıştırır,
//! canlı `stdout`/`stderr` akışını fareyle seçilebilir/kopyalanabilir olarak gösterir,
//! otomatik en alta kaydırır, durdurma ve harici terminal açma sunar.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use crate::editor_view::CodeEditorView;
use crate::prelude::*;
use gpui_kit::component::Disableable as _;
use zez::{
    open_external_terminal, resolve_cd_command, run_terminal_command_streaming, TerminalStreamEvent,
};

const MAX_TERMINAL_LINES: usize = 1500;
const MAX_TERMINAL_HISTORY: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TerminalLineKind {
    Command,
    Stdout,
    Stderr,
    Meta,
}

#[derive(Clone)]
pub(crate) struct TerminalLine {
    pub(crate) kind: TerminalLineKind,
    pub(crate) text: String,
}

impl CodeEditorView {
    pub(crate) fn effective_terminal_cwd(&self) -> PathBuf {
        if let Some(cwd) = &self.terminal_cwd {
            if cwd.is_dir() {
                return cwd.clone();
            }
        }
        if let Some(root) = &self.root_dir {
            if root.is_dir() {
                return root.clone();
            }
        }
        if let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i)) {
            if let Some(parent) = tab.path.parent() {
                if parent.is_dir() {
                    return parent.to_path_buf();
                }
            }
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub(crate) fn push_terminal_line(&mut self, kind: TerminalLineKind, text: impl Into<String>) {
        self.terminal_output.push(TerminalLine {
            kind,
            text: text.into(),
        });
        if self.terminal_output.len() > MAX_TERMINAL_LINES {
            let drain = self.terminal_output.len() - MAX_TERMINAL_LINES;
            self.terminal_output.drain(0..drain);
        }
    }

    fn terminal_output_plain_text(&self) -> String {
        self.terminal_output
            .iter()
            .map(|line| match line.kind {
                TerminalLineKind::Stderr => format!("[ERR] {}", line.text),
                _ => line.text.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Salt okunur seçilebilir terminal metnini günceller ve en alta kaydırır
    /// (odak komut girişindeyse odağı geri verir).
    pub(crate) fn sync_terminal_output_view(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.terminal_output_plain_text();
        let line_count = self.terminal_output.len();
        let input_focused = self
            .terminal_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let output_state = self.terminal_output_state.clone();
        let input_state = self.terminal_input.clone();

        output_state.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            if line_count > 0 {
                let end_pos = gpui_kit::component::input::Position {
                    line: line_count.saturating_sub(1) as u32,
                    character: 0,
                };
                s.set_cursor_position(end_pos, window, cx);
            }
        });

        if input_focused {
            input_state.update(cx, |s, cx| {
                s.focus(window, cx);
            });
        }
    }

    fn terminal_output_plain_text(&self) -> String {
        self.terminal_output
            .iter()
            .map(|line| match line.kind {
                TerminalLineKind::Stderr => format!("[ERR] {}", line.text),
                _ => line.text.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Salt okunur seçilebilir terminal metnini günceller ve en alta kaydırır
    /// (odak komut girişindeyse odağı geri verir).
    pub(crate) fn sync_terminal_output_view(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self.terminal_output_plain_text();
        let line_count = self.terminal_output.len();
        let input_focused = self.terminal_input.read(cx).focus_handle(cx).is_focused(window);
        let output_state = self.terminal_output_state.clone();
        let input_state = self.terminal_input.clone();

        output_state.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            if line_count > 0 {
                let end_pos = gpui_kit::component::input::Position {
                    line: line_count.saturating_sub(1) as u32,
                    character: 0,
                };
                s.set_cursor_position(end_pos, window, cx);
            }
        });

        if input_focused {
            input_state.update(cx, |s, cx| {
                s.focus(window, cx);
            });
        }
    }

    pub(crate) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_open = !self.terminal_open;
        if self.terminal_open {
            if self.terminal_cwd.is_none() {
                self.terminal_cwd = Some(self.effective_terminal_cwd());
            }
            self.sync_terminal_output_view(window, cx);
            self.terminal_input.update(cx, |s, cx| {
                s.focus(window, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn stop_terminal_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_running {
            self.terminal_cancel.store(true, Ordering::SeqCst);
            self.push_terminal_line(
                TerminalLineKind::Meta,
                self.t("Durdurma istendi...", "Stop requested..."),
            );
            self.sync_terminal_output_view(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn copy_terminal_output(&mut self, cx: &mut Context<Self>) {
        let text = self.terminal_output_plain_text();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status_msg = Some((
            false,
            self.t("Terminal çıktısı kopyalandı", "Terminal output copied")
                .into(),
        ));
        cx.notify();
    }

    pub(crate) fn clear_terminal_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_output.clear();
        self.terminal_last_result = None;
        self.sync_terminal_output_view(window, cx);
        cx.notify();
    }

    pub(crate) fn launch_external_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shell) = self
            .terminal_shells
            .get(self.terminal_selected_shell)
            .cloned()
        else {
            return;
        };
        let cwd = self.effective_terminal_cwd();
        match open_external_terminal(&shell, &cwd) {
            Ok(()) => {
                self.push_terminal_line(
                    TerminalLineKind::Meta,
                    format!(
                        "{}: {} ({})",
                        self.t("Harici terminal açıldı", "External terminal opened"),
                        shell.label,
                        cwd.display()
                    ),
                );
            }
            Err(err) => {
                self.push_terminal_line(TerminalLineKind::Stderr, err.to_string());
            }
        }
        self.sync_terminal_output_view(window, cx);
        cx.notify();
    }

    pub(crate) fn run_terminal_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.terminal_input.read(cx).value().to_string();
        let command = raw.trim().to_string();
        if command.is_empty() {
            return;
        }
        self.terminal_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
        });
        self.run_terminal_command(command, window, cx);
    }

    pub(crate) fn run_terminal_command(
        &mut self,
        command: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal_running {
            self.push_terminal_line(
                TerminalLineKind::Meta,
                self.t(
                    "Önceki komut hala çalışıyor. Durdurmak için 'Durdur' düğmesini kullanın.",
                    "A command is already running. Click 'Stop' to cancel it.",
                ),
            );
            self.sync_terminal_output_view(window, cx);
            cx.notify();
            return;
        }

        let Some(shell) = self
            .terminal_shells
            .get(self.terminal_selected_shell)
            .cloned()
        else {
            return;
        };
        let cwd = self.effective_terminal_cwd();
        self.terminal_cwd = Some(cwd.clone());

        self.terminal_history.retain(|h| h != &command);
        self.terminal_history.insert(0, command.clone());
        self.terminal_history.truncate(MAX_TERMINAL_HISTORY);

        self.push_terminal_line(
            TerminalLineKind::Command,
            format!("[{}] {} ❯ {}", shell.label, cwd.display(), command),
        );

        // Tek başına `cd` komutunu doğrudan ele al ve çalışma dizinini kalıcı güncelle.
        if let Some(cd_res) = resolve_cd_command(&cwd, &command) {
            match cd_res {
                Ok(new_cwd) => {
                    self.terminal_cwd = Some(new_cwd.clone());
                    self.push_terminal_line(
                        TerminalLineKind::Meta,
                        format!(
                            "{}: {}",
                            self.t("Dizin değiştirildi", "Directory changed"),
                            new_cwd.display()
                        ),
                    );
                    self.terminal_last_result = Some((false, "cd ok".to_string()));
                }
                Err(err) => {
                    self.push_terminal_line(TerminalLineKind::Stderr, err.to_string());
                    self.terminal_last_result = Some((true, "cd err".to_string()));
                }
            }
            self.sync_terminal_output_view(window, cx);
            cx.notify();
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.terminal_cancel = cancel.clone();
        self.terminal_running = true;
        self.terminal_last_result = None;
        self.sync_terminal_output_view(window, cx);
        cx.notify();

        let (tx, rx) = mpsc::channel::<TerminalStreamEvent>();
        let cmd_thread = command.clone();
        let cwd_thread = cwd.clone();
        std::thread::spawn(move || {
            let tx_err = tx.clone();
            let res = run_terminal_command_streaming(
                &shell,
                &cwd_thread,
                &cmd_thread,
                cancel,
                move |ev| {
                    let _ = tx.send(ev);
                },
            );
            if let Err(err) = res {
                let _ = tx_err.send(TerminalStreamEvent::Stderr(err.to_string()));
                let _ = tx_err.send(TerminalStreamEvent::Finished {
                    exit_code: Some(-1),
                    elapsed_ms: 0,
                    cancelled: false,
                });
            }
        });

        cx.spawn_in(window, async move |this, cx| {
            let mut finished = false;
            while !finished {
                cx.background_executor()
                    .timer(Duration::from_millis(45))
                    .await;

                let mut batch = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(ev) => {
                            if matches!(ev, TerminalStreamEvent::Finished { .. }) {
                                finished = true;
                            }
                            batch.push(ev);
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            break;
                        }
                    }
                }

                if batch.is_empty() && !finished {
                    continue;
                }

                let updated = this.update_in(cx, |view, window, cx| {
                    for ev in batch {
                        match ev {
                            TerminalStreamEvent::Stdout(line) => {
                                view.push_terminal_line(TerminalLineKind::Stdout, line);
                            }
                            TerminalStreamEvent::Stderr(line) => {
                                view.push_terminal_line(TerminalLineKind::Stderr, line);
                            }
                            TerminalStreamEvent::Finished {
                                exit_code,
                                elapsed_ms,
                                cancelled,
                            } => {
                                view.terminal_running = false;
                                if cancelled {
                                    let msg = format!(
                                        "{} ({} ms)",
                                        view.t("İptal edildi", "Cancelled"),
                                        elapsed_ms
                                    );
                                    view.push_terminal_line(TerminalLineKind::Meta, msg.clone());
                                    view.terminal_last_result = Some((true, msg));
                                } else {
                                    let code = exit_code.unwrap_or(-1);
                                    let is_err = code != 0;
                                    let badge = if is_err {
                                        format!("✗ exit {} • {} ms", code, elapsed_ms)
                                    } else {
                                        format!("✓ exit 0 • {} ms", elapsed_ms)
                                    };
                                    view.push_terminal_line(TerminalLineKind::Meta, badge.clone());
                                    view.terminal_last_result = Some((is_err, badge));
                                }
                            }
                        }
                    }
                    if finished && view.terminal_running {
                        view.terminal_running = false;
                        view.push_terminal_line(
                            TerminalLineKind::Stderr,
                            view.t(
                                "Komut beklenmedik şekilde sonlandı.",
                                "Command ended unexpectedly.",
                            ),
                        );
                    }
                    view.sync_terminal_output_view(window, cx);
                    cx.notify();
                });

                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub(crate) fn render_terminal_panel(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let primary = cx.theme().primary;
        let cwd_label = self.effective_terminal_cwd().display().to_string();

        let shell_buttons = self.terminal_shells.iter().enumerate().map(|(idx, shell)| {
            let active = idx == self.terminal_selected_shell;
            Button::new(SharedString::from(format!("ed-term-shell-{}", idx)))
                .cursor_pointer()
                .when(active, |b| b.primary())
                .when(!active, |b| b.ghost())
                .xsmall()
                .label(shell.label.clone())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.terminal_selected_shell = idx;
                    cx.notify();
                }))
        });

        let status_badge = self.terminal_last_result.as_ref().map(|(is_err, text)| {
            div()
                .text_xs()
                .text_color(if *is_err { danger } else { muted })
                .child(text.clone())
        });

        let history_row = if self.terminal_history.is_empty() {
            None
        } else {
            Some(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(border)
                    .overflow_hidden()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(self.t("Son:", "Recent:")),
                    )
                    .children(self.terminal_history.iter().take(5).enumerate().map(
                        |(idx, cmd_str)| {
                            let rerun = cmd_str.clone();
                            let short: String = if cmd_str.chars().count() > 28 {
                                format!("{}…", cmd_str.chars().take(27).collect::<String>())
                            } else {
                                cmd_str.clone()
                            };
                            Button::new(SharedString::from(format!("ed-term-hist-{}", idx)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .label(short)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let val = rerun.clone();
                                    this.terminal_input.update(cx, |s, cx| {
                                        s.set_value(val, window, cx);
                                        s.focus(window, cx);
                                    });
                                    cx.notify();
                                }))
                        },
                    )),
            )
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .border_t_1()
            .border_color(border)
            .bg(cx.theme().sidebar)
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2p5()
                    .py_1()
                    .border_b_1()
                    .border_color(border)
                    .bg(cx.theme().title_bar)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .pr_1()
                                    .child(self.t("TERMINAL", "TERMINAL")),
                            )
                            .children(shell_buttons)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .pl_2()
                                    .truncate()
                                    .max_w(px(340.))
                                    .child(cwd_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .children(status_badge)
                            .child(
                                Button::new("ed-term-copy")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(self.t("Kopyala", "Copy"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.copy_terminal_output(cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-term-external")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(self.t("Dışarıda Aç", "Open External"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.launch_external_terminal(window, cx);
                                    })),
                            )
                            .when(self.terminal_running, |el| {
                                el.child(
                                    Button::new("ed-term-stop")
                                        .cursor_pointer()
                                        .danger()
                                        .xsmall()
                                        .label(self.t("Durdur", "Stop"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.stop_terminal_command(window, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("ed-term-clear")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label(self.t("Temizle", "Clear"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_terminal_output(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-term-close")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.terminal_open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(history_row)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .bg(cx.theme().background)
                    .child(
                        Textarea::new(&self.terminal_output_state)
                            .readonly(true)
                            .bordered(false)
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_xs()
                            .h(relative(1.0)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(primary)
                            .child("❯"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.terminal_input).small()),
                    )
                    .child(
                        Button::new("ed-term-run")
                            .cursor_pointer()
                            .primary()
                            .xsmall()
                            .disabled(self.terminal_running)
                            .label(if self.terminal_running {
                                self.t("Çalışıyor...", "Running...")
                            } else {
                                self.t("Çalıştır", "Run")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_terminal_input(window, cx);
                            })),
                    ),
            )
    }
}
