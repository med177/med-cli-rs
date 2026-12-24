//! Ortak form alanı yardımcıları.

use crate::prelude::*;

impl MedCliApp {
    pub(crate) fn form_field(
        &self,
        label: impl Into<SharedString>,
        control: impl IntoElement,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let localized = self.tr_ui(label);
        let lbl_id = SharedString::from(format!("lbl-field-{}", localized));
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                Label::new(localized)
                    .id(lbl_id)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground),
            )
            .child(control)
    }

    /// Çok satırlı metin alanı ve sağ üstünde native "Dosyadan Yükle..." seçicisi.
    pub(crate) fn textarea_with_file(
        &self,
        btn_id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &Entity<TextareaState>,
        height: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let target = state.clone();
        let btn_id: SharedString = btn_id.into();
        let lbl_id = SharedString::from(format!("lbl-ta-{}", btn_id));
        let localized = self.tr_ui(label);
        let load_lbl = self.t("Dosyadan Yükle...", "Load from File...");
        let prompt_txt: SharedString = self
            .t(
                "Metin girdisi için dosya seçin",
                "Select a file for text input",
            )
            .into();
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        Label::new(localized)
                            .id(lbl_id)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground),
                    )
                    .child(
                        Button::new(btn_id)
                            .cursor_pointer()
                            .outline()
                            .small()
                            .label(load_lbl)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some(prompt_txt.clone()),
                                });
                                let target = target.clone();
                                cx.spawn_in(window, async move |this, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(first) = paths.into_iter().next() {
                                            let file_name = first
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .unwrap_or_else(|| {
                                                    first.to_string_lossy().into_owned()
                                                });
                                            match fs::read_to_string(&first) {
                                                Ok(content) => {
                                                    let _ =
                                                        this.update_in(cx, |app, window, cx| {
                                                            target.update(cx, |st, cx| {
                                                                st.set_value(content, window, cx);
                                                            });
                                                            app.last_status = Some((
                                                                false,
                                                                format!("Yüklendi: {}", file_name)
                                                                    .into(),
                                                            ));
                                                            cx.notify();
                                                        });
                                                }
                                                Err(err) => {
                                                    let _ = this.update_in(cx, |app, _, cx| {
                                                        app.last_status = Some((
                                                            true,
                                                            format!(
                                                                "Dosya okunamadı ({}): {}",
                                                                file_name, err
                                                            )
                                                            .into(),
                                                        ));
                                                        cx.notify();
                                                    });
                                                }
                                            }
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
            .child(Textarea::new(state).h(height))
    }

    /// Yerel dosya veya klasör seçme diyaloğu (`Seç...`) içeren yol alanı.
    pub(crate) fn path_field(
        &self,
        btn_id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        input_state: &Entity<InputState>,
        is_dir: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let target = input_state.clone();
        let btn_id: SharedString = btn_id.into();
        let lbl_id = SharedString::from(format!("lbl-path-{}", btn_id));
        let prompt_label: SharedString = if is_dir {
            self.t("Klasör seçin", "Select folder").into()
        } else {
            self.t("Dosya seçin", "Select file").into()
        };
        let localized = self.tr_ui(label);
        let browse_lbl = self.t("Seç...", "Browse...");

        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                Label::new(localized)
                    .id(lbl_id)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(Input::new(input_state)))
                    .child(
                        Button::new(btn_id)
                            .cursor_pointer()
                            .outline()
                            .label(browse_lbl)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: !is_dir,
                                    directories: is_dir,
                                    multiple: false,
                                    prompt: Some(prompt_label.clone()),
                                });
                                let target = target.clone();
                                cx.spawn_in(window, async move |_, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(first) = paths.into_iter().next() {
                                            let path_str = first.to_string_lossy().into_owned();
                                            let _ = cx.update(|window, cx| {
                                                target.update(cx, |st, cx| {
                                                    st.set_value(path_str, window, cx);
                                                });
                                            });
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
    }
}
