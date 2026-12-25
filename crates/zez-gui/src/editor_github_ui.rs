//! Kod editörü VS Code tarzı GitHub Actions sol paneli.
//! - `Current Branch`: Aktif git dalındaki çalıştırmalar (`Workflow #N → job → step` ağacı)
//! - `Workflows`: Yerel `.github/workflows/*.yml|*.yaml` dosyaları, manuel tetikleme ve çalıştırma ağacı
//! - `Settings`: `Environments`, `Secrets` ve `Variables` yönetimi (`gh` CLI üzerinden)

use crate::editor_view::{CodeEditorView, EditorModal};
use crate::prelude::*;
use zez::{
    cancel_github_workflow_run, create_github_environment, delete_github_environment,
    delete_github_secret, delete_github_variable, discover_github_workflows,
    fetch_github_environments, fetch_github_run_jobs, fetch_github_run_log, fetch_github_secrets,
    fetch_github_variables, fetch_github_workflow_runs, format_gh_duration, open_url_in_browser,
    parse_github_actions_log, rerun_github_job, rerun_github_workflow, set_github_secret,
    set_github_variable, trigger_github_workflow, GitHubWorkflow, GitHubWorkflowJob,
    GitHubWorkflowRun, LogLineKind,
};

const MAX_RENDERED_LOG_LINES: usize = 1200;

/// Settings altındaki yönetilebilir kaynak türleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionsSettingKind {
    Environment,
    Secret,
    Variable,
}

impl ActionsSettingKind {
    fn title_key(self) -> &'static str {
        match self {
            Self::Environment => "gh_env_title",
            Self::Secret => "gh_secret_title",
            Self::Variable => "gh_variable_title",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Environment => IconName::Server,
            Self::Secret => IconName::Lock,
            Self::Variable => IconName::Variable,
        }
    }
}

fn format_short_time(iso: &str) -> String {
    // ISO `2026-12-25T10:15:00Z` -> `12-25 10:15`
    if iso.len() >= 16 {
        format!("{} {}", &iso[5..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

fn run_display_label(run: &GitHubWorkflowRun) -> String {
    let wf = if !run.workflow_name.trim().is_empty() {
        run.workflow_name.trim()
    } else if !run.display_title.trim().is_empty() {
        run.display_title.trim()
    } else {
        "Workflow"
    };
    if run.number > 0 {
        format!("{} #{}", wf, run.number)
    } else {
        format!("{} #{}", wf, run.id)
    }
}

fn is_run_active(status: &str) -> bool {
    matches!(
        status,
        "in_progress" | "queued" | "waiting" | "pending" | "requested"
    )
}

fn gh_status_icon_and_color(
    status: &str,
    conclusion: Option<&str>,
    success: Hsla,
    danger: Hsla,
    warning: Hsla,
    muted: Hsla,
) -> (IconName, Hsla) {
    match (status, conclusion) {
        ("completed", Some("success")) => (IconName::CircleCheck, success),
        ("completed", Some("failure"))
        | ("completed", Some("timed_out"))
        | ("completed", Some("action_required")) => (IconName::CircleX, danger),
        ("completed", Some("cancelled")) => (IconName::Ban, muted),
        ("completed", Some("skipped")) => (IconName::CircleMinus, muted),
        ("in_progress", _) | ("queued", _) | ("waiting", _) | ("pending", _) => {
            (IconName::CircleDot, warning)
        }
        _ => (IconName::Clock, muted),
    }
}

fn workflow_matches_run(wf: &GitHubWorkflow, run: &GitHubWorkflowRun) -> bool {
    let rn = run.workflow_name.trim().to_ascii_lowercase();
    if rn.is_empty() {
        return false;
    }
    if rn == wf.name.trim().to_ascii_lowercase() {
        return true;
    }
    let stem = std::path::Path::new(&wf.file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    !stem.is_empty() && rn == stem
}

fn render_accordion_header(
    id: &'static str,
    title: &'static str,
    is_open: bool,
    badge: Option<String>,
    border: Hsla,
    muted: Hsla,
    fg: Hsla,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    trailing: Option<AnyElement>,
) -> AnyElement {
    let show_top_border = matches!(id, "ed-gh-sec-wf" | "ed-gh-sec-set");
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap_1()
        .w_full()
        .px_1p5()
        .py_1()
        .when(show_top_border, |d| d.border_t_1())
        .border_b_1()
        .border_color(border)
        .child(
            Button::new(id)
                .cursor_pointer()
                .ghost()
                .xsmall()
                .flex_1()
                .min_w_0()
                .justify_start()
                .accessibility_label(title)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .w_full()
                        .min_w_0()
                        .child(
                            Icon::new(if is_open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .size(px(14.))
                            .flex_none()
                            .text_color(muted),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .truncate()
                                .child(title),
                        )
                        .when_some(badge, |d, b| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .child(b),
                            )
                        }),
                )
                .on_click(move |_, window, cx| on_toggle(window, cx)),
        )
        .when_some(trailing, |d, el| d.child(el))
        .into_any_element()
}

impl CodeEditorView {
    /// Yerel workflow dosyalarını ve (`gh` varsa) son çalıştırmaları arka planda yeniler.
    /// Açık (genişletilmiş) çalıştırmaların iş detaylarını ve daha önce yüklenmiş Settings
    /// listelerini de tazeler.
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

        let expanded_ids: Vec<u64> = self.gh_expanded_runs.iter().copied().collect();
        let reload_envs = self.gh_envs_loaded || self.gh_set_envs_open;
        let reload_secrets = self.gh_secrets_loaded || self.gh_set_secrets_open;
        let reload_vars = self.gh_vars_loaded || self.gh_set_vars_open;

        let task = cx.background_executor().spawn(async move {
            let workflows = discover_github_workflows(&root);
            let runs_res = fetch_github_workflow_runs(&root, 30);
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
                for run_id in expanded_ids {
                    view.fetch_gh_run_jobs_async(run_id, true, cx);
                }
                if view.gh_available {
                    if reload_envs {
                        view.fetch_gh_environments_async(cx);
                    }
                    if reload_secrets {
                        view.fetch_gh_secrets_async(cx);
                    }
                    if reload_vars {
                        view.fetch_gh_variables_async(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_gh_run_expanded(&mut self, run_id: u64, cx: &mut Context<Self>) {
        if self.gh_expanded_runs.contains(&run_id) {
            self.gh_expanded_runs.remove(&run_id);
        } else {
            self.gh_expanded_runs.insert(run_id);
            let is_active = self
                .gh_runs
                .iter()
                .find(|r| r.id == run_id)
                .map(|r| is_run_active(&r.status))
                .unwrap_or(false);
            self.fetch_gh_run_jobs_async(run_id, is_active, cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_gh_job_expanded(&mut self, job_id: u64, cx: &mut Context<Self>) {
        if !self.gh_expanded_jobs.remove(&job_id) {
            self.gh_expanded_jobs.insert(job_id);
        }
        cx.notify();
    }

    pub(crate) fn toggle_gh_workflow_expanded(&mut self, key: String, cx: &mut Context<Self>) {
        if !self.gh_expanded_workflows.remove(&key) {
            self.gh_expanded_workflows.insert(key);
        }
        cx.notify();
    }

    pub(crate) fn fetch_gh_run_jobs_async(
        &mut self,
        run_id: u64,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if !force && self.gh_run_jobs.contains_key(&run_id) {
            return;
        }
        if !self.gh_run_jobs_loading.insert(run_id) {
            return;
        }
        self.gh_run_jobs_errors.remove(&run_id);
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { fetch_github_run_jobs(&root, run_id) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_run_jobs_loading.remove(&run_id);
                match res {
                    Ok(jobs) => {
                        view.gh_run_jobs_errors.remove(&run_id);
                        view.gh_run_jobs.insert(run_id, jobs);
                    }
                    Err(err) => {
                        view.gh_run_jobs_errors.insert(run_id, err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn fetch_gh_environments_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_envs_loading {
            return;
        }
        self.gh_envs_loading = true;
        self.gh_envs_error = None;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { fetch_github_environments(&root) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_envs_loading = false;
                view.gh_envs_loaded = true;
                match res {
                    Ok(items) => {
                        view.gh_environments = items;
                        view.gh_envs_error = None;
                    }
                    Err(err) => view.gh_envs_error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn fetch_gh_secrets_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_secrets_loading {
            return;
        }
        self.gh_secrets_loading = true;
        self.gh_secrets_error = None;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { fetch_github_secrets(&root) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_secrets_loading = false;
                view.gh_secrets_loaded = true;
                match res {
                    Ok(items) => {
                        view.gh_secrets = items;
                        view.gh_secrets_error = None;
                    }
                    Err(err) => view.gh_secrets_error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn fetch_gh_variables_async(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_vars_loading {
            return;
        }
        self.gh_vars_loading = true;
        self.gh_vars_error = None;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { fetch_github_variables(&root) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_vars_loading = false;
                view.gh_vars_loaded = true;
                match res {
                    Ok(items) => {
                        view.gh_variables = items;
                        view.gh_vars_error = None;
                    }
                    Err(err) => view.gh_vars_error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_gh_setting_edit_modal(
        &mut self,
        kind: ActionsSettingKind,
        existing_name: Option<String>,
        existing_value: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editing_existing = existing_name.is_some();
        let name_val = existing_name.unwrap_or_default();
        let val_init = if kind == ActionsSettingKind::Secret {
            String::new()
        } else {
            existing_value.unwrap_or_default()
        };
        let is_secret = kind == ActionsSettingKind::Secret;
        self.gh_setting_name_input.update(cx, |s, cx| {
            s.set_value(name_val, window, cx);
            if !editing_existing {
                s.focus(window, cx);
            }
        });
        self.gh_setting_value_input.update(cx, |s, cx| {
            s.set_masked(is_secret, window, cx);
            s.set_value(val_init, window, cx);
            if editing_existing {
                s.focus(window, cx);
            }
        });
        self.modal = Some(EditorModal::ActionsSettingEdit {
            kind,
            editing_existing,
        });
        cx.notify();
    }

    fn clear_gh_setting_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.gh_setting_name_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
        });
        self.gh_setting_value_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_masked(false, window, cx);
        });
    }

    pub(crate) fn submit_gh_setting_edit(
        &mut self,
        kind: ActionsSettingKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        let name = self
            .gh_setting_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let value = self.gh_setting_value_input.read(cx).value().to_string();
        self.clear_gh_setting_inputs(window, cx);
        self.modal = None;
        self.gh_busy = true;
        self.status_msg = Some((false, format!("Kaydediliyor: {}...", name).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            match kind {
                ActionsSettingKind::Environment => create_github_environment(&root, &name),
                ActionsSettingKind::Secret => set_github_secret(&root, &name, &value),
                ActionsSettingKind::Variable => set_github_variable(&root, &name, &value),
            }
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        match kind {
                            ActionsSettingKind::Environment => view.fetch_gh_environments_async(cx),
                            ActionsSettingKind::Secret => view.fetch_gh_secrets_async(cx),
                            ActionsSettingKind::Variable => view.fetch_gh_variables_async(cx),
                        }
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

    pub(crate) fn confirm_delete_gh_setting(
        &mut self,
        kind: ActionsSettingKind,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        self.gh_busy = true;
        self.status_msg = Some((false, format!("Siliniyor: {}...", name).into()));
        cx.notify();

        let task = cx.background_executor().spawn(async move {
            match kind {
                ActionsSettingKind::Environment => delete_github_environment(&root, &name),
                ActionsSettingKind::Secret => delete_github_secret(&root, &name),
                ActionsSettingKind::Variable => delete_github_variable(&root, &name),
            }
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        match kind {
                            ActionsSettingKind::Environment => view.fetch_gh_environments_async(cx),
                            ActionsSettingKind::Secret => view.fetch_gh_secrets_async(cx),
                            ActionsSettingKind::Variable => view.fetch_gh_variables_async(cx),
                        }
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

    pub(crate) fn cancel_gh_run(&mut self, run_id: u64, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        self.gh_busy = true;
        self.status_msg = Some((false, format!("İptal ediliyor #{}...", run_id).into()));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { cancel_github_workflow_run(&root, run_id) });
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

    pub(crate) fn rerun_gh_job(&mut self, run_id: u64, job_id: u64, cx: &mut Context<Self>) {
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        if self.gh_busy {
            return;
        }
        self.gh_busy = true;
        self.status_msg = Some((
            false,
            format!("İş yeniden başlatılıyor #{}...", job_id).into(),
        ));
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { rerun_github_job(&root, run_id, job_id) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |view, cx| {
                view.gh_busy = false;
                match res {
                    Ok(msg) => {
                        view.status_msg = Some((false, msg.into()));
                        view.fetch_gh_run_jobs_async(run_id, true, cx);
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn view_gh_run_log(
        &mut self,
        run_id: u64,
        title: String,
        url: String,
        failed_only: bool,
        filter_job: Option<String>,
        filter_step: Option<String>,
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

        let has_step_filter = filter_job.is_some() || filter_step.is_some();
        let task = cx.background_executor().spawn(async move {
            let raw = fetch_github_run_log(&root, run_id, failed_only && !has_step_filter)?;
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
                        view.gh_log_filter_job = filter_job;
                        view.gh_log_filter_step = filter_step;
                        view.modal = Some(EditorModal::ActionsLog {
                            run_id,
                            title: format!("Actions #{}", title),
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

    pub(crate) fn render_actions_setting_edit_modal(
        &self,
        kind: ActionsSettingKind,
        editing_existing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let title_label = crate::locales::tr(kind.title_key());
        let heading = if editing_existing {
            format!("{} {}", title_label, crate::locales::tr("gh_save"))
        } else {
            format!("+ {}", title_label)
        };
        let needs_value = kind != ActionsSettingKind::Environment;
        let is_secret = kind == ActionsSettingKind::Secret;

        div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(Icon::new(kind.icon()).size(px(16.)).text_color(primary))
                            .child(heading),
                    )
                    .child(
                        Button::new("ed-gh-set-close")
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .label("×")
                            .accessibility_label(crate::locales::tr("close"))
                            .tooltip(crate::locales::tr("close"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_gh_setting_inputs(window, cx);
                                this.modal = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::locales::tr("gh_setting_name")),
                    )
                    .child(
                        Input::new(&self.gh_setting_name_input)
                            .small()
                            .disabled(editing_existing),
                    ),
            )
            .when(needs_value, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(crate::locales::tr("gh_setting_value")),
                        )
                        .child(if is_secret {
                            Input::new(&self.gh_setting_value_input)
                                .small()
                                .mask_toggle()
                                .into_any_element()
                        } else {
                            Input::new(&self.gh_setting_value_input)
                                .small()
                                .into_any_element()
                        }),
                )
            })
            .when(is_secret, |d| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted)
                        .child(crate::locales::tr("gh_setting_secret_note")),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .pt_1()
                    .child(
                        Button::new("ed-gh-set-cancel")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(crate::locales::tr("cancel"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_gh_setting_inputs(window, cx);
                                this.modal = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("ed-gh-set-save")
                            .cursor_pointer()
                            .primary()
                            .small()
                            .disabled(self.gh_busy)
                            .icon(IconName::Check)
                            .label(crate::locales::tr("gh_save"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.submit_gh_setting_edit(kind, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_actions_setting_delete_modal(
        &self,
        kind: ActionsSettingKind,
        name: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let name_del = name.to_string();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(
                        Icon::new(kind.icon())
                            .size(px(16.))
                            .text_color(cx.theme().danger),
                    )
                    .child(format!(
                        "{} {}",
                        crate::locales::tr(kind.title_key()),
                        crate::locales::tr("gh_delete")
                    )),
            )
            .child(div().text_xs().text_color(muted).child(format!(
                "{} '{}'?",
                crate::locales::tr("gh_setting_delete_confirm"),
                name
            )))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("ed-gh-del-cancel")
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(crate::locales::tr("cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("ed-gh-del-confirm")
                            .cursor_pointer()
                            .danger()
                            .small()
                            .disabled(self.gh_busy)
                            .icon(IconName::Trash)
                            .label(crate::locales::tr("gh_delete"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.modal = None;
                                this.confirm_delete_gh_setting(kind, name_del.clone(), cx);
                            })),
                    ),
            )
            .into_any_element()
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

        let scoped_lines: Vec<&zez::ParsedActionsLogLine> = self
            .gh_log_lines
            .iter()
            .filter(|l| {
                if let Some(ref job) = self.gh_log_filter_job {
                    if !l.job.is_empty() && !l.job.eq_ignore_ascii_case(job) {
                        return false;
                    }
                }
                if let Some(ref step) = self.gh_log_filter_step {
                    if l.step != *step && !l.step.contains(step.as_str()) {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total_lines = scoped_lines.len();
        let err_count = scoped_lines
            .iter()
            .filter(|l| l.kind == LogLineKind::Error)
            .count();
        let warn_count = scoped_lines
            .iter()
            .filter(|l| l.kind == LogLineKind::Warning)
            .count();

        let filtered: Vec<&zez::ParsedActionsLogLine> = if self.gh_log_errors_only {
            scoped_lines
                .into_iter()
                .filter(|l| matches!(l.kind, LogLineKind::Error | LogLineKind::Warning))
                .collect()
        } else {
            scoped_lines
        };
        let skip = filtered.len().saturating_sub(MAX_RENDERED_LOG_LINES);
        let url_open = url.to_string();

        let filter_chip_text = match (&self.gh_log_filter_job, &self.gh_log_filter_step) {
            (Some(j), Some(s)) => Some(format!("{} › {}", j, s)),
            (Some(j), None) => Some(j.clone()),
            (None, Some(s)) => Some(s.clone()),
            (None, None) => None,
        };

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
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .when_some(filter_chip_text, |d, chip| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(grp_bg)
                                .text_color(primary)
                                .child(div().max_w(px(360.)).truncate().child(chip))
                                .child(
                                    Button::new("ed-gh-log-clear-filter")
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .label("×")
                                        .accessibility_label(crate::locales::tr(
                                            "gh_tip_clear_filter",
                                        ))
                                        .tooltip(crate::locales::tr("gh_tip_clear_filter"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.gh_log_filter_job = None;
                                            this.gh_log_filter_step = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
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

    /// Tek bir çalıştırma düğümü ve (açıksa) altındaki `job → step` ağacını çizer.
    fn render_gh_run_tree_node(
        &self,
        prefix: &str,
        run: &GitHubWorkflowRun,
        show_workflow_name: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let warning = cx.theme().warning;

        let (icon, color) = gh_status_icon_and_color(
            &run.status,
            run.conclusion.as_deref(),
            success,
            danger,
            warning,
            muted,
        );
        let run_id = run.id;
        let expanded = self.gh_expanded_runs.contains(&run_id);
        let active = is_run_active(&run.status);
        let failed = run.conclusion.as_deref() == Some("failure");

        let label = if show_workflow_name {
            run_display_label(run)
        } else if run.number > 0 {
            format!("#{}", run.number)
        } else {
            format!("#{}", run.id)
        };
        let subtitle = if !run.display_title.is_empty() {
            run.display_title.clone()
        } else {
            format!(
                "{} • {}",
                run.head_branch,
                format_short_time(&run.created_at)
            )
        };
        let tooltip = format!(
            "{}\n{}\n{} • {} • {}",
            run_display_label(run),
            run.display_title,
            run.head_branch,
            run.event,
            format_short_time(&run.created_at)
        );
        let log_title = run_display_label(run);
        let run_url = run.url.clone();
        let run_url_web = run.url.clone();

        let children_el: Option<AnyElement> = if !expanded {
            None
        } else if self.gh_run_jobs_loading.contains(&run_id)
            && !self.gh_run_jobs.contains_key(&run_id)
        {
            Some(
                div()
                    .pl_6()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_loading_jobs"))
                    .into_any_element(),
            )
        } else if let Some(err) = self.gh_run_jobs_errors.get(&run_id) {
            Some(
                div()
                    .pl_6()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(warning)
                    .child(err.clone())
                    .into_any_element(),
            )
        } else if let Some(jobs) = self.gh_run_jobs.get(&run_id) {
            if jobs.is_empty() {
                Some(
                    div()
                        .pl_6()
                        .py_0p5()
                        .text_size(px(11.))
                        .text_color(muted)
                        .child(crate::locales::tr("gh_no_jobs"))
                        .into_any_element(),
                )
            } else {
                let job_nodes: Vec<AnyElement> = jobs
                    .iter()
                    .map(|job| {
                        self.render_gh_job_tree_node(prefix, run_id, &log_title, &run_url, job, cx)
                    })
                    .collect();
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(job_nodes)
                        .into_any_element(),
                )
            }
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .w_full()
                    .px_1()
                    .py_0p5()
                    .rounded_sm()
                    .child(
                        Button::new(SharedString::from(format!(
                            "ed-gh-run-tog-{}-{}",
                            prefix, run_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .flex_1()
                        .min_w_0()
                        .justify_start()
                        .accessibility_label(label.clone())
                        .tooltip(tooltip)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .w_full()
                                .min_w_0()
                                .child(
                                    Icon::new(if expanded {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .size(px(13.))
                                    .flex_none()
                                    .text_color(muted),
                                )
                                .child(Icon::new(icon).size(px(14.)).flex_none().text_color(color))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(fg)
                                        .child(label),
                                )
                                .when(!show_workflow_name, |d| {
                                    d.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(muted)
                                            .truncate()
                                            .child(subtitle),
                                    )
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_gh_run_expanded(run_id, cx);
                        })),
                    )
                    .child(
                        Button::new(SharedString::from(format!(
                            "ed-gh-run-log-{}-{}",
                            prefix, run_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .disabled(self.gh_busy)
                        .icon(IconName::FileText)
                        .accessibility_label(crate::locales::tr("gh_tip_view_log"))
                        .tooltip(crate::locales::tr("gh_tip_view_log"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.view_gh_run_log(
                                    run_id,
                                    log_title.clone(),
                                    run_url.clone(),
                                    failed,
                                    None,
                                    None,
                                    window,
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(if active {
                        Button::new(SharedString::from(format!(
                            "ed-gh-run-cancel-{}-{}",
                            prefix, run_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .disabled(self.gh_busy)
                        .icon(IconName::SquareStop)
                        .accessibility_label(crate::locales::tr("gh_tip_cancel_run"))
                        .tooltip(crate::locales::tr("gh_tip_cancel_run"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.cancel_gh_run(run_id, cx);
                        }))
                        .into_any_element()
                    } else {
                        Button::new(SharedString::from(format!(
                            "ed-gh-run-rerun-{}-{}",
                            prefix, run_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .disabled(self.gh_busy)
                        .icon(IconName::RotateCw)
                        .accessibility_label(crate::locales::tr("gh_tip_rerun"))
                        .tooltip(crate::locales::tr("gh_tip_rerun"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.rerun_gh_run(run_id, cx);
                        }))
                        .into_any_element()
                    })
                    .when(!run_url_web.is_empty(), |row| {
                        row.child(
                            Button::new(SharedString::from(format!(
                                "ed-gh-run-web-{}-{}",
                                prefix, run_id
                            )))
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .icon(IconName::ExternalLink)
                            .accessibility_label(crate::locales::tr("gh_tip_open_browser"))
                            .tooltip(crate::locales::tr("gh_tip_open_browser"))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Err(err) = open_url_in_browser(&run_url_web) {
                                        this.status_msg = Some((true, err.to_string().into()));
                                        cx.notify();
                                    }
                                },
                            )),
                        )
                    }),
            )
            .when_some(children_el, |d, ch| d.child(ch))
            .into_any_element()
    }

    /// Tek bir iş (`job`) düğümü ve (açıksa) altındaki `step` satırlarını çizer.
    fn render_gh_job_tree_node(
        &self,
        prefix: &str,
        run_id: u64,
        run_label: &str,
        run_url: &str,
        job: &GitHubWorkflowJob,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let warning = cx.theme().warning;

        let (icon, color) = gh_status_icon_and_color(
            &job.status,
            job.conclusion.as_deref(),
            success,
            danger,
            warning,
            muted,
        );
        let job_id = job.id;
        let expanded = self.gh_expanded_jobs.contains(&job_id);
        let dur = format_gh_duration(&job.started_at, &job.completed_at);
        let job_name_log = job.name.clone();
        let run_label_job = run_label.to_string();
        let run_url_job = if !job.url.is_empty() {
            job.url.clone()
        } else {
            run_url.to_string()
        };
        let active = is_run_active(&job.status);

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .w_full()
                    .pl_4()
                    .pr_1()
                    .py_0p5()
                    .rounded_sm()
                    .child(
                        Button::new(SharedString::from(format!(
                            "ed-gh-job-tog-{}-{}-{}",
                            prefix, run_id, job_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .flex_1()
                        .min_w_0()
                        .justify_start()
                        .accessibility_label(job.name.clone())
                        .tooltip(job.name.clone())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .w_full()
                                .min_w_0()
                                .child(
                                    Icon::new(if expanded {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .size(px(12.))
                                    .flex_none()
                                    .text_color(muted),
                                )
                                .child(Icon::new(icon).size(px(14.)).flex_none().text_color(color))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(fg)
                                        .truncate()
                                        .child(job.name.clone()),
                                )
                                .when_some(dur, |d, t| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_size(px(10.))
                                            .text_color(muted)
                                            .child(t),
                                    )
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_gh_job_expanded(job_id, cx);
                        })),
                    )
                    .child(
                        Button::new(SharedString::from(format!(
                            "ed-gh-job-log-{}-{}-{}",
                            prefix, run_id, job_id
                        )))
                        .cursor_pointer()
                        .ghost()
                        .xsmall()
                        .disabled(self.gh_busy)
                        .icon(IconName::FileText)
                        .accessibility_label(crate::locales::tr("gh_tip_job_log"))
                        .tooltip(crate::locales::tr("gh_tip_job_log"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.view_gh_run_log(
                                    run_id,
                                    run_label_job.clone(),
                                    run_url_job.clone(),
                                    false,
                                    Some(job_name_log.clone()),
                                    None,
                                    window,
                                    cx,
                                );
                            },
                        )),
                    )
                    .when(!active && job_id > 0, |row| {
                        row.child(
                            Button::new(SharedString::from(format!(
                                "ed-gh-job-rerun-{}-{}-{}",
                                prefix, run_id, job_id
                            )))
                            .cursor_pointer()
                            .ghost()
                            .xsmall()
                            .disabled(self.gh_busy)
                            .icon(IconName::RotateCw)
                            .accessibility_label(crate::locales::tr("gh_tip_rerun_job"))
                            .tooltip(crate::locales::tr("gh_tip_rerun_job"))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.rerun_gh_job(run_id, job_id, cx);
                                },
                            )),
                        )
                    }),
            )
            .when(expanded, |d| {
                d.children(job.steps.iter().enumerate().map(|(si, step)| {
                    let (st_icon, st_color) = gh_status_icon_and_color(
                        &step.status,
                        step.conclusion.as_deref(),
                        success,
                        danger,
                        warning,
                        muted,
                    );
                    let st_dur = format_gh_duration(&step.started_at, &step.completed_at);
                    let step_name_log = step.name.clone();
                    let job_name_step = job.name.clone();
                    let run_label_step = run_label.to_string();
                    let run_url_step = run_url.to_string();

                    Button::new(SharedString::from(format!(
                        "ed-gh-step-{}-{}-{}-{}",
                        prefix, run_id, job_id, si
                    )))
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .w_full()
                    .justify_start()
                    .pl_8()
                    .pr_1p5()
                    .disabled(self.gh_busy)
                    .accessibility_label(step.name.clone())
                    .tooltip(format!(
                        "{}\n{}",
                        step.name,
                        crate::locales::tr("gh_tip_step_log")
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .w_full()
                            .min_w_0()
                            .child(
                                Icon::new(st_icon)
                                    .size(px(13.))
                                    .flex_none()
                                    .text_color(st_color),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .text_color(fg)
                                    .truncate()
                                    .child(step.name.clone()),
                            )
                            .when_some(st_dur, |el, t| {
                                el.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(10.))
                                        .text_color(muted)
                                        .child(t),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.view_gh_run_log(
                            run_id,
                            run_label_step.clone(),
                            run_url_step.clone(),
                            false,
                            Some(job_name_step.clone()),
                            Some(step_name_log.clone()),
                            window,
                            cx,
                        );
                    }))
                }))
            })
            .into_any_element()
    }

    /// `Settings` altındaki `Environments`, `Secrets` ve `Variables` alt ağaçlarını çizer.
    fn render_gh_settings_body(&self, has_root: bool, cx: &mut Context<Self>) -> AnyElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let warning = cx.theme().warning;

        if !has_root {
            return div().into_any_element();
        }

        let env_header = self.render_gh_settings_group_header(
            ActionsSettingKind::Environment,
            "ed-gh-set-envs-tog",
            "ed-gh-set-envs-add",
            crate::locales::tr("gh_environments"),
            self.gh_set_envs_open,
            crate::locales::tr("gh_tip_add_env"),
            cx,
        );
        let env_body: Option<AnyElement> = if !self.gh_set_envs_open {
            None
        } else if self.gh_envs_loading {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_loading_settings"))
                    .into_any_element(),
            )
        } else if let Some(err) = self.gh_envs_error.as_deref() {
            Some(
                div()
                    .pl_7()
                    .pr_2()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(warning)
                    .child(err.to_string())
                    .into_any_element(),
            )
        } else if self.gh_environments.is_empty() {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_no_environments"))
                    .into_any_element(),
            )
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(self.gh_environments.iter().enumerate().map(|(i, env)| {
                        let name_del = env.name.clone();
                        let open_url = env.html_url.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .pl_6()
                            .pr_1()
                            .py_0p5()
                            .child(
                                Icon::new(IconName::Server)
                                    .size(px(13.))
                                    .flex_none()
                                    .text_color(muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(fg)
                                    .truncate()
                                    .child(env.name.clone()),
                            )
                            .when(!open_url.is_empty(), |row| {
                                row.child(
                                    Button::new(SharedString::from(format!("ed-gh-env-web-{}", i)))
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ExternalLink)
                                        .accessibility_label(crate::locales::tr("gh_tip_open_env"))
                                        .tooltip(crate::locales::tr("gh_tip_open_env"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Err(err) = open_url_in_browser(&open_url) {
                                                this.status_msg =
                                                    Some((true, err.to_string().into()));
                                                cx.notify();
                                            }
                                        })),
                                )
                            })
                            .child(
                                Button::new(SharedString::from(format!("ed-gh-env-del-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Trash)
                                    .accessibility_label(crate::locales::tr(
                                        "gh_tip_delete_setting",
                                    ))
                                    .tooltip(crate::locales::tr("gh_tip_delete_setting"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal =
                                            Some(EditorModal::ConfirmActionsSettingDelete {
                                                kind: ActionsSettingKind::Environment,
                                                name: name_del.clone(),
                                            });
                                        cx.notify();
                                    })),
                            )
                    }))
                    .into_any_element(),
            )
        };

        let secret_header = self.render_gh_settings_group_header(
            ActionsSettingKind::Secret,
            "ed-gh-set-sec-tog",
            "ed-gh-set-sec-add",
            crate::locales::tr("gh_secrets"),
            self.gh_set_secrets_open,
            crate::locales::tr("gh_tip_add_secret"),
            cx,
        );
        let secret_body: Option<AnyElement> = if !self.gh_set_secrets_open {
            None
        } else if self.gh_secrets_loading {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_loading_settings"))
                    .into_any_element(),
            )
        } else if let Some(err) = self.gh_secrets_error.as_deref() {
            Some(
                div()
                    .pl_7()
                    .pr_2()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(warning)
                    .child(err.to_string())
                    .into_any_element(),
            )
        } else if self.gh_secrets.is_empty() {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_no_secrets"))
                    .into_any_element(),
            )
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(self.gh_secrets.iter().enumerate().map(|(i, sec)| {
                        let name_edit = sec.name.clone();
                        let name_del = sec.name.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .pl_6()
                            .pr_1()
                            .py_0p5()
                            .child(
                                Icon::new(IconName::Lock)
                                    .size(px(13.))
                                    .flex_none()
                                    .text_color(muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(fg)
                                    .truncate()
                                    .child(sec.name.clone()),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-gh-sec-edit-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Pencil)
                                    .accessibility_label(crate::locales::tr("gh_tip_edit_setting"))
                                    .tooltip(crate::locales::tr("gh_tip_edit_setting"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_gh_setting_edit_modal(
                                            ActionsSettingKind::Secret,
                                            Some(name_edit.clone()),
                                            None,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-gh-sec-del-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Trash)
                                    .accessibility_label(crate::locales::tr(
                                        "gh_tip_delete_setting",
                                    ))
                                    .tooltip(crate::locales::tr("gh_tip_delete_setting"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal =
                                            Some(EditorModal::ConfirmActionsSettingDelete {
                                                kind: ActionsSettingKind::Secret,
                                                name: name_del.clone(),
                                            });
                                        cx.notify();
                                    })),
                            )
                    }))
                    .into_any_element(),
            )
        };

        let var_header = self.render_gh_settings_group_header(
            ActionsSettingKind::Variable,
            "ed-gh-set-var-tog",
            "ed-gh-set-var-add",
            crate::locales::tr("gh_variables"),
            self.gh_set_vars_open,
            crate::locales::tr("gh_tip_add_variable"),
            cx,
        );
        let var_body: Option<AnyElement> = if !self.gh_set_vars_open {
            None
        } else if self.gh_vars_loading {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_loading_settings"))
                    .into_any_element(),
            )
        } else if let Some(err) = self.gh_vars_error.as_deref() {
            Some(
                div()
                    .pl_7()
                    .pr_2()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(warning)
                    .child(err.to_string())
                    .into_any_element(),
            )
        } else if self.gh_variables.is_empty() {
            Some(
                div()
                    .pl_7()
                    .py_0p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(crate::locales::tr("gh_no_variables"))
                    .into_any_element(),
            )
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .children(self.gh_variables.iter().enumerate().map(|(i, var)| {
                        let name_edit = var.name.clone();
                        let val_edit = var.value.clone();
                        let name_del = var.name.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .pl_6()
                            .pr_1()
                            .py_0p5()
                            .child(
                                Icon::new(IconName::Variable)
                                    .size(px(13.))
                                    .flex_none()
                                    .text_color(muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_xs()
                                            .text_color(fg)
                                            .child(var.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(muted)
                                            .truncate()
                                            .child(format!("= {}", var.value)),
                                    ),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-gh-var-edit-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Pencil)
                                    .accessibility_label(crate::locales::tr("gh_tip_edit_setting"))
                                    .tooltip(crate::locales::tr("gh_tip_edit_setting"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_gh_setting_edit_modal(
                                            ActionsSettingKind::Variable,
                                            Some(name_edit.clone()),
                                            Some(val_edit.clone()),
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("ed-gh-var-del-{}", i)))
                                    .cursor_pointer()
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.gh_busy)
                                    .icon(IconName::Trash)
                                    .accessibility_label(crate::locales::tr(
                                        "gh_tip_delete_setting",
                                    ))
                                    .tooltip(crate::locales::tr("gh_tip_delete_setting"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.modal =
                                            Some(EditorModal::ConfirmActionsSettingDelete {
                                                kind: ActionsSettingKind::Variable,
                                                name: name_del.clone(),
                                            });
                                        cx.notify();
                                    })),
                            )
                    }))
                    .into_any_element(),
            )
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .py_0p5()
            .child(env_header)
            .when_some(env_body, |d, el| d.child(el))
            .child(secret_header)
            .when_some(secret_body, |d, el| d.child(el))
            .child(var_header)
            .when_some(var_body, |d, el| d.child(el))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_gh_settings_group_header(
        &self,
        kind: ActionsSettingKind,
        toggle_id: &'static str,
        add_id: &'static str,
        label: &'static str,
        is_open: bool,
        add_tip: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .w_full()
            .px_1p5()
            .py_0p5()
            .child(
                Button::new(toggle_id)
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .flex_1()
                    .min_w_0()
                    .justify_start()
                    .accessibility_label(label)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .w_full()
                            .min_w_0()
                            .child(
                                Icon::new(if is_open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size(px(13.))
                                .flex_none()
                                .text_color(muted),
                            )
                            .child(
                                Icon::new(kind.icon())
                                    .size(px(14.))
                                    .flex_none()
                                    .text_color(muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(fg)
                                    .truncate()
                                    .child(label),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match kind {
                            ActionsSettingKind::Environment => {
                                this.gh_set_envs_open = !this.gh_set_envs_open;
                                if this.gh_set_envs_open && !this.gh_envs_loaded {
                                    this.fetch_gh_environments_async(cx);
                                }
                            }
                            ActionsSettingKind::Secret => {
                                this.gh_set_secrets_open = !this.gh_set_secrets_open;
                                if this.gh_set_secrets_open && !this.gh_secrets_loaded {
                                    this.fetch_gh_secrets_async(cx);
                                }
                            }
                            ActionsSettingKind::Variable => {
                                this.gh_set_vars_open = !this.gh_set_vars_open;
                                if this.gh_set_vars_open && !this.gh_vars_loaded {
                                    this.fetch_gh_variables_async(cx);
                                }
                            }
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new(add_id)
                    .cursor_pointer()
                    .ghost()
                    .xsmall()
                    .disabled(self.gh_busy || !self.gh_available)
                    .icon(IconName::Plus)
                    .accessibility_label(add_tip)
                    .tooltip(add_tip)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_gh_setting_edit_modal(kind, None, None, window, cx);
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn render_github_actions_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let primary = cx.theme().primary;
        let warning = cx.theme().warning;
        let sidebar_bg = cx.theme().sidebar;
        let has_root = self.root_dir.is_some();

        let current_branch = self
            .git_status
            .as_ref()
            .map(|s| s.branch.clone())
            .or_else(|| self.git_branch.clone())
            .filter(|b| !b.is_empty() && b != "HEAD");

        // 1) Current Branch çalıştırmaları
        let branch_runs: Vec<&GitHubWorkflowRun> = match current_branch.as_deref() {
            Some(br) => self
                .gh_runs
                .iter()
                .filter(|r| r.head_branch == br)
                .collect(),
            None => self.gh_runs.iter().collect(),
        };

        let branch_body: AnyElement = if !has_root {
            div()
                .p_3()
                .text_xs()
                .text_color(muted)
                .child(crate::locales::tr(
                    "select_a_project_folder_to_begin_or_click_one",
                ))
                .into_any_element()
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
        } else if branch_runs.is_empty() {
            div()
                .px_2p5()
                .py_2()
                .text_xs()
                .text_color(muted)
                .child(if current_branch.is_some() {
                    crate::locales::tr("gh_no_branch_runs")
                } else {
                    crate::locales::tr("gh_no_runs")
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w_full()
                .px_0p5()
                .py_0p5()
                .children(
                    branch_runs
                        .into_iter()
                        .map(|run| self.render_gh_run_tree_node("cb", run, true, cx)),
                )
                .into_any_element()
        };

        // 2) Workflows ağacı (Current Branch altına taşındı; her workflow açılır!)
        let wf_body: AnyElement = if !has_root {
            div().into_any_element()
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
                .w_full()
                .px_0p5()
                .py_0p5()
                .children(self.gh_workflows.iter().enumerate().map(|(i, wf)| {
                    let wf_key = wf.file_name.clone();
                    let wf_key_tog = wf_key.clone();
                    let wf_expanded = self.gh_expanded_workflows.contains(&wf_key);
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
                    let matching_runs: Vec<&GitHubWorkflowRun> = self
                        .gh_runs
                        .iter()
                        .filter(|r| workflow_matches_run(wf, r))
                        .take(10)
                        .collect();
                    let prefix = format!("wf{}", i);

                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_0p5()
                                .w_full()
                                .px_1()
                                .py_0p5()
                                .rounded_sm()
                                .child(
                                    Button::new(SharedString::from(format!("ed-gh-wf-tog-{}", i)))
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
                                                .gap_1()
                                                .w_full()
                                                .min_w_0()
                                                .child(
                                                    Icon::new(if wf_expanded {
                                                        IconName::ChevronDown
                                                    } else {
                                                        IconName::ChevronRight
                                                    })
                                                    .size(px(13.))
                                                    .flex_none()
                                                    .text_color(muted),
                                                )
                                                .child(
                                                    Icon::new(IconName::Workflow)
                                                        .size(px(14.))
                                                        .flex_none()
                                                        .text_color(if wf.supports_dispatch {
                                                            primary
                                                        } else {
                                                            muted
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(fg)
                                                        .truncate()
                                                        .child(wf.name.clone()),
                                                ),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_gh_workflow_expanded(
                                                wf_key_tog.clone(),
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("ed-gh-wf-open-{}", i)))
                                        .cursor_pointer()
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::FileCode)
                                        .accessibility_label(crate::locales::tr("gh_tip_open_yaml"))
                                        .tooltip(format!(
                                            "{} ({})",
                                            crate::locales::tr("gh_tip_open_yaml"),
                                            wf.file_name
                                        ))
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
                                            this.open_workflow_dispatch_modal(
                                                wf_run.clone(),
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .when(wf_expanded, |d| {
                            d.child(if matching_runs.is_empty() {
                                div()
                                    .pl_7()
                                    .py_0p5()
                                    .text_size(px(11.))
                                    .text_color(muted)
                                    .child(crate::locales::tr("gh_no_wf_runs"))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .w_full()
                                    .pl_3()
                                    .children(matching_runs.into_iter().map(|run| {
                                        self.render_gh_run_tree_node(&prefix, run, false, cx)
                                    }))
                                    .into_any_element()
                            })
                        })
                }))
                .into_any_element()
        };

        let entity_cb = cx.entity().clone();
        let entity_wf = cx.entity().clone();
        let entity_set = cx.entity().clone();

        let cb_open = self.gh_sec_current_branch_open;
        let wf_open = self.gh_sec_workflows_open;
        let set_open = self.gh_sec_settings_open;

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .border_r_1()
            .border_color(border)
            .bg(sidebar_bg)
            // Panel başlığı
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
            // 1. Current Branch (açıkken kalan yüksekliği paylaşır)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .when(cb_open, |d| d.flex_1())
                    .when(!cb_open, |d| d.flex_none())
                    .child(render_accordion_header(
                        "ed-gh-sec-cb",
                        crate::locales::tr("gh_current_branch"),
                        cb_open,
                        current_branch.clone(),
                        border,
                        muted,
                        fg,
                        move |_, cx| {
                            entity_cb.update(cx, |this, cx| {
                                this.gh_sec_current_branch_open = !this.gh_sec_current_branch_open;
                                cx.notify();
                            });
                        },
                        None,
                    ))
                    .when(cb_open, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .child(branch_body),
                        )
                    }),
            )
            // 2. Workflows (orta bölüm)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .when(wf_open, |d| d.max_h(px(240.)))
                    .child(render_accordion_header(
                        "ed-gh-sec-wf",
                        crate::locales::tr("gh_workflows"),
                        wf_open,
                        Some(self.gh_workflows.len().to_string()),
                        border,
                        muted,
                        fg,
                        move |_, cx| {
                            entity_wf.update(cx, |this, cx| {
                                this.gh_sec_workflows_open = !this.gh_sec_workflows_open;
                                cx.notify();
                            });
                        },
                        None,
                    ))
                    .when(wf_open, |d| {
                        d.child(div().min_h_0().overflow_y_scrollbar().child(wf_body))
                    }),
            )
            // 3. Settings (alt bölüm: Environments, Secrets, Variables)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .when(set_open, |d| d.max_h(px(260.)))
                    .child(render_accordion_header(
                        "ed-gh-sec-set",
                        crate::locales::tr("gh_settings"),
                        set_open,
                        None,
                        border,
                        muted,
                        fg,
                        move |_, cx| {
                            entity_set.update(cx, |this, cx| {
                                this.gh_sec_settings_open = !this.gh_sec_settings_open;
                                cx.notify();
                            });
                        },
                        None,
                    ))
                    .when(set_open, |d| {
                        d.child(
                            div()
                                .min_h_0()
                                .overflow_y_scrollbar()
                                .child(self.render_gh_settings_body(has_root, cx)),
                        )
                    }),
            )
    }
}
