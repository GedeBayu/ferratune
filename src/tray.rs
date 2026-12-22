//! System tray icon with Show / Quit menu (Windows).
#![cfg(windows)]

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    Show,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    show_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
}

impl Tray {
    pub fn new(ctx: eframe::egui::Context) -> Option<Self> {
        let img = image::load_from_memory(include_bytes!("../assets/ferratune.png"))
            .ok()?
            .resize(32, 32, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let (w, h) = (img.width(), img.height());
        let icon = Icon::from_rgba(img.into_raw(), w, h).ok()?;
        let menu = Menu::new();
        let show = MenuItem::new("Tampilkan FerraTune", true, None);
        let quit = MenuItem::new("Keluar", true, None);
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();
        menu.append_items(&[&show, &quit]).ok()?;
        // Wake the UI when a tray event arrives while hidden.
        let ctx2 = ctx.clone();
        MenuEvent::set_event_handler(Some(move |_| ctx2.request_repaint()));
        TrayIconEvent::set_event_handler(Some(move |_| ctx.request_repaint()));
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("FerraTune — Ringan. Bersih. Siap main.")
            .with_icon(icon)
            .build()
            .ok()?;
        Some(Self {
            _icon: tray,
            show_id,
            quit_id,
        })
    }

    pub fn poll(&self) -> Option<TrayAction> {
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if matches!(event, TrayIconEvent::DoubleClick { .. }) {
                return Some(TrayAction::Show);
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.show_id {
                return Some(TrayAction::Show);
            }
            if event.id == self.quit_id {
                return Some(TrayAction::Quit);
            }
        }
        None
    }
}
