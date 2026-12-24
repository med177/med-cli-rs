//! Ctrl+K komut paleti.

use crate::prelude::*;

impl MedCliApp {
    pub(crate) fn render_command_palette(
        &self,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let query = self.palette_query.read(cx).value().to_string();
        let results: Vec<Page> = Page::all_pages()
            .into_iter()
            .filter(|p| p.matches_filter(&query))
            .take(12)
            .collect();
        let top_pad = px((viewport_h * 0.1).clamp(24., 88.));
        let max_h = px((viewport_h - 104.).clamp(240., 520.));

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(hsla(0.0, 0.0, 0.0, 0.45))
            .flex()
            .items_start()
            .justify_center()
            .px_4()
            .pt(top_pad)
            .child(
                div()
                    .w_full()
                    .max_w(px(640.))
                    .max_h(max_h)
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                Label::new(
                                    self.t("Komut Paleti (Ctrl+K)", "Command Palette (Ctrl+K)"),
                                )
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                Button::new("close-palette")
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(self.t("Kapat (Esc)", "Close (Esc)"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.palette_open = false;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(Input::new(&self.palette_query))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .overflow_y_scrollbar()
                            .children(results.into_iter().map(|page| {
                                let label = format!(
                                    "{}  —  {}",
                                    page.title_for(self.lang),
                                    page.description_for(self.lang)
                                );
                                Button::new(SharedString::from(format!("pal-{}", page.id())))
                                    .cursor_pointer()
                                    .ghost()
                                    .small()
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.palette_open = false;
                                        this.switch_page(page, window, cx);
                                    }))
                            })),
                    ),
            )
    }
}
