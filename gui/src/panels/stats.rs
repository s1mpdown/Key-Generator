//! Stats tab — placeholder panel wired to `StatsSnapshot`.

use eframe::egui::{self, Frame, Margin, RichText, Rounding, Stroke};

use crate::model::{AppState, LiveStatus};
use crate::theme;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    theme::card(
        ui,
        "Stats",
        Some("Live numbers from the backend once streaming; zeros while offline."),
        |ui| {
            let stats = state.stats;
            let tiles: [(&str, u64); 6] = [
                ("Viewers now", stats.viewers),
                ("Peak viewers", stats.peak_viewers),
                ("Likes", stats.likes),
                ("Comments", stats.comments),
                ("New followers", stats.new_followers),
                ("Diamonds", stats.diamonds),
            ];

            for row in tiles.chunks(3) {
                ui.horizontal(|ui| {
                    for (label, value) in row {
                        Frame::none()
                            .fill(theme::BG)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.set_width(180.0);
                                ui.label(
                                    RichText::new(theme::fmt_count(*value))
                                        .size(24.0)
                                        .strong()
                                        .color(theme::TEXT),
                                );
                                ui.label(RichText::new(*label).size(12.5).color(theme::MUTED));
                            });
                    }
                });
                ui.add_space(4.0);
            }

            ui.add_space(6.0);
            let status_line = match state.status {
                LiveStatus::Live => match state.elapsed() {
                    Some(elapsed) => format!(
                        "Streaming for {} — stats refresh from the backend.",
                        crate::model::fmt_duration(elapsed)
                    ),
                    None => "Streaming — stats refresh from the backend.".to_owned(),
                },
                LiveStatus::Paused => "Paused — stats are frozen.".to_owned(),
                _ => "Offline — go live to start collecting stats.".to_owned(),
            };
            ui.label(RichText::new(status_line).size(12.5).color(theme::MUTED));
        },
    );
}
