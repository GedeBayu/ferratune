// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod boost;
mod cleaner;
mod config;
mod health;
mod keyremapper;
mod platform;
mod ram;
mod renaccel;
mod soundboard;
mod startup;
mod system_info;
mod theme;
mod tray;
mod uninstaller;
mod updater;
mod voicemixer;

use eframe::egui;

fn window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/ferratune.png"))
        .ok()?
        .resize(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    Some(egui::IconData {
        rgba: img.clone().into_raw(),
        width: img.width(),
        height: img.height(),
    })
}

fn main() -> eframe::Result<()> {
    // Elevated cleaner helper: no GUI, allowlisted category IDs only.
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = cleaner::helper_main(&args) {
        std::process::exit(code);
    }
    if let Some(code) = startup::helper_main(&args) {
        std::process::exit(code);
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("FerraTune")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([920.0, 620.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "FerraTune",
        options,
        Box::new(|cc| Ok(Box::new(app::FerraTuneApp::new(cc)))),
    )
}
