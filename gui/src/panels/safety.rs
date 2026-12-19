//! Safety tab — placeholder panel wired to `SafetySettings` + backend save.

use eframe::egui::{self, Button, Color32, RichText, TextEdit};

use crate::model::AppState;
use crate::theme;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        theme::card(
            ui,
            "Safety",
            Some("Chat moderation for your LIVE room. Saved through the backend."),
            |ui| {
                toggle(
                    ui,
                    &mut state.safety.comment_filter,
                    "Comment filter",
                    "Hide comments that match TikTok's filtered-words list.",
                );
                toggle(
                    ui,
                    &mut state.safety.follower_only_chat,
                    "Followers-only chat",
                    "Only followers can comment during the stream.",
                );
                toggle(
                    ui,
                    &mut state.safety.mute_spam_accounts,
                    "Mute spam accounts",
                    "Automatically mute accounts flagged for spam behaviour.",
                );

                ui.add_space(10.0);
                theme::field_label(ui, "Blocked keywords");
                ui.label(
                    RichText::new("One keyword per line. Comments containing them are hidden.")
                        .size(11.5)
                        .color(theme::MUTED),
                );
                ui.add(
                    TextEdit::multiline(&mut state.safety.blocked_keywords)
                        .hint_text("keyword\nanother keyword")
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(12.0);
                let save = Button::new(
                    RichText::new("Save safety settings")
                        .size(14.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(theme::ACCENT)
                .rounding(egui::Rounding::same(8.0))
                .min_size(egui::vec2(210.0, 38.0));
                if ui.add(save).clicked() {
                    state.save_safety();
                }
            },
        );
    });
}

fn toggle(ui: &mut egui::Ui, value: &mut bool, title: &str, description: &str) {
    ui.horizontal(|ui| {
        ui.checkbox(value, "");
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).strong());
            ui.label(RichText::new(description).size(11.5).color(theme::MUTED));
        });
    });
    ui.add_space(6.0);
}
