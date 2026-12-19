//! Light, clean TikTok Live Studio look — deliberately not the dark OBS look.

use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke};

pub const BG: Color32 = Color32::from_rgb(0xF7, 0xF7, 0xF8);
pub const CARD: Color32 = Color32::WHITE;
pub const BORDER: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE7);
pub const TEXT: Color32 = Color32::from_rgb(0x16, 0x18, 0x23);
pub const MUTED: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x76);
pub const ACCENT: Color32 = Color32::from_rgb(0xFE, 0x2C, 0x55); // TikTok pink-red
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xFF, 0xE8, 0xED);
pub const TEAL: Color32 = Color32::from_rgb(0x0E, 0xB5, 0xAC);
pub const GREEN: Color32 = Color32::from_rgb(0x1D, 0xB9, 0x54);
pub const AMBER: Color32 = Color32::from_rgb(0xB8, 0x6B, 0x00);
pub const AMBER_SOFT: Color32 = Color32::from_rgb(0xFF, 0xF3, 0xD6);
pub const FIELD_BG: Color32 = Color32::from_rgb(0xF1, 0xF1, 0xF3);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = CARD;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = FIELD_BG;
    visuals.faint_bg_color = BG;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.bg_fill = FIELD_BG;
    visuals.widgets.inactive.weak_bg_fill = FIELD_BG;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xE8, 0xE8, 0xEB);
    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.rounding = Rounding::same(8.0);
    }
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
    });
}

/// White rounded card with a heading, like the Live Studio panels.
pub fn card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(16.0).strong().color(TEXT));
            if let Some(subtitle) = subtitle {
                ui.label(RichText::new(subtitle).size(12.5).color(MUTED));
            }
            ui.add_space(8.0);
            add_contents(ui);
        });
}

/// Small form-field label above an input.
pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(TEXT));
}

/// Amber banner used to make stub/placeholder data impossible to miss.
pub fn stub_banner(ui: &mut egui::Ui, text: &str) {
    Frame::none()
        .fill(AMBER_SOFT)
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).size(12.5).color(AMBER));
        });
}

/// Coloured status dot + label, e.g. "● Offline".
pub fn status_dot(ui: &mut egui::Ui, color: Color32, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("●").size(11.0).color(color));
        ui.label(RichText::new(text).size(13.0).strong().color(TEXT));
    });
}

/// 1234567 -> "1,234,567"
pub fn fmt_count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
