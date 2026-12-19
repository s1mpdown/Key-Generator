//! Chat tab — placeholder panel wired to `AppState::chat` / backend trait.

use eframe::egui::{self, Button, RichText, TextEdit};

use crate::model::AppState;
use crate::theme;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    theme::card(
        ui,
        "Chat",
        Some("Chat/gift viewer not connected yet — key generator is live first. No fake messages."),
        |ui| {
            if let Some(pinned) = &state.pinned_message {
                theme::stub_banner(ui, &format!("Pinned: {pinned}"));
                ui.add_space(8.0);
            }

            egui::ScrollArea::vertical()
                .max_height(420.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if state.chat.is_empty() {
                        ui.label(
                            RichText::new("No messages yet. Chat appears here once you are live.")
                                .color(theme::MUTED),
                        );
                    }
                    for message in &state.chat {
                        ui.horizontal_wrapped(|ui| {
                            let name_color = if message.is_moderator {
                                theme::TEAL
                            } else {
                                theme::TEXT
                            };
                            ui.label(
                                RichText::new(format!("{}:", message.user))
                                    .strong()
                                    .color(name_color),
                            );
                            ui.label(&message.text);
                        });
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let input = ui.add(
                    TextEdit::singleline(&mut state.chat_input)
                        .hint_text("Send a message to chat…")
                        .desired_width((ui.available_width() - 96.0).max(160.0)),
                );
                let send_clicked = ui
                    .add(Button::new("Send").min_size(egui::vec2(84.0, 32.0)))
                    .clicked();
                let enter_pressed =
                    input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if send_clicked || enter_pressed {
                    state.send_chat();
                }
            });
        },
    );
}
