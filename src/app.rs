use crate::boost;
use crate::cleaner::{self, CleanReport, DiskAnalysis, ScanEvent, ScanResult};
use crate::config::{clear_log, log_line, read_log, Config};
use crate::keyremapper::{self, KeyMapping, RemapProfile};
use crate::ram;
use crate::renaccel::{self, Profile as AccelProfile, Store as AccelStore};
use crate::startup::{self, Category as StartupCategory, StartupEntry, ToggleRequest};
use crate::system_info::{fmt_bytes, fmt_uptime, spawn_collector, Snapshot};
use crate::theme;
use crate::uninstaller::{self, InstalledApp, Remnant};
use crate::updater::{self, Release};
use crate::voicemixer::VoiceMixer;
use eframe::egui::{self, Color32, RichText, Stroke, TextureHandle, Vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

const TABS: [&str; 9] = [
    "Dashboard",
    "Cleaner",
    "Startup",
    "Valorant Boost",
    "RenAccel",
    "VoiceMixer",
    "KeyRemapper",
    "Soundboard",
    "Pengaturan",
];

type DriveScan = (String, Vec<(std::path::PathBuf, u64)>, (u64, usize));

/// Results from RAM & Service Optimizer worker threads. The PowerShell
/// calls behind these can take seconds, so they never run on the UI
/// thread.
enum RamEvent {
    Status(String),
    /// Status message (may be empty) plus a freshly loaded candidate
    /// list, so the UI always shows the real remaining candidates.
    Services(String, Result<Vec<ram::ServiceCandidate>, String>),
    /// Status message (may be empty) plus Memory Compression state.
    Compression(String, String),
}

pub struct FerraTuneApp {
    config: Config,
    rx: Receiver<Snapshot>,
    snap: Option<Snapshot>,
    cpu_history: VecDeque<f32>,
    ram_history: VecDeque<f32>,
    bg: Option<TextureHandle>,
    portrait: Option<TextureHandle>,
    quitting: bool,
    hidden_to_tray: bool,
    score_expanded: bool,
    command_text: String,
    command_reply: String,
    checkpoint_status: String,
    // Cleaner state
    cleaner_scans: HashMap<String, ScanResult>,
    cleaner_checked: HashMap<String, bool>,
    cleaner_expanded: HashSet<String>,
    scan_rx: Option<Receiver<ScanEvent>>,
    scan_cancel: Arc<AtomicBool>,
    scanning: bool,
    scanned: bool,
    confirm_clean: bool,
    clean_rx: Option<Receiver<CleanReport>>,
    cleaning: bool,
    clean_report: Option<CleanReport>,
    // Updater + log state
    update_rx: Option<Receiver<Result<Option<Release>, String>>>,
    checking_update: bool,
    update_available: Option<Release>,
    update_status: Option<String>,
    installing_update: bool,
    install_rx: Option<Receiver<Result<(), String>>>,
    notes_expanded: bool,
    update_confirm: bool,
    include_recent_temp: bool,
    cleaner_subtab: usize, // 0 = pembersih, 1 = analisis ruang disk
    drive_selected: Option<String>,
    drive_scanning: bool,
    drive_junk: Option<DriveScan>,
    drive_rx: Option<Receiver<DriveScan>>,
    drive_cancel: Arc<AtomicBool>,
    drive_report: Option<CleanReport>,
    drive_clean_rx: Option<Receiver<CleanReport>>,
    analysis: Option<DiskAnalysis>,
    analysis_rx: Option<Receiver<DiskAnalysis>>,
    analyzing: bool,
    analysis_cancel: Arc<AtomicBool>,
    delete_confirm: Option<std::path::PathBuf>,
    startup_entries: Option<Vec<StartupEntry>>,
    startup_selected: HashSet<String>,
    startup_status: Option<String>,
    startup_rx: Option<Receiver<Vec<StartupEntry>>>,
    boost_active: bool,
    boost_tray_tick: u64,
    apps: Option<Vec<InstalledApp>>,
    apps_rx: Option<Receiver<Vec<InstalledApp>>>,
    app_search: String,
    app_sort: u8,
    app_filter: u8,
    uninstall_confirm: Option<InstalledApp>,
    uninstalling: bool,
    remnants: Option<(String, Vec<Remnant>)>,
    remnant_selected: HashSet<String>,
    remnant_rx: Option<Receiver<(String, Vec<Remnant>)>>,
    uninstall_status: Option<String>,
    accel: AccelStore,
    accel_selected: usize,
    accel_status: Option<String>,
    accel_valo_sens: f64,
    accel_preview: Option<String>,
    accel_log_live: bool,
    accel_mouse_last: Option<(egui::Pos2, f64)>,
    accel_mouse_speed: f64,
    mixer: VoiceMixer,
    mixer_log_open: bool,
    remap: RemapProfile,
    remap_simple_from: String,
    remap_simple_to: String,
    remap_combo_from: String,
    remap_combo_to: String,
    remap_capture: Option<&'static str>,
    remap_log_live: bool,
    remap_mod_win: bool,
    remap_mod_ctrl: bool,
    remap_mod_alt: bool,
    remap_mod_shift: bool,
    remap_error: String,
    remap_keyboard_target: Option<&'static str>,
    ram_services: Vec<ram::ServiceCandidate>,
    ram_service_checked: Vec<bool>,
    ram_status: String,
    ram_compression: String,
    ram_services_loaded: bool,
    ram_busy: bool,
    ram_rx: Option<Receiver<RamEvent>>,
    soundboard: crate::soundboard::SoundboardStore,
    soundboard_devices: Vec<String>,
    soundboard_capture: Option<usize>,
    soundboard_status: String,
    log_expanded: bool,
    log_text: String,
    #[cfg(windows)]
    tray: Option<crate::tray::Tray>,
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

impl FerraTuneApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        updater::cleanup_old_exe();
        log_line("FerraTune started");
        boost::spawn_watcher();
        keyremapper::start();
        crate::soundboard::spawn_hotkey_watcher();
        {
            let store = renaccel::load_store();
            if store.apply_on_start {
                let active = store.active.clone();
                std::thread::spawn(move || {
                    let (_, msg) = renaccel::apply_profile(&active);
                    log_line(&format!("RenAccel saat dibuka: {msg}"));
                });
            }
        }
        Self {
            config: Config::load(),
            rx: spawn_collector(),
            snap: None,
            cpu_history: VecDeque::with_capacity(60),
            ram_history: VecDeque::with_capacity(60),
            bg: load_texture(
                &cc.egui_ctx,
                "background",
                include_bytes!("../assets/background.jpg"),
            ),
            portrait: load_texture(
                &cc.egui_ctx,
                "portrait",
                include_bytes!("../assets/portrait.jpg"),
            ),
            quitting: false,
            hidden_to_tray: false,
            score_expanded: false,
            command_text: String::new(),
            command_reply: String::new(),
            checkpoint_status: String::new(),
            cleaner_scans: HashMap::new(),
            cleaner_checked: cleaner::categories()
                .iter()
                .map(|c| (c.id.to_string(), c.default_checked))
                .collect(),
            cleaner_expanded: HashSet::new(),
            scan_rx: None,
            scan_cancel: Arc::new(AtomicBool::new(false)),
            scanning: false,
            scanned: false,
            confirm_clean: false,
            clean_rx: None,
            cleaning: false,
            clean_report: None,
            update_rx: None,
            checking_update: false,
            update_available: None,
            update_status: None,
            installing_update: false,
            install_rx: None,
            notes_expanded: false,
            update_confirm: false,
            include_recent_temp: false,
            cleaner_subtab: 0,
            drive_selected: None,
            drive_scanning: false,
            drive_junk: None,
            drive_rx: None,
            drive_cancel: Arc::new(AtomicBool::new(false)),
            drive_report: None,
            drive_clean_rx: None,
            analysis: None,
            analysis_rx: None,
            analyzing: false,
            analysis_cancel: Arc::new(AtomicBool::new(false)),
            delete_confirm: None,
            startup_entries: None,
            startup_selected: HashSet::new(),
            startup_status: None,
            startup_rx: None,
            boost_active: false,
            boost_tray_tick: 0,
            apps: None,
            apps_rx: None,
            app_search: String::new(),
            app_sort: 0,
            app_filter: 0,
            uninstall_confirm: None,
            uninstalling: false,
            remnants: None,
            remnant_selected: HashSet::new(),
            remnant_rx: None,
            uninstall_status: None,
            accel: renaccel::load_store(),
            accel_selected: 0,
            accel_status: None,
            accel_valo_sens: renaccel::load_store().valo_sens,
            accel_preview: None,
            accel_log_live: false,
            accel_mouse_last: None,
            accel_mouse_speed: 0.0,
            mixer: VoiceMixer::new(),
            mixer_log_open: false,
            remap: keyremapper::load_profile(),
            remap_simple_from: String::new(),
            remap_simple_to: String::new(),
            remap_combo_from: String::new(),
            remap_combo_to: String::new(),
            remap_capture: None,
            remap_log_live: false,
            remap_mod_win: false,
            remap_mod_ctrl: false,
            remap_mod_alt: false,
            remap_mod_shift: false,
            remap_error: String::new(),
            remap_keyboard_target: None,
            ram_services: Vec::new(),
            ram_service_checked: Vec::new(),
            ram_status: String::new(),
            ram_compression: "Belum diperiksa".to_string(),
            ram_services_loaded: false,
            ram_busy: false,
            ram_rx: None,
            soundboard: crate::soundboard::load_store(),
            soundboard_devices: Vec::new(),
            soundboard_capture: None,
            soundboard_status: String::new(),
            log_expanded: false,
            log_text: String::new(),
            #[cfg(windows)]
            tray: crate::tray::Tray::new(cc.egui_ctx.clone()),
        }
    }

    fn poll(&mut self) {
        while let Ok(snap) = self.rx.try_recv() {
            push_history(&mut self.cpu_history, snap.cpu_usage);
            let ram_pct = if snap.mem_total > 0 {
                snap.mem_used as f32 / snap.mem_total as f32 * 100.0
            } else {
                0.0
            };
            push_history(&mut self.ram_history, ram_pct);
            self.snap = Some(snap);
        }
        if let Some(rx) = &self.scan_rx {
            while let Ok(event) = rx.try_recv() {
                match event {
                    ScanEvent::Category(result) => {
                        self.cleaner_scans
                            .insert(result.category_id.clone(), *result);
                    }
                    ScanEvent::Done => {
                        self.scanning = false;
                        self.scanned = true;
                    }
                }
            }
        }
        if let Some(rx) = &self.update_rx {
            if let Ok(result) = rx.try_recv() {
                self.checking_update = false;
                match result {
                    Ok(Some(release)) => {
                        self.update_status = Some("Pembaruan tersedia.".into());
                        self.notes_expanded = true;
                        self.update_available = Some(release);
                    }
                    Ok(None) => {
                        self.update_status = Some("Sudah versi terbaru.".into());
                        self.update_available = None;
                    }
                    Err(e) => {
                        self.update_status = Some(format!("Gagal memeriksa pembaruan: {e}"));
                    }
                }
            }
        }
        if let Some(rx) = &self.install_rx {
            if let Ok(result) = rx.try_recv() {
                self.installing_update = false;
                match result {
                    Ok(()) => {
                        log_line("Update installed, restarting");
                        self.quitting = true;
                        // New instance already spawned by the updater.
                        std::process::exit(0);
                    }
                    Err(e) => {
                        self.update_status = Some(format!("Pembaruan gagal: {e}"));
                        log_line(&format!("Update failed: {e}"));
                    }
                }
            }
        }
        if let Some(rx) = &self.drive_rx {
            if let Ok(result) = rx.try_recv() {
                self.drive_scanning = false;
                self.drive_junk = Some(result);
            }
        }
        if let Some(rx) = &self.drive_clean_rx {
            if let Ok(report) = rx.try_recv() {
                log_line(&format!(
                    "Drive cleaner: freed {} bytes, {} deleted, {} skipped",
                    report.freed_bytes, report.deleted_files, report.skipped_files
                ));
                self.drive_report = Some(report);
                self.drive_junk = None;
            }
        }
        if let Some(rx) = &self.analysis_rx {
            if let Ok(analysis) = rx.try_recv() {
                self.analyzing = false;
                self.analysis = Some(analysis);
            }
        }
        if let Some(rx) = &self.startup_rx {
            if let Ok(entries) = rx.try_recv() {
                self.startup_selected = entries
                    .iter()
                    .filter(|e| e.enabled && e.category() == StartupCategory::DisableOk)
                    .map(|e| e.key())
                    .collect();
                self.startup_entries = Some(entries);
            }
        }
        if let Some(rx) = &self.clean_rx {
            if let Ok(report) = rx.try_recv() {
                log_line(&format!(
                    "Cleaner: freed {} bytes, {} deleted, {} skipped",
                    report.freed_bytes, report.deleted_files, report.skipped_files
                ));
                self.clean_report = Some(report);
                self.cleaning = false;
                self.scanned = false;
                self.cleaner_scans.clear();
            }
        }
        if let Some(rx) = &self.ram_rx {
            if let Ok(event) = rx.try_recv() {
                self.ram_busy = false;
                match event {
                    RamEvent::Status(msg) => {
                        self.ram_status = msg;
                    }
                    RamEvent::Services(prefix, result) => match result {
                        Ok(list) => {
                            self.ram_services_loaded = true;
                            self.ram_service_checked = list.iter().map(|s| s.auto_safe).collect();
                            self.ram_status = if prefix.is_empty() {
                                format!("{} kandidat service pihak ketiga Automatic.", list.len())
                            } else {
                                prefix
                            };
                            self.ram_services = list;
                        }
                        Err(e) => {
                            // Never claim "clean" when the list failed
                            // to load.
                            self.ram_services_loaded = false;
                            self.ram_status = if prefix.is_empty() {
                                format!("Gagal memuat service: {e}")
                            } else {
                                format!("{prefix} Daftar service gagal dimuat ulang: {e}")
                            };
                        }
                    },
                    RamEvent::Compression(prefix, value) => {
                        if !prefix.is_empty() {
                            self.ram_status = prefix;
                        }
                        self.ram_compression = value;
                    }
                }
            }
        }
    }

    /// Run a RAM & Service Optimizer job on a worker thread.
    fn spawn_ram_job<F>(&mut self, job: F)
    where
        F: FnOnce() -> RamEvent + Send + 'static,
    {
        if self.ram_busy {
            return;
        }
        self.ram_busy = true;
        self.ram_status = "Memproses…".to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.ram_rx = Some(rx);
        std::thread::Builder::new()
            .name("ferratune-ram".into())
            .spawn(move || {
                let _ = tx.send(job());
            })
            .expect("spawn ram worker");
    }

    fn start_update_check(&mut self) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::Builder::new()
            .name("ferratune-update-check".into())
            .spawn(move || {
                let _ = tx.send(updater::check_for_update());
            })
            .expect("spawn update check");
    }

    fn selected_categories(&self) -> Vec<String> {
        cleaner::categories()
            .iter()
            .filter(|c| self.cleaner_checked.get(c.id).copied().unwrap_or(false))
            .filter(|c| {
                self.cleaner_scans
                    .get(c.id)
                    .map(|s| s.file_count > 0)
                    .unwrap_or(false)
            })
            .map(|c| c.id.to_string())
            .collect()
    }

    fn start_scan(&mut self) {
        self.cleaner_scans.clear();
        self.clean_report = None;
        self.scanned = false;
        self.scanning = true;
        self.scan_cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        cleaner::spawn_scan(self.scan_cancel.clone(), tx, self.include_recent_temp);
        self.scan_rx = Some(rx);
    }

    fn start_clean(&mut self) {
        let selected = self.selected_categories();
        if selected.is_empty() {
            return;
        }
        self.confirm_clean = false;
        self.cleaning = true;
        let scans = self.cleaner_scans.clone();
        let include_recent = self.include_recent_temp;
        let elevated = self.snap.as_ref().map(|s| s.elevated).unwrap_or(false);
        let (tx, rx) = std::sync::mpsc::channel();
        self.clean_rx = Some(rx);
        std::thread::Builder::new()
            .name("ferratune-clean".into())
            .spawn(move || {
                let cancel = AtomicBool::new(false);
                let cats = cleaner::categories();
                let admin_ids: Vec<String> = selected
                    .iter()
                    .filter(|id| cats.iter().any(|c| c.id == id.as_str() && c.admin))
                    .cloned()
                    .collect();
                let user_ids: Vec<String> = selected
                    .iter()
                    .filter(|id| !admin_ids.contains(id))
                    .cloned()
                    .collect();
                let mut report = cleaner::clean_categories(&user_ids, &scans, &cancel);
                if !admin_ids.is_empty() {
                    if elevated {
                        report.merge(cleaner::clean_categories(&admin_ids, &scans, &cancel));
                    } else {
                        // Elevated helper: allowlisted category IDs only;
                        // the report lands on FerraTune's fixed data path.
                        let result_path = crate::config::helper_clean_result_path();
                        if let Some(path) = &result_path {
                            let _ = std::fs::remove_file(path);
                        }
                        let args = format!(
                            "--helper-clean {}{}",
                            admin_ids.join(","),
                            if include_recent {
                                " --include-recent"
                            } else {
                                ""
                            }
                        );
                        if crate::platform::run_elevated(&args) {
                            if let Some(path) = &result_path {
                                if let Ok(json) = std::fs::read_to_string(path) {
                                    if let Ok(helper) = serde_json::from_str::<CleanReport>(&json) {
                                        report.merge(helper);
                                    }
                                }
                                let _ = std::fs::remove_file(path);
                            }
                        } else {
                            report
                                .notes
                                .push("Kategori administrator dilewati (izin ditolak).".into());
                        }
                    }
                }
                let _ = tx.send(report);
            })
            .expect("spawn clean thread");
    }
}

fn push_history(h: &mut VecDeque<f32>, v: f32) {
    if h.len() >= 60 {
        h.pop_front();
    }
    h.push_back(v.clamp(0.0, 100.0));
}

impl eframe::App for FerraTuneApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();
        if self.config.auto_update_check
            && self.update_rx.is_none()
            && self.update_status.is_none()
            && !self.checking_update
        {
            self.start_update_check();
        }
        crate::platform::install_close_to_tray();
        crate::platform::CLOSE_TO_TRAY.store(
            self.config.minimize_to_tray,
            std::sync::atomic::Ordering::Relaxed,
        );
        if let Some(rx) = &self.apps_rx {
            if let Ok(apps) = rx.try_recv() {
                self.apps = Some(apps);
            }
        }
        if let Some(rx) = &self.remnant_rx {
            if let Ok((name, remnants)) = rx.try_recv() {
                self.uninstalling = false;
                self.remnant_selected = remnants.iter().map(|r| r.label.clone()).collect();
                self.remnants = Some((name, remnants));
                self.apps = None;
            }
        }
        self.boost_tick();
        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        // Close button -> minimize to tray (when enabled).
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && !self.hidden_to_tray {
            #[cfg(windows)]
            if self.config.minimize_to_tray && self.tray.is_some() {
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                // Minimize instead of hide: a hidden window stops the
                // UI loop, which breaks tray actions and re-showing.
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            match tray.poll() {
                Some(crate::tray::TrayAction::Show) => {
                    self.hidden_to_tray = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                    crate::platform::show_main_window();
                }
                Some(crate::tray::TrayAction::Quit) => {
                    boost::request_quit();
                    crate::platform::ALLOW_CLOSE.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.quitting = true;
                    self.config.save();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                None => {}
            }
        }

        paint_background(ui, &self.bg);

        egui::Panel::top("status_bar")
            .exact_size(46.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 18,
                right: 18,
                top: 10,
                bottom: 4,
            }))
            .show(ui, |ui| self.status_bar(ui));

        egui::Panel::bottom("command_bar")
            .exact_size(58.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 18,
                right: 18,
                top: 6,
                bottom: 12,
            }))
            .show(ui, |ui| self.command_bar(ui));

        egui::Panel::left("rail")
            .exact_size(96.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 14,
                right: 6,
                top: 6,
                bottom: 6,
            }))
            .show(ui, |ui| self.rail(ui));

        if ui.available_width() > 980.0 {
            egui::Panel::right("telemetry")
                .exact_size(220.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().inner_margin(egui::Margin {
                    left: 6,
                    right: 14,
                    top: 6,
                    bottom: 6,
                }))
                .show(ui, |ui| self.telemetry(ui));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 14,
                right: 14,
                top: 10,
                bottom: 10,
            }))
            .show(ui, |ui| {
                if self.config.tab == 1 {
                    // Cleaner keeps its header frozen; only results scroll.
                    self.cleaner_tab(ui);
                } else if self.config.tab == 2 {
                    self.startup_tab(ui);
                } else if self.config.tab == 3 {
                    self.boost_tab(ui);
                } else if self.config.tab == 4 {
                    self.renaccel_tab(ui);
                } else if self.config.tab == 5 {
                    self.voicemixer_tab(ui);
                } else if self.config.tab == 6 {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.keyremapper_tab(ui);
                    });
                } else if self.config.tab == 7 {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.soundboard_tab(ui);
                    });
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| match self.config.tab {
                        0 => self.dashboard(ui),
                        8 => self.settings(ui),
                        tab => placeholder(ui, TABS[tab.min(8)]),
                    });
                }
            });
    }
}

fn paint_background(ui: &egui::Ui, bg: &Option<TextureHandle>) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::BG);
    if let Some(tex) = bg {
        // Cover-fit the artwork, character stays on the right.
        let img_ratio = 1600.0 / 900.0;
        let rect_ratio = rect.width() / rect.height();
        let uv = if rect_ratio > img_ratio {
            let h = img_ratio / rect_ratio;
            egui::Rect::from_min_max(
                egui::pos2(0.0, (1.0 - h) / 2.0),
                egui::pos2(1.0, (1.0 + h) / 2.0),
            )
        } else {
            let w = rect_ratio / img_ratio;
            egui::Rect::from_min_max(egui::pos2(1.0 - w, 0.0), egui::pos2(1.0, 1.0))
        };
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    }
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(11, 18, 32, 70));
}

impl FerraTuneApp {
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("FERRATUNE")
                    .size(15.0)
                    .strong()
                    .color(theme::TEXT),
            );
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 7.0, theme::ACCENT);
            ui.add_space(14.0);
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, theme::ACCENT);
            ui.label(
                RichText::new(if self.boost_active {
                    "BOOST AKTIF"
                } else if self.config.auto_boost {
                    "SIAGA — MENUNGGU VALORANT"
                } else {
                    "AUTO BOOST NONAKTIF"
                })
                .small()
                .color(theme::TEXT_DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(snap) = &self.snap {
                    ui.label(
                        RichText::new(format!("Menyala {}", fmt_uptime(snap.uptime_secs)))
                            .small()
                            .color(theme::TEXT_DIM),
                    );
                }
            });
        });
    }

    fn command_bar(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(16, 28, 51, 150))
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(127, 212, 255, 90),
            ))
            .corner_radius(egui::CornerRadius::same(16))
            .inner_margin(egui::Margin {
                left: 14,
                right: 14,
                top: 8,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    theme::snowflake(ui.painter(), rect.center(), 7.0, theme::ACCENT);
                    let hint = if self.command_reply.is_empty() {
                        "Ketik perintah: mode kuliah, bersihkan ram, cek pembaruan…"
                    } else {
                        &self.command_reply.clone()
                    };
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.command_text)
                            .hint_text(hint)
                            .desired_width(ui.available_width() - 70.0)
                            .frame(egui::Frame::NONE),
                    );
                    if ui.input(|i| i.key_pressed(egui::Key::K) && i.modifiers.ctrl) {
                        edit.request_focus();
                    }
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let cmd = std::mem::take(&mut self.command_text);
                        self.run_command(&cmd);
                        edit.request_focus();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Ctrl+K")
                                .small()
                                .strong()
                                .color(theme::ACCENT),
                        );
                    });
                });
            });
    }

    /// Yukino glass capsule rail: portrait medallion on top, squircle
    /// module icons below, active one glowing with an indicator line.
    fn rail(&mut self, ui: &mut egui::Ui) {
        theme::glass_panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                if let Some(p) = &self.portrait {
                    let resp = ui.add(
                        egui::Image::new(p)
                            .fit_to_exact_size(Vec2::splat(52.0))
                            .corner_radius(26),
                    );
                    ui.painter().circle_stroke(
                        resp.rect.center(),
                        27.0,
                        Stroke::new(1.5, theme::ACCENT),
                    );
                }
                ui.label(RichText::new("YUKINO").size(9.0).color(theme::TEXT_DIM));
                let (line, _) = ui.allocate_exact_size(Vec2::new(30.0, 3.0), egui::Sense::hover());
                ui.painter().rect_filled(line, 1.5, theme::RIBBON);
            });
            ui.add_space(10.0);
            for (i, name) in TABS.iter().enumerate() {
                let selected = self.config.tab == i;
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 52.0),
                    egui::Sense::click(),
                );
                let painter = ui.painter();
                let tile = egui::Rect::from_center_size(rect.center(), Vec2::splat(44.0));
                if selected {
                    painter.rect_filled(
                        tile,
                        14.0,
                        Color32::from_rgba_unmultiplied(127, 212, 255, 72),
                    );
                    painter.rect_stroke(
                        tile,
                        14.0,
                        Stroke::new(1.5, theme::ACCENT),
                        egui::StrokeKind::Inside,
                    );
                    let bar = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 1.0, rect.center().y - 13.0),
                        Vec2::new(3.0, 26.0),
                    );
                    painter.rect_filled(bar, 1.5, theme::ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(
                        tile,
                        14.0,
                        Color32::from_rgba_unmultiplied(127, 212, 255, 28),
                    );
                }
                draw_module_icon(
                    painter,
                    rect.center(),
                    i,
                    if selected {
                        theme::TEXT
                    } else {
                        theme::TEXT_DIM
                    },
                );
                let response = response.on_hover_text(*name);
                if response.clicked() && self.config.tab != i {
                    self.config.tab = i;
                    self.config.save();
                }
                ui.add_space(2.0);
            }
        });
    }

    fn telemetry(&mut self, ui: &mut egui::Ui) {
        theme::glass_panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("TELEMETRI")
                    .small()
                    .strong()
                    .color(theme::TEXT_DIM),
            );
            ui.add_space(8.0);
            let Some(snap) = self.snap.clone() else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Membaca…").small().color(theme::TEXT_DIM));
                });
                return;
            };
            telemetry_row(
                ui,
                "CPU",
                &format!("{:.0}%", snap.cpu_usage),
                &self.cpu_history,
            );
            ui.add_space(8.0);
            let ram_pct = pct(snap.mem_used, snap.mem_total);
            telemetry_row(ui, "RAM", &format!("{ram_pct:.0}%"), &self.ram_history);
            ui.label(
                RichText::new(format!(
                    "{} dari {}",
                    fmt_bytes(snap.mem_used),
                    fmt_bytes(snap.mem_total)
                ))
                .small()
                .color(theme::TEXT_DIM),
            );
            ui.add_space(10.0);
            if let Some(d) = snap.disks.iter().find(|d| !d.removable) {
                let used = 100.0 - pct(d.available, d.total);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("DISK {}", d.mount))
                            .small()
                            .color(theme::TEXT_DIM),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{used:.0}%"))
                                .strong()
                                .color(theme::ACCENT),
                        );
                    });
                });
                bar(ui, used);
                ui.label(
                    RichText::new(format!("bebas {}", fmt_bytes(d.available)))
                        .small()
                        .color(theme::TEXT_DIM),
                );
            }
            ui.add_space(12.0);
            ui.label(RichText::new("MODE").small().color(theme::TEXT_DIM));
            ui.label(
                RichText::new(if snap.elevated {
                    "Administrator"
                } else {
                    "Pengguna biasa"
                })
                .strong()
                .color(theme::ACCENT),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("AUTO BOOST").small().color(theme::TEXT_DIM));
            ui.label(
                RichText::new(if self.boost_active {
                    "Boost aktif"
                } else if self.config.auto_boost {
                    "Siaga"
                } else {
                    "Nonaktif"
                })
                .color(theme::TEXT),
            );
        });
    }

    fn run_command(&mut self, input: &str) {
        match parse_command(input) {
            Command::Profile(id, name) => {
                boost::request_profile(id);
                self.command_reply = format!("Siap, {name} dinyalakan.");
            }
            Command::CleanRam => {
                self.spawn_ram_job(|| {
                    let ok = boost::full_ram_clean();
                    RamEvent::Status(if ok {
                        "Pembersihan RAM penuh selesai.".to_string()
                    } else {
                        "Pembersihan RAM penuh gagal; jalankan sebagai administrator.".to_string()
                    })
                });
                self.command_reply = "Membersihkan RAM penuh…".into();
            }
            Command::CheckUpdate => {
                self.config.tab = 7;
                self.config.save();
                self.start_update_check();
                self.command_reply = "Memeriksa pembaruan di Pengaturan…".into();
            }
            Command::OpenTab(tab, name) => {
                self.config.tab = tab;
                self.config.save();
                self.command_reply = format!("Membuka {name}.");
            }
            Command::Score => {
                self.config.tab = 0;
                self.config.save();
                self.score_expanded = true;
                self.command_reply = "Rincian Skor Kesehatan dibuka di Dashboard.".into();
            }
            Command::Unknown => {
                self.command_reply =
                    "Belum paham. Coba: mode valorant/kuliah/santai, bersihkan ram, cek pembaruan, buka cleaner, skor."
                        .into();
            }
        }
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Dashboard").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        let Some(snap) = self.snap.clone() else {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Membaca kondisi laptop…").color(theme::TEXT_DIM));
            });
            return;
        };
        ui.label(
            RichText::new(format!("Menyala {}", fmt_uptime(snap.uptime_secs)))
                .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);

        // Skor Kesehatan: arc-reactor core + transparent deductions.
        let health = crate::health::evaluate(&snap, &self.cpu_history);
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(168.0), egui::Sense::click());
                draw_arc_core(ui, rect, health.score);
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Klik untuk rincian skor")
                    .clicked()
                {
                    self.score_expanded = !self.score_expanded;
                }
                ui.label(
                    RichText::new("SKOR KESEHATAN")
                        .small()
                        .strong()
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(6.0);
                let boost_label = if self.boost_active {
                    "BOOST AKTIF"
                } else {
                    "BOOST"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(boost_label).strong().color(theme::TEXT))
                            .min_size(Vec2::new(150.0, 36.0))
                            .corner_radius(18),
                    )
                    .clicked()
                {
                    self.config.tab = 3;
                    self.config.save();
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "RAM {:.0}% · {} rekomendasi menunggu",
                        pct(snap.mem_used, snap.mem_total),
                        health.deductions.len()
                    ))
                    .small()
                    .color(theme::TEXT_DIM),
                );
            });
            if self.score_expanded {
                ui.add_space(8.0);
                if health.deductions.is_empty() {
                    ui.label(
                        RichText::new("Tidak ada pengurang. Sistem optimal.").color(theme::ACCENT),
                    );
                }
                for d in &health.deductions {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("-{}", d.points))
                                .strong()
                                .color(theme::WARN),
                        );
                        ui.label(RichText::new(&d.reason).color(theme::TEXT));
                        if let (Some(tab), Some(action)) = (d.tab, d.action) {
                            if ui.small_button(action).clicked() {
                                self.config.tab = tab;
                                self.config.save();
                            }
                        }
                    });
                }
            }
        });
        ui.add_space(10.0);

        // Scenario profiles: automatic by trigger app, manual buttons too.
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PROFIL SKENARIO")
                        .small()
                        .strong()
                        .color(theme::TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .checkbox(&mut self.config.profiles_auto, "Profil Otomatis")
                        .changed()
                    {
                        self.config.save();
                    }
                });
            });
            ui.add_space(6.0);
            let active = boost::PROFILE_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
            ui.horizontal(|ui| {
                for (id, label) in [(1u8, "Mode Valorant"), (2, "Mode Kuliah"), (3, "Mode Santai")] {
                    let is_active = active == id || (id == 3 && active == 0);
                    let text = if is_active {
                        RichText::new(label).strong().color(theme::ACCENT)
                    } else {
                        RichText::new(label).color(theme::TEXT)
                    };
                    if ui
                        .add(
                            egui::Button::new(text)
                                .min_size(Vec2::new(140.0, 36.0))
                                .corner_radius(18),
                        )
                        .clicked()
                    {
                        boost::request_profile(id);
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(match active {
                    1 => "Aktif: Mode Valorant. Power plan performa diterapkan.",
                    2 => "Aktif: Mode Kuliah. Power plan performa diterapkan.",
                    _ => "Aktif: Mode Santai. Valorant, Revit, atau SketchUp terbuka akan menyalakan profilnya bila Profil Otomatis menyala.",
                })
                .small()
                .color(theme::TEXT_DIM),
            );
        });
        ui.add_space(10.0);

        let width = ui.available_width();
        let cols = if width > 760.0 { 2 } else { 1 };
        let card_w = (width - 10.0 * (cols as f32 - 1.0)) / cols as f32;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(card_w, 190.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    stat_card(
                        ui,
                        "CPU",
                        &format!("{:.0}%", snap.cpu_usage),
                        &snap.cpu_brand,
                        &format!("{} core / {} thread", snap.cpu_cores, snap.cpu_threads),
                        &self.cpu_history,
                    );
                },
            );
            if cols == 2 {
                let ram_pct = pct(snap.mem_used, snap.mem_total);
                ui.allocate_ui_with_layout(
                    Vec2::new(card_w, 190.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        stat_card(
                            ui,
                            "RAM",
                            &format!("{ram_pct:.0}%"),
                            &format!(
                                "{} dari {}",
                                fmt_bytes(snap.mem_used),
                                fmt_bytes(snap.mem_total)
                            ),
                            &format!("Tersedia {}", fmt_bytes(snap.mem_available)),
                            &self.ram_history,
                        );
                    },
                );
            }
        });
        ui.add_space(10.0);
        if cols == 1 {
            let ram_pct = pct(snap.mem_used, snap.mem_total);
            stat_card(
                ui,
                "RAM",
                &format!("{ram_pct:.0}%"),
                &format!(
                    "{} dari {}",
                    fmt_bytes(snap.mem_used),
                    fmt_bytes(snap.mem_total)
                ),
                &format!("Tersedia {}", fmt_bytes(snap.mem_available)),
                &self.ram_history,
            );
            ui.add_space(10.0);
        }

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(card_w, 190.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| disk_card(ui, &snap),
            );
            if cols == 2 {
                ui.allocate_ui_with_layout(
                    Vec2::new(card_w, 190.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| gpu_card(ui, &snap),
                );
            }
        });
        if cols == 1 {
            ui.add_space(10.0);
            gpu_card(ui, &snap);
        }
        ui.add_space(10.0);

        // Heaviest apps: collapsible, closed by default, state remembered.
        theme::glass_card().show(ui, |ui| {
            let label = if self.config.processes_expanded {
                "–  Aplikasi terberat"
            } else {
                "+  Aplikasi terberat"
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(label).strong().color(theme::TEXT))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                self.config.processes_expanded = !self.config.processes_expanded;
                self.config.save();
            }
            if self.config.processes_expanded {
                ui.add_space(6.0);
                for p in &snap.top_processes {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&p.name).color(theme::TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(fmt_bytes(p.memory))
                                    .color(theme::ACCENT)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(format!("CPU {:.0}%", p.cpu))
                                    .small()
                                    .color(theme::TEXT_DIM),
                            );
                        });
                    });
                }
                ui.label(
                    RichText::new(
                        "Menutup aplikasi berat sebelum bermain membebaskan RAM untuk game.",
                    )
                    .small()
                    .color(theme::TEXT_DIM),
                );
            }
        });
    }

    fn cleaner_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cleaner").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        ui.label(
            RichText::new(
                "Pindai dulu, lihat pratinjaunya, baru bersihkan yang kamu centang. \
                 Tidak ada penghapusan diam-diam.",
            )
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.cleaner_subtab == 0, "Pembersih")
                .clicked()
            {
                self.cleaner_subtab = 0;
            }
            if ui
                .selectable_label(self.cleaner_subtab == 1, "Analisis Ruang Disk")
                .clicked()
            {
                self.cleaner_subtab = 1;
            }
            if ui
                .selectable_label(self.cleaner_subtab == 2, "Deep Uninstaller")
                .clicked()
            {
                self.cleaner_subtab = 2;
            }
        });
        ui.add_space(8.0);
        if self.cleaner_subtab == 1 {
            self.disk_analysis_tab(ui);
            return;
        }
        if self.cleaner_subtab == 2 {
            self.uninstaller_tab(ui);
            return;
        }

        let selected = self.selected_categories();
        let selected_bytes: u64 = selected
            .iter()
            .filter_map(|id| self.cleaner_scans.get(id))
            .map(|s| s.total_bytes)
            .sum();

        ui.horizontal(|ui| {
            if self.scanning {
                ui.spinner();
                ui.label(RichText::new("Memindai…").color(theme::TEXT));
                if ui.button("Batal").clicked() {
                    self.scan_cancel.store(true, Ordering::Relaxed);
                }
            } else if ui
                .add_enabled(!self.cleaning, egui::Button::new("Pindai"))
                .clicked()
            {
                self.start_scan();
            }
            if self.cleaning {
                ui.spinner();
                ui.label(RichText::new("Membersihkan…").color(theme::TEXT));
            } else if self.scanned {
                let label = format!(
                    "Bersihkan {} (perkiraan {})",
                    selected.len(),
                    fmt_bytes(selected_bytes)
                );
                if ui
                    .add_enabled(!selected.is_empty(), egui::Button::new(label))
                    .clicked()
                {
                    self.confirm_clean = true;
                }
            }
        });
        ui.checkbox(
            &mut self.include_recent_temp,
            "Termasuk berkas sementara yang baru (kurang dari 24 jam)",
        );
        ui.label(
            RichText::new(
                "Berlaku pada pindaian berikutnya. Berkas yang sedang dipakai tetap dilewati.",
            )
            .small()
            .color(theme::TEXT_DIM),
        );
        ui.add_space(10.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
        if let Some(report) = &self.clean_report {
            theme::glass_card().show(ui, |ui| {
                ui.label(RichText::new("Selesai").strong().color(theme::ACCENT));
                ui.label(
                    RichText::new(format!(
                        "Terbebaskan {} dari {} berkas. {} berkas dilewati (sedang dipakai/dikunci).",
                        fmt_bytes(report.freed_bytes),
                        report.deleted_files,
                        report.skipped_files
                    ))
                    .color(theme::TEXT),
                );
                for note in &report.notes {
                    ui.label(RichText::new(note).small().color(theme::WARN));
                }
            });
            ui.add_space(10.0);
        }

        if self.confirm_clean {
            theme::glass_card().show(ui, |ui| {
                ui.label(
                    RichText::new("Yakin membersihkan kategori ini?")
                        .strong()
                        .color(theme::TEXT),
                );
                for id in &selected {
                    if let Some(cat) = cleaner::categories().iter().find(|c| c.id == id.as_str()) {
                        let size = self
                            .cleaner_scans
                            .get(id)
                            .map(|s| fmt_bytes(s.total_bytes))
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(format!("• {} — perkiraan {}", cat.name, size))
                                .color(theme::TEXT_DIM),
                        );
                    }
                }
                if selected.iter().any(|id| id == "recycle_bin") {
                    ui.label(
                        RichText::new("Recycle Bin yang dikosongkan tidak bisa dikembalikan.")
                            .color(theme::WARN),
                    );
                }
                ui.horizontal(|ui| {
                    if ui.button("Ya, bersihkan").clicked() {
                        self.start_clean();
                    }
                    if ui.button("Batal").clicked() {
                        self.confirm_clean = false;
                    }
                });
            });
            ui.add_space(10.0);
        }

        if !self.scanned && !self.scanning && self.clean_report.is_none() {
            theme::glass_card().show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Klik Pindai untuk melihat berkas sementara, cache, dan laporan \
                         error yang bisa dibersihkan dengan aman.",
                    )
                    .color(theme::TEXT_DIM),
                );
            });
            return;
        }

        for cat in if self.scanned || self.scanning {
            cleaner::categories()
        } else {
            Vec::new()
        } {
            let scan = self.cleaner_scans.get(cat.id);
            theme::glass_card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut checked = self.cleaner_checked.get(cat.id).copied().unwrap_or(false);
                    if ui.checkbox(&mut checked, "").changed() {
                        self.cleaner_checked.insert(cat.id.to_string(), checked);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(cat.name).strong().color(theme::TEXT));
                            if cat.admin {
                                ui.label(
                                    RichText::new("administrator").small().color(theme::ACCENT),
                                );
                            }
                        });
                        ui.label(
                            RichText::new(cat.description)
                                .small()
                                .color(theme::TEXT_DIM),
                        );
                    });
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| match scan {
                            Some(s) => {
                                ui.label(
                                    RichText::new(fmt_bytes(s.total_bytes))
                                        .strong()
                                        .color(theme::ACCENT),
                                );
                                ui.label(
                                    RichText::new(format!("{} berkas", s.file_count))
                                        .small()
                                        .color(theme::TEXT_DIM),
                                );
                            }
                            None => {
                                ui.spinner();
                            }
                        },
                    );
                });
                if let Some(s) = scan {
                    if !s.files.is_empty() {
                        let expanded = self.cleaner_expanded.contains(cat.id);
                        let label = if expanded {
                            "–  Sembunyikan berkas"
                        } else {
                            "+  Lihat berkas"
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).small().color(theme::TEXT_DIM),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            if expanded {
                                self.cleaner_expanded.remove(cat.id);
                            } else {
                                self.cleaner_expanded.insert(cat.id.to_string());
                            }
                        }
                        if expanded {
                            for (path, size) in s.files.iter().take(30) {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(path.display().to_string())
                                            .small()
                                            .color(theme::TEXT_DIM),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(fmt_bytes(*size))
                                                    .small()
                                                    .color(theme::TEXT_DIM),
                                            );
                                        },
                                    );
                                });
                            }
                            if s.files.len() > 30 {
                                ui.label(
                                    RichText::new(format!(
                                        "…dan {} berkas lainnya",
                                        s.files.len() - 30
                                    ))
                                    .small()
                                    .color(theme::TEXT_DIM),
                                );
                            }
                        }
                    }
                }
            });
            ui.add_space(8.0);
        }

        // Cleaner disk lain
        ui.add_space(6.0);
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Cleaner disk lain").strong().color(theme::TEXT));
            ui.label(
                RichText::new(
                    "Untuk drive selain sistem: Recycle Bin drive itu dan sampah umum \
                     (Thumbs.db, berkas .tmp lebih dari 7 hari). Drive hanya disentuh \
                     setelah kamu memilih dan mengonfirmasi.",
                )
                .small()
                .color(theme::TEXT_DIM),
            );
            let drives: Vec<String> = self
                .snap
                .as_ref()
                .map(|s| s.disks.iter().map(|d| d.mount.clone()).collect())
                .unwrap_or_default();
            ui.horizontal(|ui| {
                for drive in &drives {
                    let selected = self.drive_selected.as_deref() == Some(drive.as_str());
                    if ui.selectable_label(selected, drive).clicked() {
                        self.drive_selected = Some(drive.clone());
                        self.drive_junk = None;
                        self.drive_report = None;
                    }
                }
            });
            ui.horizontal(|ui| {
                if self.drive_scanning {
                    ui.spinner();
                    ui.label(RichText::new("Memindai drive…").color(theme::TEXT));
                    if ui.button("Batal").clicked() {
                        self.drive_cancel.store(true, Ordering::Relaxed);
                    }
                } else if ui
                    .add_enabled(self.drive_selected.is_some(), egui::Button::new("Pindai drive"))
                    .clicked()
                {
                    if let Some(drive) = self.drive_selected.clone() {
                        self.drive_scanning = true;
                        self.drive_junk = None;
                        self.drive_report = None;
                        self.drive_cancel = Arc::new(AtomicBool::new(false));
                        let cancel = self.drive_cancel.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.drive_rx = Some(rx);
                        std::thread::Builder::new()
                            .name("ferratune-drive-scan".into())
                            .spawn(move || {
                                let root = std::path::PathBuf::from(&drive);
                                let junk = cleaner::scan_drive_junk(&root, &cancel);
                                let recycle =
                                    crate::platform::recycle_bin_size_drive(Some(&drive));
                                let _ = tx.send((drive, junk, recycle));
                            })
                            .expect("spawn drive scan");
                    }
                }
            });
            if let Some(report) = &self.drive_report {
                ui.label(
                    RichText::new(format!(
                        "Selesai: terbebaskan {} dari {} berkas, {} dilewati.",
                        fmt_bytes(report.freed_bytes),
                        report.deleted_files,
                        report.skipped_files
                    ))
                    .color(theme::ACCENT),
                );
            }
            if let Some((drive, junk, recycle)) = self.drive_junk.clone() {
                let junk_bytes: u64 = junk.iter().map(|(_, s)| s).sum();
                ui.label(
                    RichText::new(format!(
                        "{}: sampah umum {} berkas (perkiraan {}), Recycle Bin {} berkas (perkiraan {})",
                        drive,
                        junk.len(),
                        fmt_bytes(junk_bytes),
                        recycle.1,
                        fmt_bytes(recycle.0)
                    ))
                    .color(theme::TEXT),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!junk.is_empty(), egui::Button::new("Hapus sampah umum"))
                        .clicked()
                    {
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.drive_clean_rx = Some(rx);
                        let root = std::path::PathBuf::from(&drive);
                        std::thread::Builder::new()
                            .name("ferratune-drive-clean".into())
                            .spawn(move || {
                                let _ = tx.send(cleaner::delete_drive_junk(&root, &junk));
                            })
                            .expect("spawn drive clean");
                    }
                    if ui
                        .add_enabled(recycle.1 > 0, egui::Button::new("Kosongkan Recycle Bin drive ini"))
                        .clicked()
                    {
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.drive_clean_rx = Some(rx);
                        let drive2 = drive.clone();
                        let (bytes, count) = recycle;
                        std::thread::Builder::new()
                            .name("ferratune-drive-recycle".into())
                            .spawn(move || {
                                let mut report = CleanReport::default();
                                if crate::platform::empty_recycle_bin_drive(&drive2) {
                                    report.freed_bytes = bytes;
                                    report.deleted_files = count;
                                } else {
                                    report.notes.push("Recycle Bin gagal dikosongkan.".into());
                                }
                                let _ = tx.send(report);
                            })
                            .expect("spawn drive recycle");
                    }
                });
            }
        });
        });
    }

    fn disk_analysis_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(
                "Pilih drive untuk melihat folder dan berkas terbesar. Pemindaian hanya \
                 membaca; berkas yang kamu hapus dari sini masuk Recycle Bin, bukan hilang permanen.",
            )
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        let drives: Vec<String> = self
            .snap
            .as_ref()
            .map(|s| s.disks.iter().map(|d| d.mount.clone()).collect())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            for drive in &drives {
                let selected = self.drive_selected.as_deref() == Some(drive.as_str());
                if ui.selectable_label(selected, drive).clicked() {
                    self.drive_selected = Some(drive.clone());
                }
            }
            if self.analyzing {
                ui.spinner();
                ui.label(RichText::new("Menganalisis…").color(theme::TEXT));
                if ui.button("Batal").clicked() {
                    self.analysis_cancel.store(true, Ordering::Relaxed);
                }
            } else if ui
                .add_enabled(
                    self.drive_selected.is_some(),
                    egui::Button::new("Analisis drive"),
                )
                .clicked()
            {
                if let Some(drive) = self.drive_selected.clone() {
                    self.analyzing = true;
                    self.analysis = None;
                    self.analysis_cancel = Arc::new(AtomicBool::new(false));
                    let cancel = self.analysis_cancel.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.analysis_rx = Some(rx);
                    std::thread::Builder::new()
                        .name("ferratune-analysis".into())
                        .spawn(move || {
                            let root = std::path::PathBuf::from(&drive);
                            let _ = tx.send(cleaner::analyze_drive(&root, &cancel));
                        })
                        .expect("spawn analysis");
                }
            }
        });
        ui.add_space(10.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(path) = self.delete_confirm.clone() {
                theme::glass_card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!("Pindahkan ke Recycle Bin? {}", path.display()))
                            .color(theme::TEXT),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Ya, pindahkan").clicked() {
                            if crate::platform::move_to_recycle_bin(&path) {
                                log_line(&format!("Moved to Recycle Bin: {}", path.display()));
                                if let Some(a) = &mut self.analysis {
                                    a.largest_files.retain(|(p, _)| p != &path);
                                }
                            }
                            self.delete_confirm = None;
                        }
                        if ui.button("Batal").clicked() {
                            self.delete_confirm = None;
                        }
                    });
                });
                ui.add_space(10.0);
            }

            let Some(analysis) = self.analysis.clone() else {
                return;
            };
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!(
                        "{} — {} berkas, total {}",
                        analysis.root,
                        analysis.file_count,
                        fmt_bytes(analysis.total_bytes)
                    ))
                    .strong()
                    .color(theme::TEXT),
                );
                ui.add_space(6.0);
                let max = analysis
                    .top_folders
                    .first()
                    .map(|(_, b, _)| *b)
                    .unwrap_or(1);
                for (name, bytes, count) in &analysis.top_folders {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).color(theme::TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(fmt_bytes(*bytes))
                                    .strong()
                                    .color(theme::ACCENT),
                            );
                            ui.label(
                                RichText::new(format!("{count} berkas"))
                                    .small()
                                    .color(theme::TEXT_DIM),
                            );
                        });
                    });
                    let frac = *bytes as f32 / max as f32;
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width() * frac.max(0.02), 5.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rect, 2.5, theme::ACCENT);
                    ui.add_space(4.0);
                }
            });
            ui.add_space(10.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let largest_total: u64 = analysis.largest_files.iter().map(|(_, sz)| *sz).sum();
                ui.label(
                    RichText::new(format!(
                        "Berkas terbesar — {} berkas, total {}",
                        analysis.largest_files.len(),
                        fmt_bytes(largest_total)
                    ))
                    .strong()
                    .color(theme::TEXT),
                );
                for (path, size) in &analysis.largest_files {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    let protected = matches!(
                        name.as_str(),
                        "pagefile.sys" | "hiberfil.sys" | "swapfile.sys"
                    ) || path.to_string_lossy().contains("\\Recovery\\");
                    // Fixed columns: path | size | action, always aligned.
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 28.0),
                        egui::Sense::hover(),
                    );
                    let full = path.display().to_string();
                    let shown: String = if full.chars().count() > 76 {
                        let head: String = full.chars().take(36).collect();
                        let tail: String = full.chars().skip(full.chars().count() - 37).collect();
                        format!("{head}…{tail}")
                    } else {
                        full.clone()
                    };
                    let painter = ui.painter();
                    painter.text(
                        egui::pos2(rect.left(), rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        shown,
                        egui::FontId::proportional(13.0),
                        theme::TEXT_DIM,
                    );
                    painter.text(
                        egui::pos2(rect.right() - 132.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        fmt_bytes(*size),
                        egui::FontId::proportional(13.0),
                        theme::ACCENT,
                    );
                    let action_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.right() - 120.0, rect.center().y - 11.0),
                        Vec2::new(120.0, 22.0),
                    );
                    if protected {
                        painter.text(
                            action_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "berkas sistem",
                            egui::FontId::proportional(13.0),
                            theme::TEXT_DIM,
                        );
                    } else if ui
                        .put(action_rect, egui::Button::new("Ke Recycle Bin").small())
                        .on_hover_text(full)
                        .clicked()
                    {
                        self.delete_confirm = Some(path.clone());
                    }
                }
            });
        });
    }

    fn refresh_startup(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.startup_rx = Some(rx);
        std::thread::Builder::new()
            .name("ferratune-startup-list".into())
            .spawn(move || {
                let _ = tx.send(startup::list_entries());
            })
            .expect("spawn startup list");
    }

    fn apply_startup_toggles(&mut self, requests: Vec<ToggleRequest>) {
        if requests.is_empty() {
            return;
        }
        if let Some(entries) = &self.startup_entries {
            startup::backup_once(entries);
        }
        let elevated = self.snap.as_ref().map(|s| s.elevated).unwrap_or(false);
        let (admin, user): (Vec<_>, Vec<_>) = requests.into_iter().partition(|r| r.source.admin());
        let mut failed = 0usize;
        for req in &user {
            if !startup::apply_toggle(req) {
                failed += 1;
            }
            log_line(&format!(
                "Startup {}: {}",
                req.name,
                if req.enable { "enabled" } else { "disabled" }
            ));
        }
        if !admin.is_empty() {
            if elevated {
                for req in &admin {
                    if !startup::apply_toggle(req) {
                        failed += 1;
                    }
                    log_line(&format!(
                        "Startup {}: {}",
                        req.name,
                        if req.enable { "enabled" } else { "disabled" }
                    ));
                }
            } else {
                let path = crate::config::helper_startup_request_path();
                let written = path
                    .as_ref()
                    .and_then(|path| {
                        path.parent()
                            .map(|parent| std::fs::create_dir_all(parent).ok())
                            .and_then(|_| serde_json::to_string(&admin).ok())
                            .map(|json| std::fs::write(path, json).is_ok())
                    })
                    .unwrap_or(false);
                let ok = written && crate::platform::run_elevated("--helper-startup");
                if let Some(path) = &path {
                    let _ = std::fs::remove_file(path);
                }
                if !ok {
                    failed += admin.len();
                    self.startup_status =
                        Some("Entri sistem dilewati (izin administrator ditolak).".into());
                }
            }
        }
        if failed == 0 {
            self.startup_status =
                Some("Berhasil. Perubahan berlaku mulai Windows menyala berikutnya.".into());
        } else if self.startup_status.is_none() {
            self.startup_status = Some(format!("{failed} entri gagal diubah."));
        }
        self.refresh_startup();
    }

    fn startup_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Startup Manager")
                    .heading()
                    .color(theme::TEXT),
            );
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        ui.label(
            RichText::new(
                "Program yang jalan otomatis saat Windows menyala, terdeteksi dan \
                 terkategori otomatis. Mematikan di sini sama seperti di Task Manager \
                 dan selalu bisa dinyalakan lagi.",
            )
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        if self.startup_entries.is_none() && self.startup_rx.is_none() {
            self.refresh_startup();
        }
        let entries = self.startup_entries.clone().unwrap_or_default();
        let disable_selected: Vec<ToggleRequest> = entries
            .iter()
            .filter(|e| {
                e.enabled
                    && e.category() == StartupCategory::DisableOk
                    && self.startup_selected.contains(&e.key())
            })
            .map(|e| ToggleRequest {
                source: e.source,
                name: e.name.clone(),
                enable: false,
            })
            .collect();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("app_sort")
                .selected_text(["Nama A-Z", "Terbesar", "Terkecil"][self.app_sort as usize])
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app_sort, 0, "Nama A-Z");
                    ui.selectable_value(&mut self.app_sort, 1, "Terbesar");
                    ui.selectable_value(&mut self.app_sort, 2, "Terkecil");
                });
            egui::ComboBox::from_id_salt("app_filter")
                .selected_text(
                    ["Semua", "Bisa di-uninstall", "Terlindungi"][self.app_filter as usize],
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app_filter, 0, "Semua");
                    ui.selectable_value(&mut self.app_filter, 1, "Bisa di-uninstall");
                    ui.selectable_value(&mut self.app_filter, 2, "Terlindungi");
                });
            if ui.button("Muat ulang").clicked() {
                self.startup_status = None;
                self.refresh_startup();
            }
            if ui
                .add_enabled(
                    !disable_selected.is_empty(),
                    egui::Button::new(format!(
                        "Matikan semua yang boleh dimatikan ({} terpilih)",
                        disable_selected.len()
                    )),
                )
                .clicked()
            {
                self.startup_status = None;
                self.apply_startup_toggles(disable_selected.clone());
            }
            if let Some(status) = &self.startup_status {
                ui.label(RichText::new(status).color(theme::ACCENT));
            }
        });
        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.startup_entries.is_none() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Membaca entri startup…").color(theme::TEXT));
                });
                return;
            }
            for category in [
                StartupCategory::DisableOk,
                StartupCategory::Choice,
                StartupCategory::Keep,
            ] {
                let group: Vec<&StartupEntry> = entries
                    .iter()
                    .filter(|e| e.category() == category)
                    .collect();
                if group.is_empty() {
                    continue;
                }
                ui.label(
                    RichText::new(format!("{} ({})", category.title(), group.len()))
                        .strong()
                        .color(theme::ACCENT),
                );
                ui.add_space(4.0);
                for entry in group {
                    theme::glass_card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if category == StartupCategory::DisableOk && entry.enabled {
                                let mut checked = self.startup_selected.contains(&entry.key());
                                if ui.checkbox(&mut checked, "").changed() {
                                    if checked {
                                        self.startup_selected.insert(entry.key());
                                    } else {
                                        self.startup_selected.remove(&entry.key());
                                    }
                                }
                            }
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&entry.name).strong().color(theme::TEXT),
                                    );
                                    ui.label(
                                        RichText::new(entry.source.label())
                                            .small()
                                            .color(theme::TEXT_DIM),
                                    );
                                    if entry.source.admin() {
                                        ui.label(
                                            RichText::new("administrator")
                                                .small()
                                                .color(theme::ACCENT),
                                        );
                                    }
                                });
                                let cmd: String = if entry.command.chars().count() > 96 {
                                    let head: String = entry.command.chars().take(48).collect();
                                    let tail: String = entry
                                        .command
                                        .chars()
                                        .skip(entry.command.chars().count() - 45)
                                        .collect();
                                    format!("{head}…{tail}")
                                } else {
                                    entry.command.clone()
                                };
                                ui.label(RichText::new(cmd).small().color(theme::TEXT_DIM))
                                    .on_hover_text(&entry.command);
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = if entry.enabled { "Matikan" } else { "Nyalakan" };
                                    if ui.button(label).clicked() {
                                        self.startup_status = None;
                                        self.apply_startup_toggles(vec![ToggleRequest {
                                            source: entry.source,
                                            name: entry.name.clone(),
                                            enable: !entry.enabled,
                                        }]);
                                    }
                                    ui.label(
                                        RichText::new(if entry.enabled {
                                            "Aktif"
                                        } else {
                                            "Nonaktif"
                                        })
                                        .strong()
                                        .color(
                                            if entry.enabled {
                                                theme::ACCENT
                                            } else {
                                                theme::TEXT_DIM
                                            },
                                        ),
                                    );
                                },
                            );
                        });
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
            }
        });
    }

    fn boost_tick(&mut self) {
        let Some(snap) = self.snap.clone() else {
            return;
        };
        let _ = &snap;
        // Tray status about every 2 seconds.
        self.boost_tray_tick += 1;
        #[cfg(windows)]
        if self.boost_tray_tick.is_multiple_of(4) {
            if let Some(tray) = &self.tray {
                let pct = (snap.mem_used * 100)
                    .checked_div(snap.mem_total)
                    .unwrap_or(0);
                tray.set_status(&format!(
                    "FerraTune: {} | RAM {}% ({} / {})",
                    if self.boost_active {
                        "Boost aktif"
                    } else {
                        "Standby"
                    },
                    pct,
                    fmt_bytes(snap.mem_used),
                    fmt_bytes(snap.mem_total)
                ));
            }
        }
        self.boost_active = boost::BOOST_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
    }

    fn manual_standby(&mut self) {
        let notify = self.config.boost_notify;
        let (used, total, avail) = self
            .snap
            .as_ref()
            .map(|s| (s.mem_used, s.mem_total, s.mem_available))
            .unwrap_or((0, 0, 0));
        std::thread::spawn(move || {
            if boost::purge_standby() {
                let pct = (used * 100).checked_div(total).unwrap_or(0);
                boost::notify(
                    notify,
                    "Standby RAM Dibersihkan",
                    &format!("RAM terpakai {pct}% | Tersedia: {} MB.", avail / 1_048_576),
                );
            } else {
                boost::notify(
                    notify,
                    "Standby RAM gagal dibersihkan",
                    "Jalankan FerraTune sebagai administrator untuk aksi ini.",
                );
            }
        });
    }

    fn manual_cache(&mut self) {
        let notify = self.config.boost_notify;
        std::thread::spawn(move || {
            let (files, bytes) = boost::clean_caches(true);
            boost::notify(
                notify,
                "Cache Cleaner Selesai",
                &format!("{files} file dihapus ({} dibebaskan).", fmt_bytes(bytes)),
            );
        });
    }

    fn boost_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Valorant Boost").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        ui.label(
            RichText::new(
                "Persiapan otomatis saat Valorant dibuka, dikembalikan saat ditutup. \
                 FerraTune tidak menyentuh proses game dan bukan cheat.",
            )
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if self.boost_active {
                    "Status: Boost aktif"
                } else {
                    "Status: Standby"
                })
                .strong()
                .color(theme::ACCENT),
            );
            if ui.button("Bersihkan Standby RAM Sekarang").clicked() {
                self.manual_standby();
            }
            if ui.button("Bersihkan Cache Valorant & Shader").clicked() {
                self.manual_cache();
            }
        });
        ui.add_space(10.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Otomatis").strong().color(theme::TEXT));
                let mut changed = false;
                changed |= ui
                    .checkbox(&mut self.config.auto_boost, "Boost otomatis saat Valorant dibuka")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.config.boost_notify, "Notifikasi untuk setiap aksi")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.config.boost_auto_standby,
                        "Bersihkan standby RAM otomatis di atas 75% (jeda 180 detik)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(&mut self.config.boost_clean_webcache, "Bersihkan cache web Valorant")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.config.boost_clean_shader, "Bersihkan cache shader GPU")
                    .changed();
                if changed {
                    self.config.save();
                }
                ui.label(
                    RichText::new(
                        "Power plan performa dan timer 1 ms diterapkan selama bermain, \
                         lalu dikembalikan. Prioritas proses game tidak diubah.",
                    )
                    .small()
                    .color(theme::TEXT_DIM),
                );
            });
            ui.add_space(10.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Tutup aplikasi latar saat bermain")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new("Terdeteksi otomatis dari program yang sedang berjalan.")
                        .small()
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(4.0);
                let running: Vec<(String, u64)> = self
                    .snap
                    .as_ref()
                    .map(|s| {
                        s.all_processes
                            .iter()
                            .map(|p| (p.name.clone(), p.memory))
                            .collect()
                    })
                    .unwrap_or_default();
                for (exe, display) in boost::KNOWN_APPS {
                    let mem = running
                        .iter()
                        .find(|(n, _)| n.eq_ignore_ascii_case(exe))
                        .map(|(_, m)| *m);
                    let mut checked = self
                        .config
                        .boost_close_apps
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(exe));
                    let label = match mem {
                        Some(m) => format!("{display} — berjalan, {}", fmt_bytes(m)),
                        None => format!("{display} — tidak berjalan"),
                    };
                    if ui.checkbox(&mut checked, label).changed() {
                        if checked {
                            self.config.boost_close_apps.push(exe.to_string());
                        } else {
                            self.config
                                .boost_close_apps
                                .retain(|a| !a.eq_ignore_ascii_case(exe));
                        }
                        self.config.save();
                    }
                }
            });
            ui.add_space(10.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Mode Kuliah — aplikasi yang ditutup sopan")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new("Menyala otomatis saat Revit atau SketchUp terbuka. Kosong berarti tidak ada yang ditutup.")
                        .small()
                        .color(theme::TEXT_DIM),
                );
                ui.add_space(4.0);
                for (exe, display) in boost::KNOWN_APPS {
                    let mut checked = self
                        .config
                        .kuliah_close_apps
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(exe));
                    if ui.checkbox(&mut checked, display).changed() {
                        if checked {
                            self.config.kuliah_close_apps.push(exe.to_string());
                        } else {
                            self.config
                                .kuliah_close_apps
                                .retain(|a| !a.eq_ignore_ascii_case(exe));
                        }
                        self.config.save();
                    }
                }
            });
            ui.add_space(10.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("RAM & Service Optimizer")
                        .strong()
                        .color(theme::TEXT),
                );
                if let Some(snap) = &self.snap {
                    let pct = if snap.mem_total > 0 {
                        snap.mem_used as f64 * 100.0 / snap.mem_total as f64
                    } else {
                        0.0
                    };
                    ui.label(
                        RichText::new(format!(
                            "RAM Saat Ini: {} / {} ({:.1}%) | Tersedia: {}",
                            fmt_bytes(snap.mem_used),
                            fmt_bytes(snap.mem_total),
                            pct,
                            fmt_bytes(snap.mem_available)
                        ))
                        .color(theme::ACCENT),
                    );
                }
                ui.label(
                    RichText::new("Kandidat service pihak ketiga (Automatic) di luar whitelist:")
                        .color(theme::TEXT_DIM),
                );
                if self.ram_services_loaded
                    && self.ram_services.is_empty()
                    && !self.ram_busy
                {
                    ui.label(
                        RichText::new(
                            "[OK] Bersih! Tidak ada service pihak ketiga Automatic di luar whitelist.",
                        )
                        .color(theme::ACCENT),
                    );
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.ram_busy, egui::Button::new("Bersihkan RAM Penuh"))
                        .clicked()
                    {
                        self.spawn_ram_job(|| {
                            let ok = boost::full_ram_clean();
                            let msg = if ok {
                                "Pembersihan RAM penuh selesai.".to_string()
                            } else {
                                "Pembersihan RAM penuh gagal; jalankan sebagai administrator."
                                    .to_string()
                            };
                            crate::config::log_line(&format!("RAM penuh: {msg}"));
                            RamEvent::Status(msg)
                        });
                    }
                    if ui
                        .add_enabled(!self.ram_busy, egui::Button::new("Muat daftar service"))
                        .clicked()
                    {
                        self.spawn_ram_job(|| {
                            RamEvent::Services(String::new(), ram::list_candidates())
                        });
                    }
                    if ui
                        .add_enabled(
                            !self.ram_busy,
                            egui::Button::new("Pulihkan service dari backup"),
                        )
                        .clicked()
                    {
                        self.spawn_ram_job(|| {
                            let msg = ram::restore_services();
                            RamEvent::Services(msg, ram::list_candidates())
                        });
                    }
                    if self.ram_busy {
                        ui.spinner();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Memory Compression: {}",
                            self.ram_compression
                        ))
                        .color(theme::TEXT_DIM),
                    );
                    if ui
                        .add_enabled(!self.ram_busy, egui::Button::new("Periksa"))
                        .clicked()
                    {
                        self.spawn_ram_job(|| {
                            RamEvent::Compression(String::new(), ram::memory_compression())
                        });
                    }
                    if self.ram_compression == "Mati"
                        && ui
                            .add_enabled(!self.ram_busy, egui::Button::new("Aktifkan"))
                            .clicked()
                    {
                        self.spawn_ram_job(|| {
                            let msg = ram::enable_memory_compression();
                            RamEvent::Compression(msg, ram::memory_compression())
                        });
                    }
                });
                if !self.ram_status.is_empty() {
                    ui.label(RichText::new(&self.ram_status).color(theme::ACCENT));
                }
                if !self.ram_services.is_empty() {
                    egui::ScrollArea::vertical()
                        .max_height(240.0)
                        .id_salt("ram_services_scroll")
                        .show(ui, |ui| {
                            for (idx, svc) in self.ram_services.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if let Some(checked) =
                                        self.ram_service_checked.get_mut(idx)
                                    {
                                        ui.add_enabled(
                                            !self.ram_busy,
                                            egui::Checkbox::new(checked, ""),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} | {} | {:.1} MB",
                                            if svc.auto_safe {
                                                "[Rekomendasi]"
                                            } else {
                                                "[Opsional]"
                                            },
                                            svc.display_name,
                                            svc.state,
                                            svc.ram_mb
                                        ))
                                        .color(theme::TEXT),
                                    );
                                });
                            }
                        });
                    if ui
                        .add_enabled(
                            !self.ram_busy,
                            egui::Button::new("Ubah terpilih ke Manual & hentikan"),
                        )
                        .clicked()
                    {
                        let names: Vec<String> = self
                            .ram_services
                            .iter()
                            .zip(self.ram_service_checked.iter())
                            .filter(|(_, checked)| **checked)
                            .map(|(svc, _)| svc.name.clone())
                            .collect();
                        if names.is_empty() {
                            self.ram_status = "Tidak ada service terpilih.".to_string();
                        } else {
                            // Apply, then reload the real remaining
                            // candidates instead of assuming success.
                            self.spawn_ram_job(move || {
                                let msg = ram::apply_manual(&names);
                                RamEvent::Services(msg, ram::list_candidates())
                            });
                        }
                    }
                }
            });
            ui.add_space(10.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Rekomendasi").strong().color(theme::TEXT));
                for line in [
                    "RAM dual-channel adalah peningkatan terbesar untuk laptop ini; satu slot masih kosong.",
                    "Pakai kabel LAN atau Wi-Fi 5 GHz/ax untuk ping yang stabil; adaptermu mendukung Wi-Fi 6.",
                    "Di Pengaturan Windows > Sistem > Tampilan > Grafis, set Valorant ke Performa tinggi.",
                    "Aktifkan Game Mode Windows, matikan perekaman latar yang tidak dipakai.",
                    "Batasi FPS sedikit di bawah refresh rate layar agar frame time stabil.",
                ] {
                    ui.label(RichText::new(format!("• {line}")).color(theme::TEXT_DIM));
                }
            });
        });
    }

    fn uninstaller_tab(&mut self, ui: &mut egui::Ui) {
        if self.apps.is_none() && self.apps_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            self.apps_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(uninstaller::list_apps());
            });
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cari:").color(theme::TEXT));
            ui.text_edit_singleline(&mut self.app_search);
            egui::ComboBox::from_id_salt("app_sort")
                .selected_text(["Nama A-Z", "Terbesar", "Terkecil"][self.app_sort as usize])
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app_sort, 0, "Nama A-Z");
                    ui.selectable_value(&mut self.app_sort, 1, "Terbesar");
                    ui.selectable_value(&mut self.app_sort, 2, "Terkecil");
                });
            egui::ComboBox::from_id_salt("app_filter")
                .selected_text(
                    ["Semua", "Bisa di-uninstall", "Terlindungi"][self.app_filter as usize],
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app_filter, 0, "Semua");
                    ui.selectable_value(&mut self.app_filter, 1, "Bisa di-uninstall");
                    ui.selectable_value(&mut self.app_filter, 2, "Terlindungi");
                });
            if ui.button("Muat ulang").clicked() {
                self.apps = None;
                self.apps_rx = None;
                self.remnants = None;
                self.uninstall_status = None;
            }
            if self.uninstalling {
                ui.spinner();
                ui.label(RichText::new("Menjalankan uninstaller…").color(theme::TEXT));
            }
            if let Some(status) = &self.uninstall_status {
                ui.label(RichText::new(status).color(theme::ACCENT));
            }
        });
        ui.add_space(8.0);
        if let Some(app) = self.uninstall_confirm.clone() {
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Uninstall {}?", app.name))
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(
                        "Uninstaller resmi aplikasi akan dijalankan. Setelah selesai, \
                         FerraTune memindai sisa-sisanya untuk kamu periksa.",
                    )
                    .color(theme::TEXT_DIM),
                );
                ui.horizontal(|ui| {
                    if ui.button("Ya, uninstall").clicked() {
                        self.uninstall_confirm = None;
                        self.uninstalling = true;
                        self.remnants = None;
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.remnant_rx = Some(rx);
                        std::thread::spawn(move || {
                            uninstaller::run_uninstaller(&app.uninstall_string);
                            let remnants = uninstaller::scan_remnants(&app);
                            let _ = tx.send((app.name.clone(), remnants));
                        });
                    }
                    if ui.button("Batal").clicked() {
                        self.uninstall_confirm = None;
                    }
                });
            });
            ui.add_space(8.0);
        }
        if let Some((name, remnants)) = self.remnants.clone() {
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Sisa {name} ({})", remnants.len()))
                        .strong()
                        .color(theme::ACCENT),
                );
                if remnants.is_empty() {
                    ui.label(
                        RichText::new("Tidak ada sisa yang terdeteksi. Bersih.")
                            .color(theme::TEXT_DIM),
                    );
                }
                for remnant in &remnants {
                    let mut checked = self.remnant_selected.contains(&remnant.label);
                    let label = if remnant.kind == "registry" {
                        format!("Registry: {}", remnant.label)
                    } else {
                        format!("{} ({})", remnant.label, fmt_bytes(remnant.size_bytes))
                    };
                    if ui.checkbox(&mut checked, label).changed() {
                        if checked {
                            self.remnant_selected.insert(remnant.label.clone());
                        } else {
                            self.remnant_selected.remove(&remnant.label);
                        }
                    }
                }
                if !remnants.is_empty() {
                    ui.label(
                        RichText::new(
                            "Folder dipindah ke Recycle Bin. Registry dicadangkan dulu ke berkas .reg.",
                        )
                        .small()
                        .color(theme::TEXT_DIM),
                    );
                    let selected: Vec<Remnant> = remnants
                        .iter()
                        .filter(|r| self.remnant_selected.contains(&r.label))
                        .cloned()
                        .collect();
                    if ui
                        .add_enabled(
                            !selected.is_empty(),
                            egui::Button::new(format!(
                                "Bersihkan sisa terpilih ({})",
                                selected.len()
                            )),
                        )
                        .clicked()
                    {
                        let (done, failed) = uninstaller::purge_remnants(&selected);
                        self.uninstall_status = Some(format!(
                            "Sisa dibersihkan: {done}, gagal: {failed}."
                        ));
                        self.remnants = None;
                    }
                }
            });
            ui.add_space(8.0);
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            let Some(apps) = self.apps.clone() else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Membaca aplikasi terpasang…").color(theme::TEXT));
                });
                return;
            };
            let search = self.app_search.to_lowercase();
            let mut shown = 0;
            let mut shown_size_kb: u64 = 0;
            let mut sorted: Vec<&InstalledApp> = apps
                .iter()
                .filter(|a| {
                    (search.is_empty()
                        || a.name.to_lowercase().contains(&search)
                        || a.publisher.to_lowercase().contains(&search))
                        && (self.app_filter == 0
                            || (self.app_filter == 1 && !a.protected())
                            || (self.app_filter == 2 && a.protected()))
                })
                .collect();
            match self.app_sort {
                1 => sorted.sort_by_key(|a| std::cmp::Reverse(a.size_kb)),
                2 => sorted.sort_by_key(|a| a.size_kb),
                _ => sorted.sort_by_key(|a| a.name.to_lowercase()),
            }
            for app in sorted {
                shown += 1;
                shown_size_kb += app.size_kb;
                theme::glass_card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&app.name).strong().color(theme::TEXT));
                            ui.label(
                                RichText::new(format!(
                                    "{}{}{}",
                                    app.publisher,
                                    if app.size_kb > 0 {
                                        format!(" • {}", fmt_bytes(app.size_kb * 1024))
                                    } else {
                                        String::new()
                                    },
                                    if app.protected() {
                                        " • terlindungi"
                                    } else {
                                        ""
                                    }
                                ))
                                .small()
                                .color(theme::TEXT_DIM),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !app.protected() && !self.uninstalling,
                                    egui::Button::new("Uninstall"),
                                )
                                .clicked()
                            {
                                self.uninstall_confirm = Some(app.clone());
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new(format!(
                    "{shown} aplikasi • total ukuran tercatat {}",
                    fmt_bytes(shown_size_kb * 1024)
                ))
                .small()
                .color(theme::TEXT_DIM),
            );
        });
    }

    fn renaccel_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("RenAccel").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        let raw_dir = renaccel::detect_rawaccel_dir(&self.accel.raw_accel_dir);
        ui.label(
            RichText::new(match &raw_dir {
                Some(dir) => format!(
                    "RawAccel terdeteksi: {} • Profil aktif: {}",
                    dir.display(),
                    self.accel.active
                ),
                None => {
                    "RawAccel tidak terdeteksi. Isi folder RawAccel (berisi writer.exe) di bawah."
                        .to_string()
                }
            })
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        if self.accel_selected >= self.accel.profiles.len() {
            self.accel_selected = 0;
        }
        ui.horizontal(|ui| {
            let names: Vec<String> = self.accel.profiles.iter().map(|p| p.name.clone()).collect();
            egui::ComboBox::from_id_salt("accel_profile")
                .selected_text(names.get(self.accel_selected).cloned().unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.accel_selected, i, name);
                    }
                });
            if ui.button("Profil baru").clicked() {
                let p = AccelProfile {
                    name: format!("Profil {}", self.accel.profiles.len() + 1),
                    ..AccelProfile::default()
                };
                self.accel.profiles.push(p);
                self.accel_selected = self.accel.profiles.len() - 1;
                renaccel::save_store(&self.accel);
            }
            if ui.button("Duplikat").clicked() {
                let mut p = self.accel.profiles[self.accel_selected].clone();
                p.name = format!("{} (Copy)", p.name);
                self.accel.profiles.push(p);
                self.accel_selected = self.accel.profiles.len() - 1;
                renaccel::save_store(&self.accel);
            }
            if ui
                .add_enabled(self.accel.profiles.len() > 1, egui::Button::new("Hapus"))
                .clicked()
            {
                self.accel.profiles.remove(self.accel_selected);
                self.accel_selected = 0;
                renaccel::save_store(&self.accel);
            }
            if ui
                .add_enabled(raw_dir.is_some(), egui::Button::new("Terapkan profil"))
                .clicked()
            {
                renaccel::save_store(&self.accel);
                let name = self.accel.profiles[self.accel_selected].name.clone();
                let (ok, msg) = renaccel::apply_profile(&name);
                if ok {
                    self.accel.active = name;
                }
                self.accel_status = Some(msg);
            }
            if let Some(status) = &self.accel_status {
                ui.label(RichText::new(status).color(theme::ACCENT));
            }
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let idx = self.accel_selected;
            let mut changed = false;
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let p = &mut self.accel.profiles[idx];
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Nama profil").color(theme::TEXT));
                    changed |= ui.text_edit_singleline(&mut p.name).changed();
                    ui.label(RichText::new("Mode").color(theme::TEXT));
                    egui::ComboBox::from_id_salt("accel_mode")
                        .selected_text(p.mode.clone())
                        .show_ui(ui, |ui| {
                            for mode in [
                                "natural",
                                "synchronous",
                                "classic",
                                "power",
                                "jump",
                                "noaccel",
                            ] {
                                if ui
                                    .selectable_value(&mut p.mode, mode.to_string(), mode)
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                });
                // Curve graph
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 180.0),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(rect);
                painter.rect_filled(
                    rect,
                    12.0,
                    egui::Color32::from_rgba_unmultiplied(11, 18, 32, 160),
                );
                let max_x = 40.0f64;
                let max_y = 2.0f64;
                for i in 1..4 {
                    let y = rect.top() + rect.height() * i as f32 / 4.0;
                    painter.line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgba_unmultiplied(127, 212, 255, 40),
                        ),
                    );
                }
                let points: Vec<egui::Pos2> = (0..=80)
                    .map(|i| {
                        let x = max_x * i as f64 / 80.0;
                        let y = renaccel::eval_curve(p, x).clamp(0.0, max_y);
                        egui::pos2(
                            rect.left() + rect.width() * (x / max_x) as f32,
                            rect.bottom() - rect.height() * (y / max_y) as f32,
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    points,
                    egui::Stroke::new(2.0, theme::ACCENT),
                ));
                ui.label(
                    RichText::new(
                        "Sumbu X: kecepatan input (counts/ms) • Sumbu Y: pengali sensitivitas",
                    )
                    .small()
                    .color(theme::TEXT_DIM),
                );
                egui::Grid::new("accel_params_grid")
                    .num_columns(6)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        macro_rules! drag {
                            ($label:expr, $field:ident, $speed:expr) => {
                                ui.label(RichText::new($label).color(theme::TEXT));
                                changed |= ui
                                    .add(egui::DragValue::new(&mut p.$field).speed($speed))
                                    .changed();
                            };
                        }
                        drag!("Sens multiplier", sens_mult, 0.01);
                        drag!("Input offset", input_offset, 0.1);
                        drag!("Output offset", output_offset, 0.01);
                        ui.end_row();
                        drag!("Y/X ratio", yx_ratio, 0.01);
                        drag!("Rotasi (derajat)", rotation, 0.1);
                        ui.label(RichText::new("Gain Mode").color(theme::TEXT));
                        changed |= ui.checkbox(&mut p.gain, "").changed();
                        ui.end_row();
                        drag!("Domain X", domain_x, 0.05);
                        drag!("Domain Y", domain_y, 0.05);
                        drag!("Range X", range_x, 0.05);
                        ui.end_row();
                        drag!("Range Y", range_y, 0.05);
                        match p.mode.as_str() {
                            "natural" => {
                                drag!("Limit (batas atas)", limit, 0.05);
                                drag!("Decay rate", decay_rate, 0.01);
                                ui.end_row();
                            }
                            "synchronous" => {
                                drag!("Sync speed", sync_speed, 0.5);
                                drag!("Motivity", motivity, 0.05);
                                drag!("Gamma", gamma, 0.1);
                                ui.end_row();
                                drag!("Smooth", smooth, 0.05);
                            }
                            "classic" => {
                                drag!("Acceleration", acceleration, 0.001);
                                drag!("Exponent", exponent_classic, 0.1);
                                ui.end_row();
                                drag!("Cap X", cap_x, 1.0);
                                drag!("Cap Y", cap_y, 0.05);
                            }
                            "power" => {
                                drag!("Scale", scale, 0.05);
                                ui.end_row();
                                drag!("Exponent power", exponent_power, 0.01);
                                drag!("Cap X", cap_x, 1.0);
                                drag!("Cap Y", cap_y, 0.05);
                                ui.end_row();
                            }
                            "jump" => {
                                drag!("Jump speed (Cap X)", cap_x, 0.5);
                                drag!("Output (Cap Y)", cap_y, 0.05);
                                drag!("Smooth", smooth, 0.05);
                                ui.end_row();
                            }
                            _ => {}
                        }
                        ui.label(RichText::new("DPI").color(theme::TEXT));
                        changed |= ui.add(egui::DragValue::new(&mut p.dpi).speed(50)).changed();
                        ui.label(RichText::new("Polling rate").color(theme::TEXT));
                        changed |= ui
                            .add(egui::DragValue::new(&mut p.poll).speed(125))
                            .changed();
                    });
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Konverter sensitivitas Valorant")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Sens Valorant").color(theme::TEXT));
                    if ui
                        .add(egui::DragValue::new(&mut self.accel_valo_sens).speed(0.01))
                        .changed()
                    {
                        self.accel.valo_sens = self.accel_valo_sens;
                        renaccel::save_store(&self.accel);
                    }
                    let dpi = self.accel.profiles[idx].dpi as f64;
                    let edpi = dpi * self.accel_valo_sens;
                    let cm360 = if edpi > 0.0 {
                        360.0 * 2.54 / (edpi * 0.07)
                    } else {
                        0.0
                    };
                    ui.label(
                        RichText::new(format!("eDPI {edpi:.0} • {cm360:.1} cm/360"))
                            .color(theme::ACCENT),
                    );
                });
                egui::Grid::new("accel_converter_table")
                    .striped(true)
                    .show(ui, |ui| {
                        for head in ["Kecepatan", "Pengali", "Sens efektif", "cm/360"] {
                            ui.label(RichText::new(head).strong().color(theme::TEXT));
                        }
                        ui.end_row();
                        let profile = self.accel.profiles[idx].clone();
                        for speed in [2.0, 5.0, 10.0, 20.0, 40.0, 60.0] {
                            let mult = renaccel::eval_curve(&profile, speed);
                            let eff = self.accel_valo_sens * mult;
                            let edpi_eff = profile.dpi as f64 * eff;
                            let cm = if edpi_eff > 0.0 {
                                360.0 * 2.54 / (edpi_eff * 0.07)
                            } else {
                                0.0
                            };
                            ui.label(RichText::new(format!("{speed:.0} c/ms")).color(theme::TEXT));
                            ui.label(RichText::new(format!("{mult:.3}x")).color(theme::TEXT));
                            ui.label(RichText::new(format!("{eff:.3}")).color(theme::TEXT));
                            ui.label(RichText::new(format!("{cm:.1} cm")).color(theme::TEXT));
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Sens setara di DPI lain (rasa aim sama)")
                        .small()
                        .color(theme::TEXT_DIM),
                );
                ui.horizontal_wrapped(|ui| {
                    let dpi_now = self.accel.profiles[idx].dpi as f64;
                    for dpi in [400.0, 800.0, 1200.0, 1600.0, 3200.0] {
                        let sens_eq = if dpi > 0.0 {
                            self.accel_valo_sens * dpi_now / dpi
                        } else {
                            0.0
                        };
                        let label = format!("{dpi:.0} DPI = {sens_eq:.3}");
                        let text = if (dpi - dpi_now).abs() < 1.0 {
                            RichText::new(label).strong().color(theme::ACCENT)
                        } else {
                            RichText::new(label).color(theme::TEXT)
                        };
                        ui.label(text);
                        ui.label(RichText::new("•").color(theme::TEXT_DIM));
                    }
                });
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Area uji gerak mouse")
                        .strong()
                        .color(theme::TEXT),
                );
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 110.0),
                    egui::Sense::hover(),
                );
                ui.painter_at(rect).rect_stroke(
                    rect,
                    12.0,
                    egui::Stroke::new(1.0, theme::ACCENT),
                    egui::StrokeKind::Inside,
                );
                if response.hovered() {
                    if let Some(pos) = response.hover_pos() {
                        let now = ui.input(|i| i.time);
                        if let Some((last, last_time)) = self.accel_mouse_last {
                            let dt_ms = ((now - last_time) * 1000.0).max(1.0);
                            let dist = pos.distance(last) as f64;
                            self.accel_mouse_speed = dist / dt_ms;
                        }
                        self.accel_mouse_last = Some((pos, now));
                    }
                } else {
                    self.accel_mouse_last = None;
                    self.accel_mouse_speed = 0.0;
                }
                let mult = renaccel::eval_curve(&self.accel.profiles[idx], self.accel_mouse_speed);
                ui.painter_at(rect).text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!(
                        "Gerakkan mouse di area ini\nKecepatan: {:.1} counts/ms • Pengali: {:.3}x",
                        self.accel_mouse_speed, mult
                    ),
                    egui::FontId::proportional(14.0),
                    theme::TEXT,
                );
                ui.ctx().request_repaint();
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Pratinjau settings.json & log")
                        .strong()
                        .color(theme::TEXT),
                );
                ui.horizontal(|ui| {
                    if ui.button("Muat pratinjau settings.json").clicked() {
                        self.accel_preview = Some(match &raw_dir {
                            Some(dir) => std::fs::read_to_string(dir.join("settings.json"))
                                .unwrap_or_else(|e| {
                                    format!("Tidak bisa membaca settings.json: {e}")
                                }),
                            None => "RawAccel tidak terdeteksi.".to_string(),
                        });
                    }
                    if ui.button("Salin JSON").clicked() {
                        if self.accel_log_live {
                            let text = crate::config::read_log();
                            egui::ScrollArea::vertical()
                                .max_height(220.0)
                                .stick_to_bottom(true)
                                .id_salt("accel_log_live_scroll")
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&text)
                                            .monospace()
                                            .small()
                                            .color(theme::TEXT_DIM),
                                    );
                                });
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(250));
                        } else if let Some(text) = &self.accel_preview {
                            crate::platform::copy_to_clipboard(text);
                        }
                    }
                    if ui
                        .button(if self.accel_log_live {
                            "Sembunyikan log (live)"
                        } else {
                            "Lihat log (live)"
                        })
                        .clicked()
                    {
                        self.accel_log_live = !self.accel_log_live;
                    }
                });
                if self.accel_log_live {
                    let text = crate::config::read_log();
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .stick_to_bottom(true)
                        .id_salt("accel_log_live_scroll")
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&text)
                                    .monospace()
                                    .small()
                                    .color(theme::TEXT_DIM),
                            );
                        });
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(250));
                } else if let Some(text) = &self.accel_preview {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .id_salt("accel_preview_scroll")
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(text)
                                    .monospace()
                                    .small()
                                    .color(theme::TEXT_DIM),
                            );
                        });
                }
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Profil otomatis & folder RawAccel")
                        .strong()
                        .color(theme::TEXT),
                );
                changed |= ui
                    .checkbox(
                        &mut self.accel.auto_switch,
                        "Profil Otomatis: ganti profil saat Valorant dibuka/ditutup",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.accel.apply_on_start,
                        "Terapkan profil aktif saat FerraTune dibuka",
                    )
                    .changed();
                let names: Vec<String> =
                    self.accel.profiles.iter().map(|p| p.name.clone()).collect();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Saat Valorant:").color(theme::TEXT));
                    egui::ComboBox::from_id_salt("accel_game_profile")
                        .selected_text(self.accel.game_profile.clone())
                        .show_ui(ui, |ui| {
                            for name in &names {
                                if ui
                                    .selectable_value(
                                        &mut self.accel.game_profile,
                                        name.clone(),
                                        name,
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                    ui.label(RichText::new("Desktop:").color(theme::TEXT));
                    egui::ComboBox::from_id_salt("accel_desktop_profile")
                        .selected_text(self.accel.desktop_profile.clone())
                        .show_ui(ui, |ui| {
                            for name in &names {
                                if ui
                                    .selectable_value(
                                        &mut self.accel.desktop_profile,
                                        name.clone(),
                                        name,
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Folder RawAccel").color(theme::TEXT));
                    changed |= ui
                        .text_edit_singleline(&mut self.accel.raw_accel_dir)
                        .changed();
                });
            });
            if changed {
                renaccel::save_store(&self.accel);
            }
        });
    }

    fn voicemixer_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("VoiceMixer").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        let snap = self.mixer.refresh();
        ui.label(
            RichText::new(if snap.connected {
                "VoiceMeeter: Terhubung — Remote API aktif dan tersinkron."
            } else if snap.dll_found {
                "VoiceMeeter: Standby — terinstal tetapi belum berjalan."
            } else {
                "VoiceMeeter: DLL tidak ditemukan di folder instalasi VoiceMeeter."
            })
            .color(if snap.connected {
                theme::ACCENT
            } else {
                theme::TEXT_DIM
            }),
        );
        ui.horizontal(|ui| {
            if ui.button("Jalankan VoiceMeeter Banana").clicked() {
                self.mixer.launch_banana();
            }
            if ui.button("Tampilkan Jendela VoiceMeeter").clicked() {
                self.mixer.show_window();
            }
            if ui.button("Sambungkan Ulang").clicked() {
                self.mixer.reconnect();
            }
        });
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("VoiceMeeter — Panel Discord")
                        .strong()
                        .color(theme::TEXT),
                );
                if snap.strips.is_empty() {
                    ui.label(
                        RichText::new("Panel tidak tersedia sampai VoiceMeeter terdeteksi.")
                            .color(theme::TEXT_DIM),
                    );
                }
                for strip in &snap.strips {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&strip.label).strong().color(theme::TEXT));
                        let mut gain = strip.gain;
                        if ui
                            .add(
                                egui::Slider::new(&mut gain, -60.0..=12.0)
                                    .step_by(0.5)
                                    .suffix(" dB"),
                            )
                            .changed()
                        {
                            self.mixer.set_gain(strip.is_bus, strip.idx, gain);
                        }
                        let mut mute = strip.mute;
                        if ui.checkbox(&mut mute, "Mute").changed() {
                            self.mixer.set_flag(strip.is_bus, strip.idx, "Mute", mute);
                        }
                        if !strip.is_bus {
                            let mut a1 = strip.a1;
                            if ui.checkbox(&mut a1, "A1").changed() {
                                self.mixer.set_flag(false, strip.idx, "A1", a1);
                            }
                            let mut b1 = strip.b1;
                            if ui.checkbox(&mut b1, "B1").changed() {
                                self.mixer.set_flag(false, strip.idx, "B1", b1);
                            }
                        }
                    });
                }
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Audio Windows").strong().color(theme::TEXT));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Volume output").color(theme::TEXT));
                    let mut vol = snap.output_volume as i32;
                    if ui
                        .add(egui::Slider::new(&mut vol, 0..=100).suffix("%"))
                        .changed()
                    {
                        self.mixer.set_output_volume(vol as u32);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Volume input").color(theme::TEXT));
                    let mut vol = snap.input_volume as i32;
                    if ui
                        .add(egui::Slider::new(&mut vol, 0..=100).suffix("%"))
                        .changed()
                    {
                        self.mixer.set_input_volume(vol as u32);
                    }
                });
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Volume per aplikasi")
                        .strong()
                        .color(theme::TEXT),
                );
                if snap.apps.is_empty() {
                    ui.label(
                        RichText::new("Belum ada aplikasi yang mengeluarkan suara.")
                            .color(theme::TEXT_DIM),
                    );
                }
                for app in &snap.apps {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&app.name).color(theme::TEXT));
                        let mut vol = app.volume as i32;
                        if ui
                            .add(egui::Slider::new(&mut vol, 0..=100).suffix("%"))
                            .changed()
                        {
                            self.mixer.set_app_volume(app.pid, vol as u32);
                        }
                        let mut mute = app.mute;
                        if ui.checkbox(&mut mute, "Mute").changed() {
                            self.mixer.set_app_mute(app.pid, mute);
                        }
                        let mut bound = app.bound;
                        if ui.checkbox(&mut bound, "Bind to master").changed() {
                            self.mixer.set_app_bound(&app.name, bound);
                        }
                    });
                }
            });
            ui.add_space(8.0);
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                if ui
                    .button(if self.mixer_log_open {
                        "Sembunyikan log diagnostik"
                    } else {
                        "Lihat log diagnostik"
                    })
                    .clicked()
                {
                    self.mixer_log_open = !self.mixer_log_open;
                }
                if self.mixer_log_open {
                    for line in &snap.log {
                        ui.label(RichText::new(line).small().color(theme::TEXT_DIM));
                    }
                }
            });
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    fn keyremapper_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("KeyRemapper").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        let game = keyremapper::valorant_running();
        let status = if !self.remap.enabled {
            "Status: Nonaktif"
        } else if self.remap.auto_pause_valorant && game {
            "Status: Jeda (Valorant)"
        } else {
            "Status: Aktif"
        };
        ui.label(
            RichText::new(format!(
                "{status} - Valorant: {}",
                if game { "AKTIF" } else { "Standby" }
            ))
            .color(theme::ACCENT),
        );
        if !self.remap_error.is_empty() {
            ui.label(RichText::new(&self.remap_error).color(theme::ACCENT));
        }
        if let Some(target) = self.remap_capture {
            ui.label(
                RichText::new("Tekan tombol/kombinasi sekarang... (Esc untuk batal)")
                    .color(theme::ACCENT),
            );
            let captured = ui.input(|i| {
                for event in &i.events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = event
                    {
                        if *key == egui::Key::Escape {
                            return Some(String::new());
                        }
                        let mut parts: Vec<String> = Vec::new();
                        if modifiers.ctrl {
                            parts.push("Ctrl".to_string());
                        }
                        if modifiers.alt {
                            parts.push("Alt".to_string());
                        }
                        if modifiers.shift {
                            parts.push("Shift".to_string());
                        }
                        if modifiers.command {
                            parts.push("Win".to_string());
                        }
                        let name = format!("{key:?}");
                        if !matches!(
                            name.as_str(),
                            "ControlLeft"
                                | "ControlRight"
                                | "ShiftLeft"
                                | "ShiftRight"
                                | "AltLeft"
                                | "AltRight"
                        ) {
                            parts.push(name);
                        }
                        return Some(parts.join("+"));
                    }
                }
                None
            });
            if let Some(value) = captured {
                if !value.is_empty() {
                    match target {
                        "simple_from" => self.remap_simple_from = value,
                        "simple_to" => self.remap_simple_to = value,
                        "combo_from" => self.remap_combo_from = value,
                        _ => self.remap_combo_to = value,
                    }
                }
                self.remap_capture = None;
            }
        }
        let mut changed = false;
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.remap.enabled, "Aktifkan Remapper")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.remap.copilot_to_ctrl,
                        "Tombol Copilot ke Right Ctrl (Mode TAP Latch)",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.remap.auto_pause_valorant,
                        "Auto-Pause saat Valorant Aktif",
                    )
                    .changed();
            });
            ui.label(
                RichText::new("Copilot pada laptop ini mendukung mode TAP: tekan & lepas Copilot lalu tekan huruf (mis. P/C/V = Ctrl+P/C/V). Untuk Ctrl+Shift gunakan Shift kanan.")
                    .small()
                    .color(theme::TEXT_DIM),
            );
        });
        ui.add_space(8.0);
        {
            // Mapping sederhana (full width, stacked: two columns overflowed)
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("MAPPING SEDERHANA (1 TOMBOL KE 1 TOMBOL)")
                        .strong()
                        .color(theme::TEXT),
                );
                if self.remap.simple_mappings.is_empty() {
                    ui.label(
                        RichText::new("Belum ada mapping sederhana.")
                            .small()
                            .color(theme::TEXT_DIM),
                    );
                }
                let mut remove: Option<usize> = None;
                for (idx, mapping) in self.remap.simple_mappings.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut mapping.enabled, "").changed();
                        ui.label(
                            RichText::new(format!(
                                "{} ke {}",
                                mapping.from.to_uppercase(),
                                mapping.to.to_uppercase()
                            ))
                            .color(theme::TEXT),
                        );
                        if ui.button("Hapus").clicked() {
                            remove = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove {
                    self.remap.simple_mappings.remove(idx);
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remap_simple_from)
                            .hint_text("Asal (mis. CAPSLOCK)")
                            .desired_width(130.0),
                    );
                    if ui.button("Tekan...").clicked() {
                        self.remap_capture = Some("simple_from");
                    }
                    if ui.button("Keyboard").clicked() {
                        self.remap_keyboard_target = Some("simple_from");
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remap_simple_to)
                            .hint_text("Tujuan (mis. LCTRL)")
                            .desired_width(130.0),
                    );
                    if ui.button("Tekan...").clicked() {
                        self.remap_capture = Some("simple_to");
                    }
                    if ui.button("Keyboard").clicked() {
                        self.remap_keyboard_target = Some("simple_to");
                    }
                    if ui.button("Tambah").clicked() {
                        if keyremapper::parse_vk(&self.remap_simple_from).is_none()
                            || keyremapper::parse_vk(&self.remap_simple_to).is_none()
                        {
                            self.remap_error = format!(
                                "Mapping sederhana tidak valid: asal '{}' tujuan '{}'.",
                                self.remap_simple_from, self.remap_simple_to
                            );
                            crate::config::log_line(&format!(
                                "KeyRemapper error: {}",
                                self.remap_error
                            ));
                        } else {
                            self.remap_error.clear();
                            self.remap.simple_mappings.push(KeyMapping {
                                from: self.remap_simple_from.trim().to_string(),
                                to: self.remap_simple_to.trim().to_string(),
                                enabled: true,
                            });
                            self.remap_simple_from.clear();
                            self.remap_simple_to.clear();
                            changed = true;
                            ui.ctx().memory_mut(|m| m.surrender_focus(egui::Id::NULL));
                        }
                    }
                });
            });
            ui.add_space(8.0);
            // Mapping kombinasi
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("MAPPING KOMBINASI (1 TOMBOL KE KOMBINASI)")
                        .strong()
                        .color(theme::TEXT),
                );
                if self.remap.combo_mappings.is_empty() {
                    ui.label(
                        RichText::new("Belum ada mapping kombinasi.")
                            .small()
                            .color(theme::TEXT_DIM),
                    );
                }
                let mut remove: Option<usize> = None;
                for (idx, mapping) in self.remap.combo_mappings.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut mapping.enabled, "").changed();
                        ui.label(
                            RichText::new(format!(
                                "{} ke {}",
                                mapping.from.to_uppercase(),
                                mapping.to.to_uppercase()
                            ))
                            .color(theme::TEXT),
                        );
                        if ui.button("Hapus").clicked() {
                            remove = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove {
                    self.remap.combo_mappings.remove(idx);
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remap_combo_from)
                            .hint_text("Tombol Asal (mis. GRAVE)")
                            .desired_width(140.0),
                    );
                    if ui.button("Tekan...").clicked() {
                        self.remap_capture = Some("combo_from");
                    }
                    if ui.button("Keyboard").clicked() {
                        self.remap_keyboard_target = Some("combo_from");
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.remap_mod_win, "Win");
                    ui.checkbox(&mut self.remap_mod_ctrl, "Ctrl");
                    ui.checkbox(&mut self.remap_mod_alt, "Alt");
                    ui.checkbox(&mut self.remap_mod_shift, "Shift");
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remap_combo_to)
                            .hint_text("Tombol Utama (mis. S / PERIOD)")
                            .desired_width(140.0),
                    );
                    if ui.button("Tekan...").clicked() {
                        self.remap_capture = Some("combo_to");
                    }
                    if ui.button("Keyboard").clicked() {
                        self.remap_keyboard_target = Some("combo_to");
                    }
                    if ui.button("Tambah").clicked() {
                        let main_raw = self.remap_combo_to.trim().to_string();
                        let main_ok = if main_raw.contains('+') {
                            main_raw
                                .split('+')
                                .all(|p| keyremapper::parse_vk(p).is_some())
                        } else {
                            keyremapper::parse_vk(&main_raw).is_some()
                        };
                        if keyremapper::parse_vk(&self.remap_combo_from).is_none() || !main_ok {
                            self.remap_error = format!(
                                "Mapping kombinasi tidak valid: asal '{}' utama '{}'. Gunakan nama tombol seperti GRAVE, S, PERIOD.",
                                self.remap_combo_from, self.remap_combo_to
                            );
                            crate::config::log_line(&format!(
                                "KeyRemapper error: {}",
                                self.remap_error
                            ));
                        } else {
                            self.remap_error.clear();
                        let mut parts: Vec<&str> = Vec::new();
                        if self.remap_mod_win {
                            parts.push("LWIN");
                        }
                        if self.remap_mod_ctrl {
                            parts.push("LCTRL");
                        }
                        if self.remap_mod_alt {
                            parts.push("LALT");
                        }
                        if self.remap_mod_shift {
                            parts.push("LSHIFT");
                        }
                        let main = self.remap_combo_to.trim().to_uppercase();
                        let to = if main.contains('+') || parts.is_empty() {
                            main
                        } else {
                            format!("{}+{}", parts.join("+"), main)
                        };
                        self.remap.combo_mappings.push(KeyMapping {
                            from: self.remap_combo_from.trim().to_string(),
                            to,
                            enabled: true,
                        });
                        self.remap_combo_from.clear();
                        self.remap_combo_to.clear();
                        self.remap_mod_win = false;
                        self.remap_mod_ctrl = false;
                        self.remap_mod_alt = false;
                        self.remap_mod_shift = false;
                        changed = true;
                        }
                    }
                });
            });
        }
        if let Some(target) = self.remap_keyboard_target {
            let mut open = true;
            let mut picked: Option<String> = None;
            egui::Window::new("Pilih Tombol dari Keyboard Visual")
                .open(&mut open)
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    let rows: Vec<Vec<&str>> = vec![
                        vec![
                            "ESC",
                            "F1",
                            "F2",
                            "F3",
                            "F4",
                            "F5",
                            "F6",
                            "F7",
                            "F8",
                            "F9",
                            "F10",
                            "F11",
                            "F12",
                            "PRINTSCREEN",
                            "SCROLLLOCK",
                            "PAUSE",
                        ],
                        vec![
                            "GRAVE",
                            "1",
                            "2",
                            "3",
                            "4",
                            "5",
                            "6",
                            "7",
                            "8",
                            "9",
                            "0",
                            "OEMMINUS",
                            "OEMPLUS",
                            "BACKSPACE",
                            "INSERT",
                            "HOME",
                            "PAGEUP",
                            "NUMLOCK",
                            "NUMPAD_DIVIDE",
                            "NUMPAD_MULTIPLY",
                            "NUMPAD_SUBTRACT",
                        ],
                        vec![
                            "TAB",
                            "Q",
                            "W",
                            "E",
                            "R",
                            "T",
                            "Y",
                            "U",
                            "I",
                            "O",
                            "P",
                            "OEM4",
                            "OEM6",
                            "OEM5",
                            "DELETE",
                            "END",
                            "PAGEDOWN",
                            "NUMPAD7",
                            "NUMPAD8",
                            "NUMPAD9",
                            "NUMPAD_ADD",
                        ],
                        vec![
                            "CAPSLOCK", "A", "S", "D", "F", "G", "H", "J", "K", "L", "OEM1",
                            "OEM7", "ENTER", "NUMPAD4", "NUMPAD5", "NUMPAD6",
                        ],
                        vec![
                            "LSHIFT",
                            "Z",
                            "X",
                            "C",
                            "V",
                            "B",
                            "N",
                            "M",
                            "COMMA",
                            "PERIOD",
                            "OEM2",
                            "RSHIFT",
                            "UP",
                            "NUMPAD1",
                            "NUMPAD2",
                            "NUMPAD3",
                            "NUMPAD_ENTER",
                        ],
                        vec![
                            "LCTRL",
                            "LWIN",
                            "LALT",
                            "SPACE",
                            "RALT",
                            "RWIN",
                            "APPS",
                            "RCTRL",
                            "LEFT",
                            "DOWN",
                            "RIGHT",
                            "NUMPAD0",
                            "NUMPAD_DECIMAL",
                        ],
                    ];
                    for row in rows {
                        ui.horizontal_wrapped(|ui| {
                            for key in row {
                                if ui.button(key).clicked() {
                                    picked = Some(key.to_string());
                                }
                            }
                        });
                    }
                });
            if let Some(key) = picked {
                match target {
                    "simple_from" => self.remap_simple_from = key,
                    "simple_to" => self.remap_simple_to = key,
                    "combo_from" => self.remap_combo_from = key,
                    _ => self.remap_combo_to = key,
                }
                self.remap_keyboard_target = None;
            } else if !open {
                self.remap_keyboard_target = None;
            }
        }
        ui.add_space(8.0);
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if ui
                .button(if self.remap_log_live {
                    "Log Diagnostik (Klik untuk buka/tutup) - live"
                } else {
                    "Log Diagnostik (Klik untuk buka/tutup)"
                })
                .clicked()
            {
                self.remap_log_live = !self.remap_log_live;
            }
            if self.remap_log_live {
                let text = crate::config::read_log();
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .stick_to_bottom(true)
                    .id_salt("remap_log_live_scroll")
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&text)
                                .monospace()
                                .small()
                                .color(theme::TEXT_DIM),
                        );
                    });
            }
        });
        if changed {
            keyremapper::apply_profile(&self.remap);
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    fn soundboard_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Soundboard").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        ui.label(
            RichText::new("Pad suara dari berkasmu sendiri, diputar ke output pilihan — arahkan ke VoiceMeeter Input supaya teman di game/Discord mendengarnya. Hotkey bekerja global, termasuk dari dalam game.")
                .small()
                .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);
        if self.soundboard_devices.is_empty() {
            self.soundboard_devices = crate::soundboard::output_devices();
        }
        let mut changed = false;
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("OUTPUT").strong().color(theme::TEXT));
            ui.horizontal(|ui| {
                let current = if self.soundboard.output_device.is_empty() {
                    "Default sistem".to_string()
                } else {
                    self.soundboard.output_device.clone()
                };
                egui::ComboBox::from_id_salt("soundboard_output")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                self.soundboard.output_device.is_empty(),
                                "Default sistem",
                            )
                            .clicked()
                        {
                            self.soundboard.output_device.clear();
                            changed = true;
                        }
                        for name in self.soundboard_devices.clone() {
                            if ui
                                .selectable_label(self.soundboard.output_device == name, &name)
                                .clicked()
                            {
                                self.soundboard.output_device = name;
                                changed = true;
                            }
                        }
                    });
                if ui.button("Muat ulang perangkat").clicked() {
                    self.soundboard_devices = crate::soundboard::output_devices();
                }
                if ui.button("Berhenti semua").clicked() {
                    crate::soundboard::stop_all();
                    self.soundboard_status = "Semua pad dihentikan.".to_string();
                }
            });
            changed |= ui
                .checkbox(
                    &mut self.soundboard.monitor,
                    "Dengar sendiri (monitor di output default)",
                )
                .changed();
            if !self.soundboard_status.is_empty() {
                ui.label(
                    RichText::new(&self.soundboard_status)
                        .small()
                        .color(theme::ACCENT),
                );
            }
        });
        ui.add_space(8.0);
        // Hotkey capture: next key press wins.
        if let Some(idx) = self.soundboard_capture {
            ui.label(
                RichText::new("Tekan tombol untuk hotkey pad ini… (Esc batal)")
                    .color(theme::ACCENT),
            );
            let pressed = ui.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => Some(*key),
                    _ => None,
                })
            });
            if let Some(key) = pressed {
                if key == egui::Key::Escape {
                    self.soundboard_capture = None;
                } else if let Some(vk) = egui_key_to_vk(key) {
                    if let Some(pad) = self.soundboard.pads.get_mut(idx) {
                        pad.hotkey_vk = vk;
                    }
                    changed = true;
                    self.soundboard_capture = None;
                }
            }
        }
        let mut remove: Option<usize> = None;
        let mut play: Option<usize> = None;
        for idx in 0..self.soundboard.pads.len() {
            theme::glass_card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let pad = &mut self.soundboard.pads[idx];
                ui.horizontal(|ui| {
                    if ui.button("▶ Putar").clicked() {
                        play = Some(idx);
                    }
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut pad.name).desired_width(180.0))
                        .changed();
                    if ui
                        .button(format!(
                            "Hotkey: {}",
                            crate::soundboard::vk_name(pad.hotkey_vk)
                        ))
                        .clicked()
                    {
                        self.soundboard_capture = Some(idx);
                    }
                    if pad.hotkey_vk != 0 && ui.button("Hapus hotkey").clicked() {
                        pad.hotkey_vk = 0;
                        changed = true;
                    }
                    if ui.button("Hapus pad").clicked() {
                        remove = Some(idx);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Volume").small().color(theme::TEXT_DIM));
                    changed |= ui
                        .add(egui::Slider::new(&mut pad.volume, 0.0..=1.5).show_value(false))
                        .changed();
                    ui.label(RichText::new(&pad.path).small().color(theme::TEXT_DIM));
                });
            });
            ui.add_space(6.0);
        }
        if let Some(idx) = play {
            let pad = self.soundboard.pads[idx].clone();
            self.soundboard_status = format!("Memutar '{}'.", pad.name);
            crate::soundboard::play_pad(
                pad,
                self.soundboard.output_device.clone(),
                self.soundboard.monitor,
            );
        }
        if let Some(idx) = remove {
            let pad = self.soundboard.pads.remove(idx);
            self.soundboard_status = format!("Pad '{}' dihapus.", pad.name);
            changed = true;
        }
        if ui.button("+ Tambah pad dari berkas audio…").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Audio", &["mp3", "wav", "ogg", "flac"])
                .pick_file()
            {
                let name = path
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Pad".to_string());
                self.soundboard.pads.push(crate::soundboard::SoundPad {
                    name,
                    path: path.display().to_string(),
                    hotkey_vk: 0,
                    volume: 1.0,
                });
                changed = true;
            }
        }
        if self.soundboard.pads.is_empty() {
            ui.label(
                RichText::new("Belum ada pad. Tambahkan berkas mp3/wav/ogg/flac milikmu.")
                    .small()
                    .color(theme::TEXT_DIM),
            );
        }
        if changed {
            crate::soundboard::save_store(&self.soundboard);
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Pengaturan").heading().color(theme::TEXT));
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 8.0, theme::ACCENT);
        });
        ui.add_space(8.0);

        // Checkpoint
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Checkpoint").strong().color(theme::TEXT));
            ui.label(
                RichText::new(
                    "Simpan konfigurasi FerraTune ke Documents, pulihkan kapan pun. Restore point Windows dibuat bila fitur itu aktif.",
                )
                .small()
                .color(theme::TEXT_DIM),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Buat Checkpoint").clicked() {
                    self.checkpoint_status = make_checkpoint(&self.config);
                }
                if ui.button("Pulihkan Checkpoint Terakhir").clicked() {
                    match restore_checkpoint() {
                        Ok(cfg) => {
                            self.config = cfg;
                            self.config.save();
                            self.checkpoint_status =
                                "Checkpoint dipulihkan. Pengaturan kembali seperti saat checkpoint dibuat."
                                    .into();
                        }
                        Err(e) => self.checkpoint_status = e,
                    }
                }
            });
            if !self.checkpoint_status.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&self.checkpoint_status)
                        .small()
                        .color(theme::ACCENT),
                );
            }
        });
        ui.add_space(10.0);

        // Pembaruan
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Pembaruan").strong().color(theme::TEXT));
            let mut auto = self.config.auto_update_check;
            if ui
                .checkbox(&mut auto, "Periksa pembaruan otomatis saat aplikasi dibuka")
                .changed()
            {
                self.config.auto_update_check = auto;
                self.config.save();
            }
            ui.horizontal(|ui| {
                if self.checking_update {
                    ui.spinner();
                    ui.label(RichText::new("Memeriksa…").color(theme::TEXT));
                } else if ui.button("Periksa pembaruan").clicked() {
                    self.update_status = None;
                    self.start_update_check();
                }
                if let Some(status) = &self.update_status {
                    ui.label(RichText::new(status).color(theme::ACCENT));
                }
            });
            if let Some(release) = self.update_available.clone() {
                ui.add_space(6.0);
                if let Some(body) = &release.body {
                    let label = if self.notes_expanded {
                        "–  Sembunyikan catatan rilis"
                    } else {
                        "+  Catatan rilis"
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).small().color(theme::TEXT_DIM))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        self.notes_expanded = !self.notes_expanded;
                    }
                    if self.notes_expanded {
                        ui.label(RichText::new(body).small().color(theme::TEXT_DIM));
                    }
                }
                ui.horizontal(|ui| {
                    if self.installing_update {
                        ui.spinner();
                        ui.label(
                            RichText::new("Mengunduh & memasang… aplikasi akan membuka ulang.")
                                .color(theme::TEXT),
                        );
                    } else if ui.button("Unduh & Pasang").clicked() {
                        self.update_confirm = true;
                    }
                });
                ui.label(
                    RichText::new(
                        "Unduhan diverifikasi SHA-256 sebelum dipasang. Tidak ada pembaruan diam-diam.",
                    )
                    .small()
                    .color(theme::TEXT_DIM),
                );
            }
        });
        // Dialog konfirmasi unduh pembaruan (klik kedua).
        if self.update_confirm {
            if let Some(release) = self.update_available.clone() {
                let mut open = true;
                egui::Window::new("Pembaruan tersedia")
                    .collapsible(false)
                    .resizable(false)
                    .open(&mut open)
                    .show(ui.ctx(), |ui| {
                        ui.label(
                            RichText::new(
                                "Unduh dan pasang pembaruan sekarang? Aplikasi akan membuka ulang.",
                            )
                            .color(theme::TEXT),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Unduh & Pasang").clicked() {
                                self.update_confirm = false;
                                self.installing_update = true;
                                let (tx, rx) = std::sync::mpsc::channel();
                                self.install_rx = Some(rx);
                                std::thread::Builder::new()
                                    .name("ferratune-update-install".into())
                                    .spawn(move || {
                                        let _ = tx.send(updater::download_and_install(&release));
                                    })
                                    .expect("spawn update install");
                            }
                            if ui.button("Nanti Saja").clicked() {
                                self.update_confirm = false;
                            }
                        });
                    });
                if !open {
                    self.update_confirm = false;
                }
            } else {
                self.update_confirm = false;
            }
        }
        ui.add_space(10.0);

        // Tentang
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("TENTANG").strong().color(theme::TEXT));
            ui.add_space(4.0);
            for (label, value, url) in [
                ("GitHub", "GedeBayu", "https://github.com/GedeBayu"),
                (
                    "Email",
                    "buatanaksekolah@gmail.com",
                    "mailto:buatanaksekolah@gmail.com",
                ),
            ] {
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 36.0),
                    egui::Sense::click(),
                );
                let painter = ui.painter();
                if response.hovered() {
                    painter.rect_filled(
                        rect,
                        12.0,
                        Color32::from_rgba_unmultiplied(127, 212, 255, 28),
                    );
                }
                painter.text(
                    egui::pos2(rect.left() + 6.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(15.0),
                    theme::TEXT,
                );
                painter.text(
                    egui::pos2(rect.left() + 86.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    value,
                    egui::FontId::proportional(13.0),
                    theme::TEXT_DIM,
                );
                painter.text(
                    egui::pos2(rect.right() - 10.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "›",
                    egui::FontId::proportional(18.0),
                    theme::ACCENT,
                );
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                    && !crate::platform::open_url(url)
                {
                    log_line(&format!("Gagal membuka tautan Tentang: {url}"));
                }
            }
        });
        ui.add_space(10.0);

        // Log aplikasi
        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Log aplikasi").strong().color(theme::TEXT));
            ui.label(
                RichText::new("Catatan aktivitas dan error untuk diperiksa bila ada masalah.")
                    .small()
                    .color(theme::TEXT_DIM),
            );
            ui.horizontal(|ui| {
                let label = if self.log_expanded {
                    "–  Sembunyikan log"
                } else {
                    "+  Lihat log"
                };
                if ui.button(label).clicked() {
                    self.log_expanded = !self.log_expanded;
                    if self.log_expanded {
                        self.log_text = read_log();
                    }
                }
                if ui.button("Salin log").clicked() {
                    crate::platform::copy_to_clipboard(&read_log());
                }
                if ui.button("Bersihkan log").clicked() {
                    clear_log();
                    self.log_text = String::new();
                }
            });
            if self.log_expanded {
                self.log_text = read_log();
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                if self.log_text.is_empty() {
                    ui.label(RichText::new("(log kosong)").small().color(theme::TEXT_DIM));
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&self.log_text)
                                    .small()
                                    .monospace()
                                    .color(theme::TEXT_DIM),
                            );
                        });
                }
            }
        });
        ui.add_space(10.0);

        theme::glass_card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut v = self.config.minimize_to_tray;
            if ui
                .checkbox(&mut v, "Tombol tutup menyembunyikan ke system tray")
                .changed()
            {
                self.config.minimize_to_tray = v;
                self.config.save();
            }
            ui.label(
                RichText::new("Keluar sepenuhnya lewat menu ikon tray.")
                    .small()
                    .color(theme::TEXT_DIM),
            );
        });
    }
}

fn pct(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 / total as f32 * 100.0
    }
}

fn draw_arc_core(ui: &egui::Ui, rect: egui::Rect, score: i32) {
    let painter = ui.painter();
    let center = rect.center();
    let color = if score >= 80 {
        theme::ACCENT
    } else if score >= 55 {
        Color32::from_rgb(0xFF, 0xD4, 0x7F)
    } else {
        theme::WARN
    };
    let t = ui.input(|i| i.time) as f32;
    // Outer segmented ring, rotating very slowly.
    for i in 0..36 {
        let a = t * 0.05 + i as f32 * std::f32::consts::TAU / 36.0;
        let r1 = 78.0;
        let r2 = if i % 3 == 0 { 68.0 } else { 72.0 };
        painter.line_segment(
            [
                egui::pos2(center.x + r1 * a.cos(), center.y + r1 * a.sin()),
                egui::pos2(center.x + r2 * a.cos(), center.y + r2 * a.sin()),
            ],
            Stroke::new(
                2.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140),
            ),
        );
    }
    // Inner ring rotating the other way.
    for i in 0..24 {
        let a = -t * 0.03 + i as f32 * std::f32::consts::TAU / 24.0;
        let r = 60.0;
        painter.circle_filled(
            egui::pos2(center.x + r * a.cos(), center.y + r * a.sin()),
            1.8,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110),
        );
    }
    painter.circle_stroke(center, 52.0, Stroke::new(2.0, color));
    painter.circle_stroke(
        center,
        52.0,
        Stroke::new(
            7.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36),
        ),
    );
    painter.text(
        egui::pos2(center.x, center.y - 8.0),
        egui::Align2::CENTER_CENTER,
        score.to_string(),
        egui::FontId::proportional(44.0),
        theme::TEXT,
    );
    painter.text(
        egui::pos2(center.x, center.y + 24.0),
        egui::Align2::CENTER_CENTER,
        "/ 100",
        egui::FontId::proportional(13.0),
        theme::TEXT_DIM,
    );
}

#[derive(Debug, PartialEq)]
enum Command {
    Profile(u8, &'static str),
    CleanRam,
    CheckUpdate,
    OpenTab(usize, &'static str),
    Score,
    Unknown,
}

fn parse_command(input: &str) -> Command {
    let t = input.trim().to_lowercase();
    if t.contains("valorant") && (t.contains("mode") || t.contains("boost")) {
        Command::Profile(1, "Mode Valorant")
    } else if t.contains("kuliah") || t.contains("revit") || t.contains("sketchup") {
        Command::Profile(2, "Mode Kuliah")
    } else if t.contains("santai") {
        Command::Profile(3, "Mode Santai")
    } else if t.contains("ram") && (t.contains("bersih") || t.contains("clean")) {
        Command::CleanRam
    } else if t.contains("pembaruan") || t.contains("update") {
        Command::CheckUpdate
    } else if t.contains("skor") || t.contains("kesehatan") {
        Command::Score
    } else if t.contains("cleaner") {
        Command::OpenTab(1, "Cleaner")
    } else if t.contains("startup") {
        Command::OpenTab(2, "Startup")
    } else if t.contains("boost") {
        Command::OpenTab(3, "Valorant Boost")
    } else if t.contains("renaccel") || t.contains("mouse") {
        Command::OpenTab(4, "RenAccel")
    } else if t.contains("voice") || t.contains("suara") {
        Command::OpenTab(5, "VoiceMixer")
    } else if t.contains("keyboard") || t.contains("tombol") {
        Command::OpenTab(6, "KeyRemapper")
    } else if t.contains("soundboard") {
        Command::OpenTab(7, "Soundboard")
    } else if t.contains("pengaturan") || t.contains("setting") {
        Command::OpenTab(8, "Pengaturan")
    } else if t.contains("dashboard") {
        Command::OpenTab(0, "Dashboard")
    } else {
        Command::Unknown
    }
}

fn checkpoint_dir() -> Option<std::path::PathBuf> {
    dirs::document_dir().map(|d| d.join("FerraTune"))
}

fn make_checkpoint(config: &Config) -> String {
    let Some(dir) = checkpoint_dir() else {
        return "Folder Documents tidak ditemukan.".into();
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return "Gagal membuat folder checkpoint.".into();
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("checkpoint-{stamp}.json"));
    let Ok(json) = serde_json::to_string_pretty(config) else {
        return "Gagal menulis checkpoint.".into();
    };
    if std::fs::write(&path, json).is_err() {
        return "Gagal menulis checkpoint.".into();
    }
    let restore = create_restore_point();
    format!("Checkpoint tersimpan: {}. {restore}", path.display())
}

fn restore_checkpoint() -> Result<Config, String> {
    let dir = checkpoint_dir().ok_or("Folder Documents tidak ditemukan.")?;
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|_| "Belum ada checkpoint.".to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with("checkpoint-"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    let last = files.last().ok_or("Belum ada checkpoint.")?;
    let text = std::fs::read_to_string(last).map_err(|_| "Checkpoint tidak terbaca.")?;
    serde_json::from_str(&text).map_err(|_| "Checkpoint rusak.".to_string())
}

#[cfg(windows)]
fn create_restore_point() -> String {
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Checkpoint-Computer -Description 'FerraTune' -RestorePointType 'MODIFY_SETTINGS'",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => "Restore point Windows dibuat.".into(),
        _ => "Restore point Windows tidak dibuat (fitur nonaktif atau butuh administrator).".into(),
    }
}

#[cfg(not(windows))]
fn create_restore_point() -> String {
    "Restore point hanya di Windows.".into()
}

fn stat_card(
    ui: &mut egui::Ui,
    title: &str,
    big: &str,
    line1: &str,
    line2: &str,
    history: &VecDeque<f32>,
) {
    theme::glass_card().show(ui, |ui| {
        ui.set_min_height(158.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).strong().color(theme::TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(big).size(30.0).strong().color(theme::ACCENT));
            });
        });
        ui.label(RichText::new(line1).color(theme::TEXT));
        ui.label(RichText::new(line2).small().color(theme::TEXT_DIM));
        ui.add_space(6.0);
        chart(ui, history);
    });
}

fn disk_card(ui: &mut egui::Ui, snap: &Snapshot) {
    theme::glass_card().show(ui, |ui| {
        ui.set_min_height(158.0);
        ui.set_min_width((ui.available_width() - 32.0).max(0.0));
        ui.label(RichText::new("Disk").strong().color(theme::TEXT_DIM));
        ui.add_space(4.0);
        if snap.disks.is_empty() {
            ui.label(RichText::new("Data disk tidak tersedia.").color(theme::TEXT_DIM));
        }
        for d in snap.disks.iter().filter(|d| !d.removable).take(3) {
            let used_pct = 100.0 - pct(d.available, d.total);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&d.mount).strong().color(theme::TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "bebas {} dari {}",
                            fmt_bytes(d.available),
                            fmt_bytes(d.total)
                        ))
                        .small()
                        .color(if pct(d.available, d.total) < 10.0 {
                            theme::WARN
                        } else {
                            theme::TEXT_DIM
                        }),
                    );
                });
            });
            bar(ui, used_pct);
            ui.add_space(6.0);
        }
    });
}

fn gpu_card(ui: &mut egui::Ui, snap: &Snapshot) {
    theme::glass_card().show(ui, |ui| {
        ui.set_min_height(158.0);
        ui.set_min_width((ui.available_width() - 32.0).max(0.0));
        ui.label(RichText::new("GPU").strong().color(theme::TEXT_DIM));
        ui.add_space(4.0);
        match &snap.gpu {
            Some(gpu) => {
                ui.label(
                    RichText::new(&gpu.name)
                        .size(18.0)
                        .strong()
                        .color(theme::TEXT),
                );
                if gpu.vram_bytes > 0 {
                    ui.label(
                        RichText::new(format!("VRAM {}", fmt_bytes(gpu.vram_bytes)))
                            .color(theme::TEXT_DIM),
                    );
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Pemakaian GPU belum ditampilkan di milestone ini.")
                        .small()
                        .color(theme::TEXT_DIM),
                );
            }
            None => {
                ui.label(RichText::new("Data GPU tidak tersedia.").color(theme::TEXT_DIM));
            }
        }
    });
}

fn bar(ui: &mut egui::Ui, pct_value: f32) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        5.0,
        Color32::from_rgba_unmultiplied(127, 212, 255, 36),
    );
    let mut fill = rect;
    fill.set_width(rect.width() * (pct_value.clamp(0.0, 100.0) / 100.0));
    painter.rect_filled(fill, 5.0, theme::ACCENT);
}

fn telemetry_row(ui: &mut egui::Ui, label: &str, value: &str, history: &VecDeque<f32>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).small().color(theme::TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(20.0)
                    .strong()
                    .color(theme::ACCENT),
            );
        });
    });
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover());
    if history.len() >= 2 {
        let points: Vec<egui::Pos2> = history
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = rect.left() + rect.width() * i as f32 / (history.len() - 1) as f32;
                let y = rect.bottom() - rect.height() * (v.clamp(0.0, 100.0) / 100.0);
                egui::pos2(x, y)
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(2.0, theme::ACCENT)));
    }
}

/// Geometric module icons drawn with the painter, so no icon font is
/// needed: dashboard rings, cleaner sparkle, startup power, boost
/// bolt, accel mouse, mixer bars, remapper keys, settings gear.
fn egui_key_to_vk(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match key {
        A => 0x41,
        B => 0x42,
        C => 0x43,
        D => 0x44,
        E => 0x45,
        F => 0x46,
        G => 0x47,
        H => 0x48,
        I => 0x49,
        J => 0x4A,
        K => 0x4B,
        L => 0x4C,
        M => 0x4D,
        N => 0x4E,
        O => 0x4F,
        P => 0x50,
        Q => 0x51,
        R => 0x52,
        S => 0x53,
        T => 0x54,
        U => 0x55,
        V => 0x56,
        W => 0x57,
        X => 0x58,
        Y => 0x59,
        Z => 0x5A,
        Num0 => 0x30,
        Num1 => 0x31,
        Num2 => 0x32,
        Num3 => 0x33,
        Num4 => 0x34,
        Num5 => 0x35,
        Num6 => 0x36,
        Num7 => 0x37,
        Num8 => 0x38,
        Num9 => 0x39,
        F1 => 0x70,
        F2 => 0x71,
        F3 => 0x72,
        F4 => 0x73,
        F5 => 0x74,
        F6 => 0x75,
        F7 => 0x76,
        F8 => 0x77,
        F9 => 0x78,
        F10 => 0x79,
        F11 => 0x7A,
        F12 => 0x7B,
        Insert => 0x2D,
        Delete => 0x2E,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        _ => return None,
    })
}

fn draw_module_icon(painter: &egui::Painter, c: egui::Pos2, index: usize, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    match index {
        0 => {
            painter.circle_stroke(c, 10.0, stroke);
            painter.circle_stroke(c, 4.5, stroke);
        }
        1 => {
            let pts = vec![
                egui::pos2(c.x, c.y - 11.0),
                egui::pos2(c.x + 3.0, c.y - 3.0),
                egui::pos2(c.x + 11.0, c.y),
                egui::pos2(c.x + 3.0, c.y + 3.0),
                egui::pos2(c.x, c.y + 11.0),
                egui::pos2(c.x - 3.0, c.y + 3.0),
                egui::pos2(c.x - 11.0, c.y),
                egui::pos2(c.x - 3.0, c.y - 3.0),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        2 => {
            painter.line_segment(
                [egui::pos2(c.x, c.y - 11.0), egui::pos2(c.x, c.y - 2.0)],
                stroke,
            );
            let arc: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2
                        + (i as f32 / 24.0) * std::f32::consts::TAU * 0.82;
                    egui::pos2(c.x + 9.0 * a.cos(), c.y + 1.0 + 9.0 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
        3 => {
            let pts = vec![
                egui::pos2(c.x + 3.0, c.y - 12.0),
                egui::pos2(c.x - 6.0, c.y + 2.0),
                egui::pos2(c.x - 1.0, c.y + 2.0),
                egui::pos2(c.x - 3.0, c.y + 12.0),
                egui::pos2(c.x + 6.0, c.y - 2.0),
                egui::pos2(c.x + 1.0, c.y - 2.0),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        4 => {
            let rect = egui::Rect::from_center_size(c, Vec2::new(15.0, 22.0));
            painter.rect_stroke(rect, 7.5, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [egui::pos2(c.x, c.y - 11.0), egui::pos2(c.x, c.y - 3.0)],
                stroke,
            );
        }
        5 => {
            for (dx, h) in [(-8.0, 8.0), (0.0, 14.0), (8.0, 5.0)] {
                painter.line_segment(
                    [egui::pos2(c.x + dx, c.y - h), egui::pos2(c.x + dx, c.y + h)],
                    Stroke::new(3.0, color),
                );
            }
        }
        6 => {
            let rect = egui::Rect::from_center_size(c, Vec2::new(24.0, 15.0));
            painter.rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
            for dx in [-7.0, 0.0, 7.0] {
                painter.circle_filled(egui::pos2(c.x + dx, c.y - 2.5), 1.6, color);
            }
            painter.line_segment(
                [
                    egui::pos2(c.x - 6.0, c.y + 3.5),
                    egui::pos2(c.x + 6.0, c.y + 3.5),
                ],
                stroke,
            );
        }
        7 => {
            // Speaker with sound arcs.
            let pts = vec![
                egui::pos2(c.x - 10.0, c.y - 4.0),
                egui::pos2(c.x - 5.0, c.y - 4.0),
                egui::pos2(c.x + 1.0, c.y - 10.0),
                egui::pos2(c.x + 1.0, c.y + 10.0),
                egui::pos2(c.x - 5.0, c.y + 4.0),
                egui::pos2(c.x - 10.0, c.y + 4.0),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            for r in [6.0, 10.0] {
                let arc: Vec<egui::Pos2> = (0..=12)
                    .map(|i| {
                        let a = -0.9 + (i as f32 / 12.0) * 1.8;
                        egui::pos2(c.x + 2.0 + r * a.cos(), c.y + r * a.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(arc, stroke));
            }
        }
        _ => {
            painter.circle_stroke(c, 5.0, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [
                        egui::pos2(c.x + 8.0 * a.cos(), c.y + 8.0 * a.sin()),
                        egui::pos2(c.x + 11.5 * a.cos(), c.y + 11.5 * a.sin()),
                    ],
                    stroke,
                );
            }
        }
    }
}

fn chart(ui: &mut egui::Ui, history: &VecDeque<f32>) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    // Thin ice-blue grid.
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(127, 212, 255, 28)),
        );
    }
    if history.len() < 2 {
        return;
    }
    let points: Vec<egui::Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + rect.width() * i as f32 / (history.len() - 1) as f32;
            let y = rect.bottom() - rect.height() * (v.clamp(0.0, 100.0) / 100.0);
            egui::pos2(x, y)
        })
        .collect();
    // Translucent area fill.
    let mut mesh = egui::Mesh::default();
    for p in &points {
        mesh.colored_vertex(*p, Color32::from_rgba_unmultiplied(127, 212, 255, 46));
        mesh.colored_vertex(
            egui::pos2(p.x, rect.bottom()),
            Color32::from_rgba_unmultiplied(127, 212, 255, 0),
        );
    }
    for i in 0..points.len() - 1 {
        let a = (i * 2) as u32;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
    // Glow + bright line.
    painter.add(egui::Shape::line(
        points.clone(),
        Stroke::new(5.0, Color32::from_rgba_unmultiplied(127, 212, 255, 60)),
    ));
    painter.add(egui::Shape::line(points, Stroke::new(2.0, theme::ACCENT)));
}

fn placeholder(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).heading().color(theme::TEXT));
    ui.add_space(8.0);
    theme::glass_card().show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
            theme::snowflake(ui.painter(), rect.center(), 9.0, theme::ACCENT);
            ui.vertical(|ui| {
                ui.label(RichText::new("Segera hadir").strong().color(theme::TEXT));
                ui.label(
                    RichText::new("Fitur ini dibangun di milestone berikutnya, satu per satu dan dibahas dulu sebelum dibuat.")
                        .color(theme::TEXT_DIM),
                );
            });
        });
    });
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn parses_everyday_commands() {
        assert_eq!(
            parse_command("Mode Kuliah"),
            Command::Profile(2, "Mode Kuliah")
        );
        assert_eq!(parse_command("bersihkan ram"), Command::CleanRam);
        assert_eq!(parse_command("cek pembaruan"), Command::CheckUpdate);
        assert_eq!(parse_command("skor"), Command::Score);
        assert_eq!(parse_command("halo apa kabar"), Command::Unknown);
    }
}
