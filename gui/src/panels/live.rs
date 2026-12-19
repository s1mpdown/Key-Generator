//! LIVE tab: stream-setup form (left) + connection panel (right),
//! mirroring the TikTok Live Studio reference layout.

use eframe::egui::{self, Button, Color32, RichText, Rounding, TextEdit};

use crate::model::{AppState, ClientMode, Game, LiveStatus, Region, Topic};
use crate::theme;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        theme::stub_banner(ui, "Unofficial Streamlabs API: login in browser, token stays in memory only. Go Live creates the TikTok room — have OBS ready, paste URL+key, Start Streaming. Never show the key on stream.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let label = if state.account.logged_in { format!("Logged in {} (can_be_live: {})", state.account.handle, state.account.can_be_live) } else { "Not logged in".to_string() };
            ui.label(RichText::new(label).strong());
            if ui.add_enabled(state.busy.is_none(), Button::new(if state.account.logged_in { "Re-login" } else { "Login with Streamlabs" })).clicked() { state.login(); }
            if let Some(busy) = &state.busy { ui.spinner(); ui.label(busy.clone()); }
        });
        ui.add_space(14.0);

        if ui.available_width() > 980.0 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(520.0);
                    setup_card(ui, state);
                });
                ui.vertical(|ui| {
                    ui.set_width(430.0);
                    connection_card(ui, state);
                    ui.add_space(14.0);
                    actions_card(ui, state);
                });
            });
        } else {
            setup_card(ui, state);
            ui.add_space(14.0);
            connection_card(ui, state);
            ui.add_space(14.0);
            actions_card(ui, state);
        }
    });
}

fn setup_card(ui: &mut egui::Ui, state: &mut AppState) {
    theme::card(
        ui,
        "Stream setup",
        Some("Shown to viewers when you go live."),
        |ui| {
            theme::field_label(ui, "Title");
            ui.add(
                TextEdit::singleline(&mut state.form.title)
                    .hint_text("e.g. Le Mans Ultimate endurance — come say hi")
                    .desired_width(f32::INFINITY),
            );
            let title_len = state.form.title.chars().count();
            let count_color = if title_len > 100 {
                theme::ACCENT
            } else {
                theme::MUTED
            };
            ui.label(
                RichText::new(format!("{title_len}/100"))
                    .size(11.5)
                    .color(count_color),
            );
            ui.add_space(6.0);

            theme::field_label(ui, "Topic");
            egui::ComboBox::from_id_salt("topic")
                .selected_text(state.form.topic.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for &topic in Topic::ALL {
                        ui.selectable_value(&mut state.form.topic, topic, topic.label());
                    }
                });
            ui.add_space(6.0);

            theme::field_label(ui, "Game");
            ui.add_enabled_ui(state.form.topic == Topic::Gaming, |ui| {
                egui::ComboBox::from_id_salt("game")
                    .selected_text(state.form.game.label())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for &game in Game::ALL {
                            ui.selectable_value(&mut state.form.game, game, game.label());
                        }
                    });
            });
            if state.form.topic != Topic::Gaming {
                ui.label(
                    RichText::new("Game applies to the Gaming topic only.")
                        .size(11.5)
                        .color(theme::MUTED),
                );
            }
            ui.add_space(6.0);

            theme::field_label(ui, "TikTok game category (live search)");
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut state.category_query)
                        .desired_width((ui.available_width() - 110.0).max(140.0)),
                );
                if ui
                    .add_enabled(
                        state.account.logged_in && state.busy.is_none(),
                        Button::new("Search"),
                    )
                    .clicked()
                {
                    state.search_categories();
                }
            });
            ui.label(RichText::new(format!("Selected: {} — Le Mans Ultimate has no TikTok category (yet), so Other + LMU in title is the preset; search auto-checks after login.", state.form.category_name)).size(11.5).color(theme::MUTED));
            for cat in state.categories.clone() {
                if ui
                    .selectable_label(
                        state.form.category_id == cat.game_mask_id
                            && state.form.category_name == cat.name,
                        &cat.name,
                    )
                    .clicked()
                {
                    state.form.category_id = cat.game_mask_id.clone();
                    state.form.category_name = cat.name.clone();
                }
            }
            ui.checkbox(&mut state.form.mature, "Mature audience (18+)");
            ui.add_space(6.0);
            theme::field_label(ui, "Client mode");
            egui::ComboBox::from_id_salt("client_mode")
                .selected_text(state.form.client_mode.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for &mode in ClientMode::ALL {
                        ui.selectable_value(&mut state.form.client_mode, mode, mode.label());
                    }
                });
            ui.label(
                RichText::new(
                    "The app that pushes video. This generator never captures or encodes.",
                )
                .size(11.5)
                .color(theme::MUTED),
            );
            ui.add_space(6.0);

            theme::field_label(ui, "Region");
            egui::ComboBox::from_id_salt("region")
                .selected_text(state.form.region.label())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for &region in Region::ALL {
                        ui.selectable_value(&mut state.form.region, region, region.label());
                    }
                });
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.checkbox(&mut state.form.replay, "");
                ui.vertical(|ui| {
                    ui.label(RichText::new("Replay").size(13.0).strong());
                    ui.label(
                        RichText::new("Let viewers watch a replay after the stream ends.")
                            .size(11.5)
                            .color(theme::MUTED),
                    );
                });
            });
        },
    );
}

fn connection_card(ui: &mut egui::Ui, state: &mut AppState) {
    theme::card(
        ui,
        "Stream connection",
        Some("Paste the URL and key into OBS → Settings → Stream."),
        |ui| {
            let generate_label = if state.credentials.is_some() {
                "LIVE room created"
            } else {
                "Go Live — generate stream key"
            };
            let generate = Button::new(
                RichText::new(generate_label)
                    .size(14.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(theme::TEXT)
            .rounding(Rounding::same(8.0))
            .min_size(egui::vec2(ui.available_width(), 38.0));
            if ui
                .add_enabled(
                    state.form.title_valid()
                        && state.account.logged_in
                        && state.account.can_be_live
                        && state.credentials.is_none()
                        && state.busy.is_none(),
                    generate,
                )
                .on_disabled_hover_text("Login, can_be_live, and a title required")
                .clicked()
            {
                state.generate_key();
            }
            ui.add_space(10.0);

            match state.credentials.clone() {
                Some(credentials) => {
                    if copy_field(ui, "Stream URL", &credentials.stream_url, false) {
                        state.notice = Some("Copied stream URL.".to_owned());
                    }
                    ui.add_space(6.0);
                    if copy_field(ui, "Stream key", &credentials.stream_key, !state.show_key) {
                        state.notice = Some("Copied stream key — keep it secret.".to_owned());
                    }
                    ui.checkbox(&mut state.show_key, "Show stream key");
                    ui.add_space(6.0);
                    if copy_field(ui, "Share URL", &credentials.share_url, false) {
                        state.notice = Some("Copied share URL.".to_owned());
                    }
                }
                None => {
                    for label in ["Stream URL", "Stream key", "Share URL"] {
                        theme::field_label(ui, label);
                        let mut placeholder = "— generate a key first —".to_owned();
                        ui.add(
                            TextEdit::singleline(&mut placeholder)
                                .interactive(false)
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                    }
                }
            }

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Proxy status").size(13.0).strong());
                let (color, text) = if state.proxy.connected {
                    (theme::GREEN, state.proxy.label.as_str())
                } else {
                    (theme::MUTED, state.proxy.label.as_str())
                };
                ui.label(RichText::new("●").size(11.0).color(color));
                ui.label(RichText::new(text).size(13.0).color(theme::MUTED));
            });
        },
    );
}

/// Read-only field with a Copy button. Returns true when copied.
fn copy_field(ui: &mut egui::Ui, label: &str, value: &str, masked: bool) -> bool {
    theme::field_label(ui, label);
    let mut copied = false;
    ui.horizontal(|ui| {
        let mut display = value.to_owned();
        ui.add(
            TextEdit::singleline(&mut display)
                .interactive(false)
                .password(masked)
                .desired_width((ui.available_width() - 84.0).max(120.0)),
        );
        if ui
            .add(Button::new("Copy").min_size(egui::vec2(72.0, 30.0)))
            .clicked()
        {
            ui.ctx().copy_text(value.to_owned());
            copied = true;
        }
    });
    copied
}

fn actions_card(ui: &mut egui::Ui, state: &mut AppState) {
    theme::card(ui, "Broadcast", None, |ui| {
        let (color, status_text) = match state.status {
            LiveStatus::Offline => (theme::MUTED, "Offline".to_owned()),
            LiveStatus::Ready => (theme::TEAL, "Ready to go live".to_owned()),
            LiveStatus::Live => (theme::ACCENT, "LIVE".to_owned()),
            LiveStatus::Paused => (theme::AMBER, "Paused".to_owned()),
        };
        ui.horizontal(|ui| {
            theme::status_dot(ui, color, &status_text);
            if let Some(elapsed) = state.elapsed() {
                ui.label(
                    RichText::new(crate::model::fmt_duration(elapsed))
                        .size(13.0)
                        .color(theme::MUTED),
                );
            }
        });
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            let go_live = Button::new(
                RichText::new("Go Live")
                    .size(15.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(theme::ACCENT)
            .rounding(Rounding::same(8.0))
            .min_size(egui::vec2(150.0, 42.0));
            let can_go_live = false; // room creation IS go-live (button above)
            if ui
                .add_enabled(can_go_live, go_live)
                .on_disabled_hover_text("Use Go Live — generate stream key above")
                .clicked()
            {
                state.generate_key();
            }

            let pause_label = if state.status == LiveStatus::Paused {
                "Resume"
            } else {
                "Pause"
            };
            let pause = Button::new(RichText::new(pause_label).size(15.0).strong())
                .rounding(Rounding::same(8.0))
                .min_size(egui::vec2(120.0, 42.0));
            let can_pause = false; // no pause endpoint: use OBS BRB scene
            let can_end = state.status == LiveStatus::Live && state.busy.is_none();
            let _ = ui
                .add_enabled(can_pause, pause)
                .on_disabled_hover_text("No pause API — switch OBS to BRB scene");

            if can_end
                && ui
                    .add(
                        Button::new(RichText::new("End").size(15.0).color(theme::ACCENT))
                            .rounding(Rounding::same(8.0))
                            .min_size(egui::vec2(80.0, 42.0)),
                    )
                    .clicked()
            {
                state.end_stream();
            }
        });

        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Go Live (above) creates the room + key; press Start Streaming in OBS. Pause = OBS BRB scene (no pause API). End here + stop OBS.",
            )
            .size(11.5)
            .color(theme::MUTED),
        );
    });
}
