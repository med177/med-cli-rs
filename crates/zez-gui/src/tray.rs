//! Sistem tepsisi (system tray) ve global kısayol (`Ctrl+Alt+Z`) desteği.

use std::cell::RefCell;
use std::time::Duration;

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use gpui_kit::{AnyWindowHandle, App, Entity};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::{app::MedCliApp, i18n::Lang, APP_ICON_PNG};

const MENU_SHOW_ID: &str = "zez-tray-show";
const MENU_PALETTE_ID: &str = "zez-tray-palette";
const MENU_QUIT_ID: &str = "zez-tray-quit";

struct TrayUiHandles {
    tray: Option<TrayIcon>,
    show_item: Option<MenuItem>,
    palette_item: Option<MenuItem>,
    quit_item: Option<MenuItem>,
}

thread_local! {
    static TRAY_UI: RefCell<Option<TrayUiHandles>> = const { RefCell::new(None) };
}

/// Sistem tepsisi menü ve tooltip metinlerini seçilen dile (`TUR` / `ENG`) göre günceller.
pub(crate) fn set_tray_language(lang: Lang) {
    let tooltip = lang.pick(
        "zez — Masaüstü Araç Kutusu (Ctrl+Alt+Z)",
        "zez — Desktop Toolkit (Ctrl+Alt+Z)",
    );
    let show_label = lang.pick("Göster / Öne Getir", "Show / Bring to Front");
    let palette_label = lang.pick("Komut Paleti (Ctrl+Alt+Z)", "Command Palette (Ctrl+Alt+Z)");
    let quit_label = lang.pick("Çıkış", "Quit");

    TRAY_UI.with(|cell| {
        if let Some(handles) = cell.borrow().as_ref() {
            if let Some(tray) = &handles.tray {
                let _ = tray.set_tooltip(Some(tooltip));
            }
            if let Some(item) = &handles.show_item {
                item.set_text(show_label);
            }
            if let Some(item) = &handles.palette_item {
                item.set_text(palette_label);
            }
            if let Some(item) = &handles.quit_item {
                item.set_text(quit_label);
            }
        }
    });
}

/// Uygulama ömrü boyunca sistem tepsisi ve global kısayol tutucusunu canlı tutar.
pub(crate) struct TrayHandle {
    _hotkey_manager: Option<GlobalHotKeyManager>,
    _hotkey_id: Option<u32>,
}

fn build_tray_icon() -> Option<Icon> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?;
    let resized = img.resize_exact(32, 32, image::imageops::FilterType::Triangle);
    let rgba = resized.into_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}

fn build_tray_menu(lang: Lang) -> (Menu, MenuItem, MenuItem, MenuItem) {
    let menu = Menu::new();
    let show = MenuItem::with_id(
        MENU_SHOW_ID,
        lang.pick("Göster / Öne Getir", "Show / Bring to Front"),
        true,
        None,
    );
    let palette = MenuItem::with_id(
        MENU_PALETTE_ID,
        lang.pick("Komut Paleti (Ctrl+Alt+Z)", "Command Palette (Ctrl+Alt+Z)"),
        true,
        None,
    );
    let sep = PredefinedMenuItem::separator();
    let quit = MenuItem::with_id(MENU_QUIT_ID, lang.pick("Çıkış", "Quit"), true, None);
    let _ = menu.append(&show);
    let _ = menu.append(&palette);
    let _ = menu.append(&sep);
    let _ = menu.append(&quit);
    (menu, show, palette, quit)
}

/// Sistem tepsisini ve global kısayolu (`Ctrl+Alt+Z`) başlatır; herhangi biri
/// desteklenmiyorsa veya çakışıyorsa uygulamayı düşürmeden sessizce devam eder.
pub(crate) fn init_tray_and_hotkey(
    handle: AnyWindowHandle,
    app_entity: Entity<MedCliApp>,
    cx: &mut App,
) -> TrayHandle {
    let initial_lang = app_entity.read(cx).lang;
    let (menu, show_item, palette_item, quit_item) = build_tray_menu(initial_lang);
    let tray = build_tray_icon().and_then(|icon| {
        TrayIconBuilder::new()
            .with_tooltip(initial_lang.pick(
                "zez — Masaüstü Araç Kutusu (Ctrl+Alt+Z)",
                "zez — Desktop Toolkit (Ctrl+Alt+Z)",
            ))
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .with_menu(Box::new(menu))
            .build()
            .ok()
    });

    TRAY_UI.with(|cell| {
        *cell.borrow_mut() = Some(TrayUiHandles {
            tray,
            show_item: Some(show_item),
            palette_item: Some(palette_item),
            quit_item: Some(quit_item),
        });
    });

    let (hotkey_manager, hotkey_id) = match GlobalHotKeyManager::new() {
        Ok(mgr) => {
            #[cfg(target_os = "macos")]
            let mods = Modifiers::SUPER | Modifiers::ALT;
            #[cfg(not(target_os = "macos"))]
            let mods = Modifiers::CONTROL | Modifiers::ALT;

            let hk = HotKey::new(Some(mods), Code::KeyZ);
            let id = hk.id();
            if mgr.register(hk).is_ok() {
                (Some(mgr), Some(id))
            } else {
                (Some(mgr), None)
            }
        }
        Err(_) => (None, None),
    };

    let hk_id = hotkey_id;
    let menu_rx = MenuEvent::receiver().clone();
    let tray_rx = TrayIconEvent::receiver().clone();
    let hotkey_rx = GlobalHotKeyEvent::receiver().clone();

    cx.spawn(async move |cx| loop {
        cx.background_executor()
            .timer(Duration::from_millis(80))
            .await;

        let mut do_show = false;
        let mut do_palette = false;
        let mut do_quit = false;

        while let Ok(ev) = menu_rx.try_recv() {
            match ev.id.0.as_str() {
                MENU_SHOW_ID => do_show = true,
                MENU_PALETTE_ID => {
                    do_show = true;
                    do_palette = true;
                }
                MENU_QUIT_ID => do_quit = true,
                _ => {}
            }
        }

        while let Ok(ev) = tray_rx.try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                do_show = true;
            }
        }

        while let Ok(ev) = hotkey_rx.try_recv() {
            if ev.state == HotKeyState::Pressed && Some(ev.id) == hk_id {
                do_show = true;
                do_palette = true;
            }
        }

        if do_quit {
            let _ = cx.update(|cx| cx.quit());
            break;
        }

        if do_show || do_palette {
            let app_entity = app_entity.clone();
            let _ = cx.update(|cx| {
                cx.activate(true);
                let _ = handle.update(cx, |_, window, cx| {
                    window.activate_window();
                    if do_palette {
                        app_entity.update(cx, |this, cx| {
                            this.palette_open = true;
                            this.palette_query
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        });
                    }
                });
            });
        }
    })
    .detach();

    TrayHandle {
        _hotkey_manager: hotkey_manager,
        _hotkey_id: hotkey_id,
    }
}
