mod cli_preview;
mod i18n;
mod forms_devtools;
mod forms_devtools_more;
mod forms_extras;
mod forms_files;
mod forms_files_more;
mod forms_network;
mod forms_network_more;
mod forms_plugins;
mod forms_plus;
mod forms_roadmap;
mod forms_vector;
mod page;
mod table_view;
mod theme;
mod tray;
mod app;
mod app_actions;
mod prelude;
mod ui_fields;
mod ui_header;
mod ui_output;
mod ui_palette;
mod ui_root;
mod ui_sidebar;

#[allow(unused_imports)]
use crate::prelude::*;
use std::borrow::Cow;

actions!(
    zez_gui,
    [
        OpenPalette,
        ClosePalette,
        ClearOutput,
        ToggleHistory,
        CopyOutput
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OutputViewMode {
    Raw,
    Markdown,
    Table,
}

const APP_ICON_ASSET: &str = "app-icon.png";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");

/// `gpui_kit::assets::AllAssets` tam Lucide ikon setini koruyarak uygulama ikonunu gÃ¶mer.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_ICON_ASSET {
            return Ok(Some(Cow::Borrowed(APP_ICON_PNG)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::AllAssets.list(path)?;
        if APP_ICON_ASSET.starts_with(path) && !paths.iter().any(|p| p.as_ref() == APP_ICON_ASSET) {
            paths.push(SharedString::from(APP_ICON_ASSET));
        }
        Ok(paths)
    }
}

pub(crate) fn app_icon(size_px: f32) -> impl IntoElement {
    img(APP_ICON_ASSET)
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .object_fit(ObjectFit::Contain)
}

/// Responsive yerleÅŸim kÄ±rÄ±lÄ±m noktalarÄ± (mantÄ±ksal piksel).
pub(crate) const SIDEBAR_WIDTH_PX: f32 = 255.;
pub(crate) const SIDEBAR_AUTO_COLLAPSE_PX: f32 = 860.;
pub(crate) const SPLIT_BREAKPOINT_PX: f32 = 1000.;
pub(crate) const COMPACT_BREAKPOINT_PX: f32 = 720.;
pub(crate) const WIDE_PADDING_BREAKPOINT_PX: f32 = 1400.;

pub(crate) use app::{MedCliApp, RagChatTurn};

fn main() {
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            theme::install_vscode_dark_theme(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-k", OpenPalette, None),
                KeyBinding::new("escape", ClosePalette, None),
                KeyBinding::new("ctrl-l", ClearOutput, None),
                KeyBinding::new("ctrl-h", ToggleHistory, None),
                KeyBinding::new("ctrl-shift-c", CopyOutput, None),
            ]);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1240.), px(860.)),
                    cx,
                ))),
                window_min_size: Some(size(px(480.), px(520.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("zez — 87 Araçlı Masaüstü Kutusu".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            let open_task = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| MedCliApp::new(window, cx))
            });
            cx.spawn(async move |cx| match open_task.await {
                Ok((handle, app_entity)) => {
                    let _ = cx.update(|cx| {
                        // Sistem tepsisi ve global kısayol tutucusunu uygulama ömrü boyunca canlı tut.
                        let tray_handle = tray::init_tray_and_hotkey(handle, app_entity, cx);
                        std::mem::forget(tray_handle);
                    });
                }
                Err(err) => {
                    eprintln!("Pencere açılamadı: {:#}", err);
                }
            })
            .detach();
        });
}
