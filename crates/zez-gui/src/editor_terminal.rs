//! Kod editörü altı entegre terminal paneli.
//!
//! Aktif proje dizininde (`root_dir` / seçili `cwd`) sistemdeki mevcut kabukları
//! (`PowerShell`, `PS 7`, `CMD`, `Git Bash`, `WSL`, `Bash`/`Zsh`/`sh`) çalıştırır,
//! canlı `stdout`/`stderr` akışını fareyle seçilebilir/kopyalanabilir olarak gösterir,
//! otomatik en alta kaydırır, durdurma ve harici terminal açma sunar.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use crate::editor_view::CodeEditorView;
use crate::prelude::*;
use gpui_kit::component::Disableable as _;
use zez::{
    extract_terminal_file_locations, open_external_terminal, resolve_cd_command,
    run_terminal_command_streaming, TerminalStreamEvent,
};

const MAX_TERMINAL_LINES: usize = 1500;
const TERMINAL_TRIM_SLACK: usize = 128;
const MAX_TERMINAL_BYTES: usize = 512 * 1024;
const TERMINAL_BYTE_SLACK: usize = 64 * 1024;
const MAX_TERMINAL_HISTORY: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TerminalLineKind {
    Command,
    Stdout,
    Stderr,
    Meta,
}

/// Artımlı terminal metin tamponu: her 45ms akışta tüm satırları klonlayıp `.join("\n")`
/// yapmak yerine doğrudan `String` sonuna ekler ve kırpmayı gecikmeli (hysteresis) yapar.
pub(crate) struct TerminalBuffer {
    text: String,
    line_byte_lens: VecDeque<usize>,
    pending_append: String,
    revision: u64,
    synced_revision: u64,
    has_synced: bool,
    trimmed_since_sync: bool,
    synced_end_pos: gpui_kit::component::input::Position,
    end_line: u32,
    end_col_utf16: u32,
}

impl Default for TerminalBuffer {
    fn default() -> Self {
        Self::new()
    }
}

fn advance_end_pos(end_line: &mut u32, end_col_utf16: &mut u32, added: &str) {
    for ch in added.chars() {
        if ch == '\n' {
            *end_line = end_line.saturating_add(1);
            *end_col_utf16 = 0;
        } else {
            *end_col_utf16 = end_col_utf16.saturating_add(ch.len_utf16() as u32);
        }
    }
}

impl TerminalBuffer {
    pub(crate) fn new() -> Self {
        Self {
            text: String::new(),
            line_byte_lens: VecDeque::new(),
            pending_append: String::new(),
            revision: 0,
            synced_revision: 0,
            has_synced: false,
            trimmed_since_sync: true,
            synced_end_pos: gpui_kit::component::input::Position {
                line: 0,
                character: 0,
            },
            end_line: 0,
            end_col_utf16: 0,
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    pub(crate) fn line_count(&self) -> usize {
        self.line_byte_lens.len()
    }

    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.line_byte_lens.clear();
        self.pending_append.clear();
        self.end_line = 0;
        self.end_col_utf16 = 0;
        self.trimmed_since_sync = true;
        self.revision = self.revision.wrapping_add(1);
    }

    fn recompute_end_pos(&mut self) {
        let mut line = 0u32;
        let mut col = 0u32;
        for ch in self.text.chars() {
            if ch == '\n' {
                line = line.saturating_add(1);
                col = 0;
            } else {
                col = col.saturating_add(ch.len_utf16() as u32);
            }
        }
        self.end_line = line;
        self.end_col_utf16 = col;
    }

    pub(crate) fn push(&mut self, kind: TerminalLineKind, line: &str) {
        let start = self.text.len();
        if !self.text.is_empty() {
            self.text.push('\n');
            if !self.trimmed_since_sync {
                self.pending_append.push('\n');
            }
        }
        if kind == TerminalLineKind::Stderr {
            self.text.push_str("[ERR] ");
            if !self.trimmed_since_sync {
                self.pending_append.push_str("[ERR] ");
            }
        }
        self.text.push_str(line);
        if !self.trimmed_since_sync {
            self.pending_append.push_str(line);
        }
        let added_len = {
            let added = &self.text[start..];
            advance_end_pos(&mut self.end_line, &mut self.end_col_utf16, added);
            added.len()
        };
        self.line_byte_lens.push_back(added_len);
        self.revision = self.revision.wrapping_add(1);

        let too_many_lines = self.line_byte_lens.len() > MAX_TERMINAL_LINES + TERMINAL_TRIM_SLACK;
        let too_many_bytes = self.text.len() > MAX_TERMINAL_BYTES + TERMINAL_BYTE_SLACK;
        if too_many_lines || too_many_bytes {
            let mut drop_bytes = 0usize;
            while (self.line_byte_lens.len() > MAX_TERMINAL_LINES
                || self.text.len().saturating_sub(drop_bytes) > MAX_TERMINAL_BYTES)
                && self.line_byte_lens.len() > 1
            {
                drop_bytes += self.line_byte_lens.pop_front().unwrap_or(0);
            }
            // Yeni ilk satırın başındaki '\n' ayırıcısını temizle.
            if self.text.as_bytes().get(drop_bytes) == Some(&b'\n') {
                drop_bytes += 1;
                if let Some(front) = self.line_byte_lens.front_mut() {
                    *front = front.saturating_sub(1);
                }
            }
            let safe_drop = drop_bytes.min(self.text.len());
            self.text.drain(0..safe_drop);
            self.pending_append.clear();
            self.trimmed_since_sync = true;
            self.recompute_end_pos();
        }
    }

    /// Son senkronizasyondan beri değişim varsa `(full_resync, text_or_chunk, prev_end_pos, next_end_pos)` döner.
    fn take_sync(
        &mut self,
    ) -> Option<(
        bool,
        String,
        gpui_kit::component::input::Position,
        gpui_kit::component::input::Position,
    )> {
        if self.has_synced && self.synced_revision == self.revision {
            return None;
        }
        let next_end = gpui_kit::component::input::Position {
            line: self.end_line,
            character: self.end_col_utf16,
        };
        let prev_end = self.synced_end_pos;
        let need_full = !self.has_synced || self.trimmed_since_sync;
        let payload = if need_full {
            self.trimmed_since_sync = false;
            self.pending_append.clear();
            self.text.clone()
        } else {
            std::mem::take(&mut self.pending_append)
        };
        self.has_synced = true;
        self.synced_revision = self.revision;
        self.synced_end_pos = next_end;
        Some((need_full, payload, prev_end, next_end))
    }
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

    pub(crate) fn push_terminal_line(&mut self, kind: TerminalLineKind, text: impl AsRef<str>) {
        self.terminal_output.push(kind, text.as_ref());
    }

    /// Salt okunur seçilebilir terminal metnini yalnızca yeni veri geldiğinde günceller:
    /// kırpma olmadıysa `insert()` ile yalnızca son eklenen parçayı aktarır.
    pub(crate) fn sync_terminal_output_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((full_resync, payload, prev_end, next_end)) = self.terminal_output.take_sync()
        else {
            return;
        };
        let line_count = self.terminal_output.line_count();
        let input_focused = self
            .terminal_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let output_state = self.terminal_output_state.clone();
        let input_state = self.terminal_input.clone();

        output_state.update(cx, |s, cx| {
            if full_resync {
                s.set_value(payload, window, cx);
                if line_count > 0 {
                    s.set_cursor_position(
                        gpui_kit::component::input::Position {
                            line: next_end.line,
                            character: 0,
                        },
                        window,
                        cx,
                    );
                }
            } else if !payload.is_empty() {
                s.set_cursor_position(prev_end, window, cx);
                s.insert(payload, window, cx);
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
        self.emit_config_changed(cx);
        cx.notify();
    }

    pub(crate) fn stop_terminal_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_running {
            self.terminal_cancel.store(true, Ordering::SeqCst);
            self.push_terminal_line(TerminalLineKind::Meta, crate::locales::tr("stop_requested"));
            self.sync_terminal_output_view(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn copy_terminal_output(&mut self, cx: &mut Context<Self>) {
        let text = self.terminal_output.as_str();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.status_msg = Some((false, crate::locales::tr("terminal_output_copied").into()));
        cx.notify();
    }

    pub(crate) fn clear_terminal_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_output.clear();
        self.terminal_error_links.clear();
        self.terminal_last_result = None;
        self.sync_terminal_output_view(window, cx);
        cx.notify();
    }

    fn record_terminal_error_links(&mut self, line: &str, cwd: &std::path::Path) {
        let locs = extract_terminal_file_locations(line, cwd, self.root_dir.as_deref());
        for loc in locs {
            self.terminal_error_links
                .retain(|existing| !(existing.path == loc.path && existing.line == loc.line));
            self.terminal_error_links.push(loc);
        }
        if self.terminal_error_links.len() > 12 {
            let drain = self.terminal_error_links.len() - 12;
            self.terminal_error_links.drain(0..drain);
        }
    }

    pub(crate) fn navigate_terminal_history(
        &mut self,
        older: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal_history.is_empty() {
            return;
        }
        let next_idx = match (older, self.terminal_history_idx) {
            (true, None) => {
                self.terminal_history_draft = self.terminal_input.read(cx).value().to_string();
                Some(0)
            }
            (true, Some(i)) => Some((i + 1).min(self.terminal_history.len() - 1)),
            (false, None) => return,
            (false, Some(0)) => None,
            (false, Some(i)) => Some(i - 1),
        };
        self.terminal_history_idx = next_idx;
        let text = match next_idx {
            Some(i) => self.terminal_history[i].clone(),
            None => self.terminal_history_draft.clone(),
        };
        self.terminal_input.update(cx, |s, cx| {
            s.set_value(text, window, cx);
        });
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
                        crate::locales::tr("external_terminal_opened"),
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
                crate::locales::tr("a_command_is_already_running_click_stop_to"),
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
        self.terminal_history_idx = None;
        self.terminal_history_draft.clear();
        self.terminal_error_links.clear();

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
                            crate::locales::tr("directory_changed"),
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
                                view.record_terminal_error_links(&line, &cwd);
                                view.push_terminal_line(TerminalLineKind::Stdout, line);
                            }
                            TerminalStreamEvent::Stderr(line) => {
                                view.record_terminal_error_links(&line, &cwd);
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
                                        crate::locales::tr("cancelled"),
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
                            crate::locales::tr("command_ended_unexpectedly"),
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
                    this.emit_config_changed(cx);
                    cx.notify();
                }))
        });

        let status_badge = self.terminal_last_result.as_ref().map(|(is_err, text)| {
            div()
                .text_xs()
                .text_color(if *is_err { danger } else { muted })
                .child(text.clone())
        });

        let error_links_row =
            if self.terminal_error_links.is_empty() {
                None
            } else {
                Some(
                    div()
                        .flex_none()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(crate::locales::tr("error_locations")),
                        )
                        .children(self.terminal_error_links.iter().enumerate().map(
                            |(idx, loc)| {
                                let path = loc.path.clone();
                                let line = loc.line;
                                let col = loc.col;
                                let label = format!("↗ {}", loc.display);
                                Button::new(SharedString::from(format!("ed-term-loc-{}", idx)))
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_file_at_location(
                                            path.clone(),
                                            line,
                                            col,
                                            window,
                                            cx,
                                        );
                                    }))
                            },
                        )),
                )
            };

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
                            .child(crate::locales::tr("recent")),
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
                                    .child(crate::locales::tr("terminal")),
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
                                    .label(crate::locales::tr("copy"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.copy_terminal_output(cx);
                                    })),
                            )
                            .child(
                                Button::new("ed-term-external")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(crate::locales::tr("open_external"))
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
                                        .label(crate::locales::tr("stop"))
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
                                    .label(crate::locales::tr("clear"))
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
                                        this.emit_config_changed(cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(history_row)
            .children(error_links_row)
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
                            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                                match ev.keystroke.key.as_str() {
                                    "up" => this.navigate_terminal_history(true, window, cx),
                                    "down" => this.navigate_terminal_history(false, window, cx),
                                    _ => {}
                                }
                            }))
                            .child(Input::new(&self.terminal_input).small()),
                    )
                    .child(
                        Button::new("ed-term-run")
                            .cursor_pointer()
                            .primary()
                            .xsmall()
                            .disabled(self.terminal_running)
                            .label(if self.terminal_running {
                                crate::locales::tr("running")
                            } else {
                                crate::locales::tr("run")
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_terminal_input(window, cx);
                            })),
                    ),
            )
    }
}
