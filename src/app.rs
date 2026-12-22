use crate::config::{log_line, Config};
use crate::system_info::{fmt_bytes, fmt_uptime, spawn_collector, Snapshot};
use crate::theme;
use eframe::egui::{self, Color32, RichText, Stroke, TextureHandle, Vec2};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;

const TABS: [&str; 5] = [
    "Dashboard",
    "Cleaner",
    "Startup",
    "Valorant Boost",
    "Pengaturan",
];

pub struct FerraTuneApp {
    config: Config,
    rx: Receiver<Snapshot>,
    snap: Option<Snapshot>,
    cpu_history: VecDeque<f32>,
    ram_history: VecDeque<f32>,
    bg: Option<TextureHandle>,
    portrait: Option<TextureHandle>,
    quitting: bool,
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
        log_line("FerraTune started");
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
        ctx.request_repaint_after(std::time::Duration::from_millis(500));

        // Close button -> minimize to tray (when enabled).
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            #[cfg(windows)]
            if self.config.minimize_to_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            match tray.poll() {
                Some(crate::tray::TrayAction::Show) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Some(crate::tray::TrayAction::Quit) => {
                    self.quitting = true;
                    self.config.save();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                None => {}
            }
        }

        paint_background(ui, &self.bg);

        egui::Panel::left("sidebar")
            .exact_size(224.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(theme::glass_panel())
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 4,
                right: 16,
                top: 12,
                bottom: 16,
            }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.config.tab {
                    0 => self.dashboard(ui),
                    4 => self.settings(ui),
                    tab => placeholder(ui, TABS[tab.min(4)]),
                });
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
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(p) = &self.portrait {
                ui.add(
                    egui::Image::new(p)
                        .fit_to_exact_size(Vec2::splat(52.0))
                        .corner_radius(14),
                );
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("FerraTune")
                            .size(21.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    theme::snowflake(ui.painter(), rect.center(), 7.0, theme::ACCENT);
                });
                ui.label(
                    RichText::new("Ringan. Bersih. Siap main.")
                        .small()
                        .color(theme::TEXT_DIM),
                );
                let (line, _) = ui.allocate_exact_size(Vec2::new(46.0, 3.0), egui::Sense::hover());
                ui.painter().rect_filled(line, 1.5, theme::RIBBON);
            });
        });
        ui.add_space(14.0);

        for (i, name) in TABS.iter().enumerate() {
            let selected = self.config.tab == i;
            let text = RichText::new(*name)
                .size(16.0)
                .color(if selected {
                    theme::TEXT
                } else {
                    theme::TEXT_DIM
                })
                .strong();
            let btn = egui::Button::new(text)
                .fill(if selected {
                    Color32::from_rgba_unmultiplied(127, 212, 255, 80)
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(if selected {
                    Stroke::new(1.0, theme::ACCENT)
                } else {
                    Stroke::NONE
                })
                .corner_radius(14)
                .min_size(Vec2::new(ui.available_width(), 42.0));
            if ui.add(btn).clicked() && self.config.tab != i {
                self.config.tab = i;
                self.config.save();
            }
            ui.add_space(2.0);
        }

        ui.add_space(10.0);
        theme::glass_card().show(ui, |ui| {
            let elevated = self.snap.as_ref().map(|s| s.elevated).unwrap_or(false);
            ui.label(RichText::new("Mode").small().color(theme::TEXT_DIM));
            ui.label(
                RichText::new(if elevated {
                    "Administrator"
                } else {
                    "Pengguna biasa"
                })
                .strong()
                .color(theme::ACCENT),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Auto Boost").small().color(theme::TEXT_DIM));
            ui.label(RichText::new("Belum aktif").color(theme::TEXT));
            ui.label(
                RichText::new("Fitur ini datang di milestone berikutnya.")
                    .small()
                    .color(theme::TEXT_DIM),
            );
        });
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
            RichText::new(format!(
                "{}  •  menyala {}",
                snap.os_name,
                fmt_uptime(snap.uptime_secs)
            ))
            .color(theme::TEXT_DIM),
        );
        ui.add_space(8.0);

        // Recommendation banner (honest, data-driven).
        if let Some(msg) = recommendation(&snap) {
            theme::glass_card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                    theme::snowflake(ui.painter(), rect.center(), 9.0, theme::ACCENT);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Rekomendasi").strong().color(theme::ACCENT));
                        ui.label(RichText::new(msg).color(theme::TEXT));
                    });
                });
            });
            ui.add_space(10.0);
        }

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

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Pengaturan").heading().color(theme::TEXT));
        ui.add_space(8.0);
        theme::glass_card().show(ui, |ui| {
            let mut v = self.config.minimize_to_tray;
            if ui.checkbox(&mut v, "Tombol tutup menyembunyikan ke system tray").changed() {
                self.config.minimize_to_tray = v;
                self.config.save();
            }
            ui.label(
                RichText::new("Keluar sepenuhnya lewat menu ikon tray. Pengaturan lain menyusul di milestone berikutnya.")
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

fn recommendation(snap: &Snapshot) -> Option<String> {
    if snap.ram_modules.len() == 1 {
        let m = &snap.ram_modules[0];
        return Some(format!(
            "RAM terpasang 1 keping {} {} (single-channel). Menambah keping kedua yang sejenis untuk dual-channel biasanya memberi peningkatan kestabilan FPS yang lebih terasa daripada pembersih RAM mana pun.",
            fmt_bytes(m.capacity_bytes),
            if m.speed_mhz > 0 { format!("{} MHz", m.speed_mhz) } else { String::new() }
        ));
    }
    for d in &snap.disks {
        if !d.removable && d.total > 0 && pct(d.available, d.total) < 10.0 {
            return Some(format!(
                "Ruang bebas di {} tinggal {} dari {}. Cleaner di milestone berikutnya akan membantu membebaskannya.",
                d.mount,
                fmt_bytes(d.available),
                fmt_bytes(d.total)
            ));
        }
    }
    None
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
