//! Sistem tepsisi (system tray) ve global kısayol (`Ctrl+Alt+Z`) desteği.
//! Olay güdümlü (`set_event_handler` + `tokio::sync::mpsc`) yapıyla boşta 0 uyanma/sn tüketir.

use std::cell::RefCell;

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use gpui_kit::{AnyWindowHandle, App, Entity};
use tokio::sync::mpsc;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::{i18n::Lang, startup::AppShell, APP_ICON_PNG};

const MENU_SHOW_ID: &str = "zez-tray-show";
const MENU_PALETTE_ID: &str = "zez-tray-palette";
const MENU_QUIT_ID: &str = "zez-tray-quit";

enum TraySignal {
    Show,
    Palette,
    Quit,
}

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
    crate::locales::set_active_lang(lang);
    let tooltip = crate::locales::tr("zez_desktop_toolkit_ctrlplus_altplus_z");
    let show_label = crate::locales::tr("show_bring_to_front");
    let palette_label = crate::locales::tr("command_palette_ctrlplus_altplus_z");
    let quit_label = crate::locales::tr("quit");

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

fn build_tray_menu() -> (Menu, MenuItem, MenuItem, MenuItem) {
    let menu = Menu::new();
    let show = MenuItem::with_id(
        MENU_SHOW_ID,
        crate::locales::tr("show_bring_to_front"),
        true,
        None,
    );
    let palette = MenuItem::with_id(
        MENU_PALETTE_ID,
        crate::locales::tr("command_palette_ctrlplus_altplus_z"),
        true,
        None,
    );
    let sep = PredefinedMenuItem::separator();
    let quit = MenuItem::with_id(MENU_QUIT_ID, crate::locales::tr("quit"), true, None);
    let _ = menu.append(&show);
    let _ = menu.append(&palette);
    let _ = menu.append(&sep);
    let _ = menu.append(&quit);
    (menu, show, palette, quit)
}

/// Sistem tepsisini ve global kısayolu (`Ctrl+Alt+Z`) olay güdümlü başlatır;
/// desteklenmiyorsa veya çakışıyorsa uygulamayı düşürmeden sessizce devam eder.
pub(crate) fn init_tray_and_hotkey(
    handle: AnyWindowHandle,
    shell_entity: Entity<AppShell>,
    initial_lang: Lang,
    cx: &mut App,
) -> TrayHandle {
    let (menu, show_item, palette_item, quit_item) = build_tray_menu();
    crate::locales::set_active_lang(initial_lang);
    let tray = build_tray_icon().and_then(|icon| {
        TrayIconBuilder::new()
            .with_tooltip(crate::locales::tr("zez_desktop_toolkit_ctrlplus_altplus_z"))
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

    let (tx, mut rx) = mpsc::unbounded_channel::<TraySignal>();

    let menu_tx = tx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |ev: MenuEvent| {
        match ev.id.0.as_str() {
            MENU_SHOW_ID => {
                let _ = menu_tx.send(TraySignal::Show);
            }
            MENU_PALETTE_ID => {
                let _ = menu_tx.send(TraySignal::Palette);
            }
            MENU_QUIT_ID => {
                let _ = menu_tx.send(TraySignal::Quit);
            }
            _ => {}
        }
    })));

    let tray_tx = tx.clone();
    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            let _ = tray_tx.send(TraySignal::Show);
        }
    }));

    let hk_id = hotkey_id;
    let hk_tx = tx;
    GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
        if ev.state == HotKeyState::Pressed && Some(ev.id) == hk_id {
            let _ = hk_tx.send(TraySignal::Palette);
        }
    }));

    cx.spawn(async move |cx| {
        while let Some(signal) = rx.recv().await {
            match signal {
                TraySignal::Quit => {
                    let _ = cx.update(|cx| cx.quit());
                    break;
                }
                TraySignal::Show | TraySignal::Palette => {
                    let open_palette = matches!(signal, TraySignal::Palette);
                    let shell_entity = shell_entity.clone();
                    let _ = cx.update(|cx| {
                        cx.activate(true);
                        let _ = handle.update(cx, |_, window, cx| {
                            window.activate_window();
                            if open_palette {
                                shell_entity.update(cx, |shell, cx| {
                                    shell.open_toolkit_palette(window, cx);
                                });
                            }
                        });
                    });
                }
            }
        }
    })
    .detach();

    TrayHandle {
        _hotkey_manager: hotkey_manager,
        _hotkey_id: hotkey_id,
    }
}
