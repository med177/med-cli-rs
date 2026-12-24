//! İlk açılış yükleme ekranı (startup loader) ve arka plan başlatma kabuğu (`AppShell`).
//!
//! Ağır başlangıç işlemleri (`tokio::runtime`, diskten `gui_state.json` okuma ve eklenti tarama)
//! UI thread'ini bloklamadan arka planda çalıştırılır; bu sırada kullanıcıya
//! "Sistem hazırlanıyor..." yükleme ekranı gösterilir.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{progress::Progress, spinner::Spinner};
use zez::{discover_plugins, load_gui_config, GuiConfig, LoadedPlugin};

use crate::prelude::*;

/// Arka planda toplanıp `MedCliApp`'e aktarılan başlangıç verileri.
pub(crate) struct StartupData {
    pub(crate) runtime: Arc<tokio::runtime::Runtime>,
    pub(crate) saved: GuiConfig,
    pub(crate) plugins: Vec<LoadedPlugin>,
}

/// Uygulama kök görünümü: başlangıçta loader çizer, hazır olunca `MedCliApp`'e geçer.
pub(crate) struct AppShell {
    app: Option<Entity<MedCliApp>>,
    stage_label: SharedString,
    progress: f32,
}

impl AppShell {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = Self {
            app: None,
            stage_label: "Sistem hazırlanıyor...".into(),
            progress: 15.,
        };
        let handle = window.window_handle();

        cx.spawn_in(window, async move |this, cx| {
            // İlk yükleme karesinin ekrana çizilmesi için kısa bir nefes payı ver.
            cx.background_executor()
                .timer(Duration::from_millis(24))
                .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Yapılandırma ve eklentiler yükleniyor...".into();
                this.progress = 45.;
                cx.notify();
            });

            // Disk G/Ç, eklenti taraması ve Tokio runtime kurulumunu arka plan thread'inde yap.
            let startup_data = cx
                .background_executor()
                .spawn(async move {
                    let runtime = Arc::new(
                        tokio::runtime::Builder::new_multi_thread()
                            .enable_all()
                            .build()
                            .expect("Tokio çalışma zamanı başlatılamadı"),
                    );
                    let saved = load_gui_config();
                    let plugins = discover_plugins();
                    StartupData {
                        runtime,
                        saved,
                        plugins,
                    }
                })
                .await;

            let _ = this.update_in(cx, |this, _, cx| {
                this.stage_label = "Arayüz hazırlanıyor...".into();
                this.progress = 85.;
                cx.notify();
            });

            // Durum çubuğu güncellemesinin boyanabilmesi için kısa bir bekleme.
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                let app_entity =
                    cx.new(|cx| MedCliApp::from_startup_data(startup_data, window, cx));
                let tray_handle = crate::tray::init_tray_and_hotkey(handle, app_entity.clone(), cx);
                // Sistem tepsisi ve global kısayolu uygulama ömrü boyunca canlı tut.
                std::mem::forget(tray_handle);
                this.progress = 100.;
                this.app = Some(app_entity);
                cx.notify();
            });
        })
        .detach();

        shell
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(app) = &self.app {
            return app.clone().into_any_element();
        }

        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let card_bg = cx.theme().popover;

        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(bg)
            .text_color(fg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .w(px(340.))
                    .px_6()
                    .py_6()
                    .rounded_xl()
                    .border_1()
                    .border_color(border)
                    .bg(card_bg)
                    .child(app_icon(56.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).child("zez"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child("87 Araçlı Masaüstü Araç Kutusu"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Spinner::new().small())
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(self.stage_label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .child(Progress::new("startup-progress").value(self.progress)),
                    ),
            )
            .into_any_element()
    }
}
