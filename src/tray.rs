//! System tray icon with Show / Quit menu (Windows).
#![cfg(windows)]

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    Show,
    Quit,
    CleanStandby,
    CleanCache,
}

pub struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    show_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
    standby_id: tray_icon::menu::MenuId,
    cache_id: tray_icon::menu::MenuId,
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
        let status = MenuItem::new("Status: Standby", false, None);
        let show = MenuItem::new("Tampilkan FerraTune", true, None);
        let standby = MenuItem::new("Bersihkan Standby RAM Sekarang", true, None);
        let cache = MenuItem::new("Bersihkan Cache Valorant && Shader", true, None);
        let quit = MenuItem::new("Keluar (Restore & Exit)", true, None);
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();
        let standby_id = standby.id().clone();
        let cache_id = cache.id().clone();
        menu.append_items(&[&status, &show, &standby, &cache, &quit])
            .ok()?;
        // Wake the UI when a tray event arrives while hidden.
        let ctx2 = ctx.clone();
        let show_id_handler = show_id.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == show_id_handler {
                crate::platform::show_main_window();
            }
            ctx2.request_repaint();
        }));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if matches!(event, TrayIconEvent::DoubleClick { .. }) {
                crate::platform::show_main_window();
            }
            ctx.request_repaint();
        }));
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("FerraTune — Ringan. Bersih. Siap main.")
            .with_icon(icon)
            .build()
            .ok()?;
        Some(Self {
            icon: tray,
            status,
            show_id,
            quit_id,
            standby_id,
            cache_id,
        })
    }

    pub fn set_status(&self, text: &str) {
        self.status.set_text(text);
        let _ = self.icon.set_tooltip(Some(text));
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
            if event.id == self.standby_id {
                return Some(TrayAction::CleanStandby);
            }
            if event.id == self.cache_id {
                return Some(TrayAction::CleanCache);
            }
        }
        None
    }
}
