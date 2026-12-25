//! Kod editörü VS Code tarzı GitHub Actions sol paneli.
//! Yerel `.github/workflows/*.yml|*.yaml` dosyalarını listeler, `workflow_dispatch` ile
//! tetikleme modalı sunar ve `gh` CLI kuruluysa son çalıştırmaları/logları gösterir.

use crate::editor_view::{CodeEditorView, EditorModal};
use crate::prelude::*;
use zez::{
    discover_github_workflows, fetch_github_run_log, fetch_github_workflow_runs,
    open_url_in_browser, parse_github_actions_log, rerun_github_workflow, trigger_github_workflow,
    GitHubWorkflow, LogLineKind,
};

const MAX_RENDERED_LOG_LINES: usize = 1200;

fn format_short_time(iso: &str) -> String {
    // ISO `2026-12-25T10:15:00Z` -> `12-25 10:15`
    if iso.len() >= 16 {
        format!("{} {}", &iso[5..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

impl CodeEditorView {
    /// Yerel workflow dosyalarını ve (`gh` varsa) son çalıştırmaları arka planda yeniler.
    pub(crate) fn refresh_github_actions_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            self.gh_workflows.clear();
            self.gh_runs.clear();
            self.gh_error = None;
            cx.notify();
            return;
        };
        if self.gh_loading {
            return;
        }
        self.gh_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let workflows = discover_github_workflows(&root);
            let runs_res = fetch_github_workflow_runs(&root, 15);
            (workflows, runs_res)
        });
        cx.spawn(async move |this, cx| {
            let (workflows, runs_res) = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_loading = false;
                view.gh_workflows = workflows;
                view.gh_available = runs_res.gh_available;
                view.gh_error = runs_res.error;
                view.gh_runs = runs_res.runs;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_workflow_dispatch_modal(
        &mut self,
        wf: GitHubWorkflow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let default_branch = self
            .git_status
            .as_ref()
            .map(|s| s.branch.clone())
            .filter(|b| !b.is_empty() && b != "HEAD")
            .unwrap_or_else(|| "main".to_string());
        self.gh_dispatch_branch_input.update(cx, |s, cx| {
            s.set_value(default_branch, window, cx);
            s.focus(window, cx);
        });
        self.gh_dispatch_inputs.clear();
        for inp in &wf.inputs {
            let default_val = inp.default.clone();
            let ph = if !inp.description.is_empty() {
                inp.description.clone()
            } else {
                inp.name.clone()
            };
            let entity = cx.new(|cx| {
                let mut st = InputState::new(window, cx).placeholder(ph);
                if !default_val.is_empty() {
                    st.set_value(default_val, window, cx);
                }
                st
            });
            self.gh_dispatch_inputs.push((inp.clone(), entity));
        }
        self.modal = Some(EditorModal::TriggerWorkflow { workflow: wf });
        cx.notify();
    }

    pub(crate) fn run_workflow_dispatch(&mut self, wf: GitHubWorkflow, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        let branch = self
            .gh_dispatch_branch_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let inputs: Vec<(String, String)> = self
            .gh_dispatch_inputs
            .iter()
            .map(|(meta, state)| (meta.name.clone(), state.read(cx).value().to_string()))
            .collect();
        let file_name = wf.file_name.clone();
        self.gh_busy = true;
        self.status_msg = Some((false, format!("Tetikleniyor: {}...", file_name).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let branch_opt = (!branch.is_empty()).then_some(branch.as_str());
            trigger_github_workflow(&root, &file_name, branch_opt, &inputs)
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.refresh_github_actions_async(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn rerun_gh_run(&mut self, run_id: u64, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        self.gh_busy = true;
        self.status_msg = Some((false, format!("Yeniden başlatılıyor #{}...", run_id).into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { rerun_github_workflow(&root, run_id) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.refresh_github_actions_async(cx);
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn view_gh_run_log(
        &mut self,
        run_id: u64,
        title: String,
        url: String,
        failed_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        self.gh_busy = true;
        self.status_msg = Some((false, format!("Log alınıyor #{}...", run_id).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            let raw = fetch_github_run_log(&root, run_id, failed_only)?;
            let parsed = parse_github_actions_log(&raw);
            Ok::<_, anyhow::Error>((raw, parsed))
        });
        cx.spawn_in(window, async move |this, cx| {
            let res = task.await;
            let _ = this.update_in(cx, |view, _window, cx| {
                view.gh_busy = false;
                match res {
                    Ok((raw, parsed)) => {
                        view.gh_log_raw = raw;
                        view.gh_log_lines = parsed;
                        view.gh_log_errors_only = false;
                        view.modal = Some(EditorModal::ActionsLog {
                            run_id,
                            title: format!("Actions #{}: {}", run_id, title),
                            url,
                        });
                    }
                    Err(err) => {
                        view.status_msg = Some((true, err.to_string().into()));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_actions_log_modal(
        &self,
        _run_id: u64,
        title: &str,
        url: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let warning = cx.theme().warning;
        let mono = cx.theme().mono_font_family.clone();

        let total_lines = self.gh_log_lines.len();
        let err_count = self
            .gh_log_lines
            .iter()
            .filter(|l| l.kind == LogLineKind::Error)
            .count();
        let warn_count = self
            .gh_log_lines
            .iter()
            .filter(|l| l.kind == LogLineKind::Warning)
            .count();

        let filtered: Vec<&zez::ParsedActionsLogLine> = if self.gh_log_errors_only {
            self.gh_log_lines
                .iter()
                .filter(|l| matches!(l.kind, LogLineKind::Error | LogLineKind::Warning))
                .collect()
        } else {
            self.gh_log_lines.iter().collect()
        };
        let skip = filtered.len().saturating_sub(MAX_RENDERED_LOG_LINES);
        let url_open = url.to_string();

        let log_bg = if self.dark_mode {
            hsla(220.0 / 360.0, 0.16, 0.10, 1.0)
        } else {
            hsla(220.0 / 360.0, 0.15, 0.97, 1.0)
        };
        let err_bg = hsla(0.0, 0.65, 0.45, if self.dark_mode { 0.18 } else { 0.12 });
        let warn_bg = hsla(
            38.0 / 360.0,
            0.85,
            0.48,
            if self.dark_mode { 0.16 } else { 0.12 },
        );
        let grp_bg = hsla(
            210.0 / 360.0,
            0.70,
            0.48,
            if self.dark_mode { 0.18 } else { 0.12 },
        );
        let cmd_bg = hsla(
            190.0 / 360.0,
            0.65,
            0.42,
            if self.dark_mode { 0.14 } else { 0.10 },
        );
        let ok_bg = hsla(
            135.0 / 360.0,
            0.55,
            0.36,
            if self.dark_mode { 0.16 } else { 0.10 },
        );

        let cmd_fg = hsla(
            195.0 / 360.0,
            0.78,
            if self.dark_mode { 0.68 } else { 0.28 },
            1.0,
        );

        let rows_el: AnyElement = if filtered.is_empty() {
            div()
                .p_6()
                .text_xs()
                .text_color(muted)
                .child(if self.gh_log_errors_only {
                    "Hata veya uyarı satırı bulunamadı."
                } else {
                    "Log boş."
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w_full()
                .font_family(mono)
                .text_size(px(12.))
                .when(skip > 0, |el| {
                    el.child(
                        div()
                            .px_3()
                            .py_1()
                            .bg(grp_bg)
                            .text_xs()
                            .text_color(muted)
                            .child(format!(
                                "… (toplam {} satır; performans için son {} satır gösteriliyor)",
                                filtered.len(),
                                MAX_RENDERED_LOG_LINES
                            )),
                    )
                })
                .children(filtered.into_iter().skip(skip).map(|line| {
                    let (row_bg, msg_color, is_bold) = match line.kind {
                        LogLineKind::Error => (Some(err_bg), danger, true),
                        LogLineKind::Warning => (Some(warn_bg), warning, false),
                        LogLineKind::Group => (Some(grp_bg), primary, true),
                        LogLineKind::Command => (Some(cmd_bg), cmd_fg, true),
                        LogLineKind::Notice => (Some(grp_bg), primary, false),
                        LogLineKind::Success => (Some(ok_bg), success, false),
                        LogLineKind::Muted => (None, muted, false),
                        LogLineKind::Normal => (None, fg, false),
                    };
                    let show_step = !line.step.is_empty() && line.step != "UNKNOWN STEP";
                    let msg_text = if line.message.is_empty() {
                        " ".to_string()
                    } else {
                        line.message.clone()
                    };
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .w_full()
                        .min_w_0()
                        .px_3()
                        .py_0p5()
                        .when_some(row_bg, |d, bg| d.bg(bg))
                        .when(!line.timestamp.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .w(px(62.))
                                    .text_size(px(11.))
                                    .text_color(muted)
                                    .child(line.timestamp.clone()),
                            )
                        })
                        .when(show_step, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .max_w(px(150.))
                                    .px_1()
                                    .rounded_sm()
                                    .bg(cx.theme().muted.opacity(0.45))
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .truncate()
                                    .child(line.step.clone()),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(msg_color)
                                .when(is_bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .child(msg_text),
                        )
                }))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Icon::new(IconName::Workflow)
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(primary),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(title.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("ed-gh-log-all")
                                    .cursor_pointer()
                                    .when(!self.gh_log_errors_only, |b| b.primary())
                                    .when(self.gh_log_errors_only, |b| b.outline())
                                    .xsmall()
                                    .label(format!(
                                        "{} ({})",
                                        crate::locales::tr("gh_log_filter_all"),
                                        total_lines
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.gh_log_errors_only = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-gh-log-errs")
                                    .cursor_pointer()
                                    .when(self.gh_log_errors_only, |b| b.danger())
                                    .when(!self.gh_log_errors_only, |b| b.outline())
                                    .xsmall()
                                    .label(format!(
                                        "{} ({})",
                                        crate::locales::tr("gh_log_filter_errors"),
                                        err_count + warn_count
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.gh_log_errors_only = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("ed-gh-log-copy")
                                    .cursor_pointer()
                                    .outline()
                                    .xsmall()
                                    .label(crate::locales::tr("copy"))
                                    .tooltip(crate::locales::tr("copy"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            this.gh_log_raw.clone(),
                                        ));
                                        this.status_msg = Some((
                                            false,
                                            crate::locales::tr("copied_to_clipboard").into(),
                                        ));
                                        cx.notify();
                                    })),
                            )
                            .when(!url_open.is_empty(), |row| {
                                row.child(
                                    Button::new("ed-gh-log-open-web")
                                        .cursor_pointer()
                                        .outline()
                                        .xsmall()
                                        .icon(IconName::ExternalLink)
                                        .label(crate::locales::tr("gh_log_open_github"))
                                        .tooltip(crate::locales::tr("gh_tip_open_browser"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Err(err) = open_url_in_browser(&url_open) {
                                                this.status_msg =
                                                    Some((true, err.to_string().into()));
                                                cx.notify();
                                            }
                                        })),
                                )
                            })
                            .child(
                                Button::new("ed-gh-log-close")
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .accessibility_label(crate::locales::tr("close"))
                                    .tooltip(crate::locales::tr("close"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modal = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{} satır", total_lines))
                    .when(err_count > 0, |d| {
                        d.child(
                            div()
                                .text_color(danger)
                                .child(format!("{} hata", err_count)),
                        )
                    })
                    .when(warn_count > 0, |d| {
                        d.child(
                            div()
                                .text_color(warning)
                                .child(format!("{} uyarı", warn_count)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .bg(log_bg)
                    .child(
                        div()
                            .size_full()
                            .overflow_y_scrollbar()
                            .py_1()
                            .child(rows_el),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_github_actions_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let warning = cx.theme().warning;
        let sidebar_bg = cx.theme().sidebar;
        let has_root = self.root_dir.is_some();

        let wf_section: AnyElement = if !has_root {
            div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr(
                    "select_a_project_folder_to_begin_or_click_one",
                ))
                .into_any_element()
        } else if self.gh_workflows.is_empty() {
            div()
                .px_2p5()
                .py_2()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("gh_no_workflows"))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .px_1p5()
                .py_1()
                .children(self.gh_workflows.iter().enumerate().map(|(i, wf)| {
                    let wf_open = wf.path.clone();
                    let wf_run = wf.clone();
                    let trigger_summary = if wf.triggers.is_empty() {
                        "—".to_string()
                    } else {
                        wf.triggers.join(", ")
                    };
                    let can_run = wf.supports_dispatch && !self.gh_busy;
                    let run_tip = if !wf.supports_dispatch {
                        crate::locales::tr("gh_tip_no_dispatch")
                    } else if self.gh_busy {
                        crate::locales::tr("gh_tip_busy")
                    } else {
                        crate::locales::tr("gh_tip_run_workflow")
                    };

                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w_full()
                        .px_1()
                        .py_0p5()
                        .rounded_sm()
                        .child(
                            Button::new(SharedString::from(format!("ed-gh-wf-open-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .flex_1()
                                .min_w_0()
                                .justify_start()
                                .accessibility_label(wf.name.clone())
                                .tooltip(format!(
                                    "{} ({})\n{}",
                                    wf.name, wf.file_name, trigger_summary
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .w_full()
                                        .min_w_0()
                                        .child(
                                            Icon::new(IconName::Workflow)
                                                .size(px(16.))
                                                .flex_none()
                                                .text_color(if wf.supports_dispatch {
                                                    primary
                                                } else {
                                                    muted
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(fg)
                                                .truncate()
                                                .child(wf.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(10.))
                                                .text_color(muted)
                                                .truncate()
                                                .child(wf.file_name.clone()),
                                        ),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_file_in_tab(wf_open.clone(), window, cx);
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("ed-gh-wf-run-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .disabled(!can_run)
                                .icon(IconName::Play)
                                .accessibility_label(format!(
                                    "{} {}",
                                    wf.name,
                                    crate::locales::tr("run")
                                ))
                                .tooltip(run_tip)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_workflow_dispatch_modal(wf_run.clone(), window, cx);
                                })),
                        )
                }))
                .into_any_element()
        };

        let runs_body: AnyElement = if !has_root {
            div().into_any_element()
        } else if self.gh_loading && self.gh_runs.is_empty() {
            div()
                .px_2p5()
                .py_2()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("gh_loading_runs"))
                .into_any_element()
        } else if let Some(err) = self.gh_error.as_deref() {
            div()
                .px_2p5()
                .py_2()
                .text_xs()
                .text_color(warning)
                .child(err.to_string())
                .into_any_element()
        } else if self.gh_runs.is_empty() {
            div()
                .px_2p5()
                .py_2()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr("gh_no_runs"))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .px_1p5()
                .py_1()
                .children(self.gh_runs.iter().enumerate().map(|(i, run)| {
                    let (icon, color) = match (run.status.as_str(), run.conclusion.as_deref()) {
                        ("completed", Some("success")) => (IconName::CircleCheck, success),
                        ("completed", Some("failure")) | ("completed", Some("timed_out")) => {
                            (IconName::CircleX, danger)
                        }
                        ("completed", Some("cancelled")) => (IconName::CircleX, muted),
                        ("in_progress", _) | ("queued", _) => (IconName::Clock, warning),
                        _ => (IconName::Clock, muted),
                    };
                    let failed = run.conclusion.as_deref() == Some("failure");
                    let run_id = run.id;
                    let run_title = if run.display_title.is_empty() {
                        run.workflow_name.clone()
                    } else {
                        run.display_title.clone()
                    };
                    let run_title_log = run_title.clone();
                    let run_url_log = run.url.clone();
                    let meta = format!(
                        "{} • {} • {}",
                        run.head_branch,
                        run.event,
                        format_short_time(&run.created_at)
                    );
                    let url_open = run.url.clone();

                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w_full()
                        .px_1()
                        .py_1()
                        .rounded_sm()
                        .child(Icon::new(icon).size(px(16.)).flex_none().text_color(color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(fg)
                                        .truncate()
                                        .child(run_title),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(muted)
                                        .truncate()
                                        .child(meta),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("ed-gh-run-log-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .disabled(self.gh_busy)
                                .icon(IconName::FileText)
                                .accessibility_label(crate::locales::tr("gh_tip_view_log"))
                                .tooltip(crate::locales::tr("gh_tip_view_log"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.view_gh_run_log(
                                        run_id,
                                        run_title_log.clone(),
                                        run_url_log.clone(),
                                        failed,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("ed-gh-run-rerun-{}", i)))
                                .cursor_pointer()
                                .ghost()
                                .xsmall()
                                .disabled(self.gh_busy)
                                .icon(IconName::RotateCw)
                                .accessibility_label(crate::locales::tr("gh_tip_rerun"))
                                .tooltip(crate::locales::tr("gh_tip_rerun"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.rerun_gh_run(run_id, cx);
                                })),
                        )
                        .when(!url_open.is_empty(), |row| {
                            row.child(
                                Button::new(SharedString::from(format!("ed-gh-run-web-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::ExternalLink)
                                    .accessibility_label(crate::locales::tr("gh_tip_open_browser"))
                                    .tooltip(crate::locales::tr("gh_tip_open_browser"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Err(err) = open_url_in_browser(&url_open) {
                                            this.status_msg = Some((true, err.to_string().into()));
                                            cx.notify();
                                        }
                                    })),
                            )
                        })
                }))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .border_r_1()
            .border_color(border)
            .bg(sidebar_bg)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_2p5()
                    .py_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(crate::locales::tr("github_actions")),
                    )
                    .child(
                        Button::new("ed-gh-refresh")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .disabled(!has_root || self.gh_loading)
                            .icon(IconName::RefreshCw)
                            .accessibility_label(crate::locales::tr("gh_tip_refresh"))
                            .tooltip(crate::locales::tr("gh_tip_refresh"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_github_actions_async(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .max_h(px(260.))
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_2p5()
                            .py_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(crate::locales::tr("gh_workflows")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(self.gh_workflows.len().to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .child(wf_section),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_2p5()
                            .py_1()
                            .border_b_1()
                            .border_color(border)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(muted)
                                    .child(crate::locales::tr("gh_recent_runs")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(self.gh_runs.len().to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .child(runs_body),
                    ),
            )
    }
}
