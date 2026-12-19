//! Audience tab — placeholder panel wired to `AudienceSnapshot`.

use eframe::egui::{self, ProgressBar, RichText};

use crate::model::{AppState, NamedShare};
use crate::theme;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        theme::card(
            ui,
            "Audience",
            Some("Sample breakdown from the stub backend; real data arrives with the backend."),
            |ui| {
                share_section(ui, "Top regions", &state.audience.regions);
                ui.add_space(10.0);
                share_section(ui, "Age", &state.audience.age_groups);
                ui.add_space(10.0);
                share_section(ui, "Gender", &state.audience.gender);
            },
        );
    });
}

fn share_section(ui: &mut egui::Ui, title: &str, shares: &[NamedShare]) {
    theme::field_label(ui, title);
    if shares.is_empty() {
        ui.label(RichText::new("No data yet.").color(theme::MUTED));
        return;
    }
    for share in shares {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&share.label).size(13.0));
            ui.add(
                ProgressBar::new(share.share.clamp(0.0, 1.0))
                    .desired_width(320.0)
                    .text(format!("{:.0}%", share.share * 100.0)),
            );
        });
    }
}
