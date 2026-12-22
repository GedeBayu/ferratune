//! Yukino Glass theme: navy glassmorphism with an ice-blue accent.
//! Palette and rules come from the owner's theme template
//! (see docs/DESIGN.md). No green accent anywhere.

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(0x0B, 0x12, 0x20);
pub const ACCENT: Color32 = Color32::from_rgb(0x7F, 0xD4, 0xFF);
pub const TEXT: Color32 = Color32::from_rgb(0xF5, 0xF9, 0xFF);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xA9, 0xBC, 0xD6);
pub const WARN: Color32 = Color32::from_rgb(0xFF, 0x9E, 0x9E);
pub const RIBBON: Color32 = Color32::from_rgb(0xC6, 0x28, 0x28);

/// Semi-transparent navy glass card, radius 20, thin ice-blue border.
pub fn glass_card() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(16, 28, 51, 150))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(127, 212, 255, 90),
        ))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::same(16))
}

/// Sidebar / header glass, slightly darker so text stays readable.
pub fn glass_panel() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(10, 18, 34, 185))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(127, 212, 255, 64),
        ))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::same(16))
        .outer_margin(Margin::same(12))
}

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = BG;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(127, 212, 255, 70);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(14);
        w.fg_stroke = Stroke::new(1.0, TEXT);
    }
    visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(127, 212, 255, 36);
    visuals.widgets.inactive.bg_stroke =
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(127, 212, 255, 80));
    visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(127, 212, 255, 70);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(127, 212, 255, 110);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(26.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(15.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.5, FontFamily::Proportional),
    );
    ctx.set_global_style(style);
}

/// Draw a small snowflake accent (the default font has no snowflake glyph).
pub fn snowflake(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    for i in 0..6 {
        let a = std::f32::consts::TAU * i as f32 / 6.0;
        let dir = egui::vec2(a.cos(), a.sin());
        let tip = center + dir * radius;
        painter.line_segment([center, tip], stroke);
        for s in [-1.0_f32, 1.0] {
            let ba = a + s * 0.7;
            let bdir = egui::vec2(ba.cos(), ba.sin());
            let base = center + dir * radius * 0.62;
            painter.line_segment([base, base + bdir * radius * 0.38], stroke);
        }
    }
}
