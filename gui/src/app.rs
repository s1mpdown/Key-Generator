//! App shell: header (title + account menu), tab bar, active panel,
//! notice line. Live Studio look: light, clean, tabbed — not OBS.

use std::time::Duration;

use eframe::egui::{self, Align, Button, Frame, Layout, Margin, RichText};

use crate::backend::StreamBackend;
use crate::model::{AppState, LiveStatus, Tab};
use crate::panels;
use crate::theme;

pub struct KeyGeneratorApp {
    state: AppState,
}

impl KeyGeneratorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, backend: Box<dyn StreamBackend>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            state: AppState::new(backend),
        }
    }
}

impl eframe::App for KeyGeneratorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.state.poll();
        if self.state.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if matches!(self.state.status, LiveStatus::Live) {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        self.header(ctx);
        self.tab_bar(ctx);
        self.notice_bar(ctx);

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(theme::BG)
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| match self.state.tab {
                Tab::Live => panels::live::show(ui, &mut self.state),
                Tab::Chat => panels::chat::show(ui, &mut self.state),
                Tab::Stats => panels::stats::show(ui, &mut self.state),
                Tab::Audience => panels::audience::show(ui, &mut self.state),
                Tab::Safety => panels::safety::show(ui, &mut self.state),
            });
    }
}

impl KeyGeneratorApp {
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::none()
                    .fill(theme::CARD)
                    .inner_margin(Margin::symmetric(20.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").size(16.0).color(theme::ACCENT));
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("TikTok Stream Key Generator")
                                .size(17.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            RichText::new("RTMP key for OBS — no capture, no encoder")
                                .size(11.5)
                                .color(theme::MUTED),
                        );
                    });

                    // Account menu, top right (as in the reference).
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let account_label = format!("{}  ▾", self.state.account.handle);
                        ui.menu_button(account_label, |ui| {
                            ui.label(
                                RichText::new(&self.state.account.display_name)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            ui.label(
                                RichText::new(&self.state.account.handle)
                                    .size(12.0)
                                    .color(theme::MUTED),
                            );
                            ui.separator();
                            // Login/session actions belong to the real backend.
                            let _ = ui.add_enabled(false, Button::new("Profile"));
                            let _ = ui.add_enabled(false, Button::new("Switch account"));
                            let _ = ui.add_enabled(false, Button::new("Sign out"));
                            ui.label(
                                RichText::new(if self.state.account.logged_in {
                                    format!(
                                        "can_be_live: {} · status: {}",
                                        self.state.account.can_be_live,
                                        self.state.account.application_status
                                    )
                                } else {
                                    "Login on the LIVE tab.".to_string()
                                })
                                .size(11.0)
                                .color(theme::MUTED),
                            );
                        });
                    });
                });
            });
    }

    fn tab_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("tabs")
            .frame(
                Frame::none()
                    .fill(theme::CARD)
                    .inner_margin(Margin::symmetric(20.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for &tab in Tab::ALL {
                        let selected = self.state.tab == tab;
                        let text = RichText::new(tab.label())
                            .size(14.5)
                            .strong()
                            .color(if selected { theme::ACCENT } else { theme::TEXT });
                        let button = Button::new(text)
                            .fill(if selected {
                                theme::ACCENT_SOFT
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .rounding(egui::Rounding::same(8.0));
                        if ui.add(button).clicked() {
                            self.state.tab = tab;
                        }
                    }

                    // Status pill on the right of the tab row.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (color, label) = match self.state.status {
                            LiveStatus::Offline => (theme::MUTED, "Offline"),
                            LiveStatus::Ready => (theme::TEAL, "Ready"),
                            LiveStatus::Live => (theme::ACCENT, "LIVE"),
                            LiveStatus::Paused => (theme::AMBER, "Paused"),
                        };
                        theme::status_dot(ui, color, label);
                    });
                });
            });
    }

    fn notice_bar(&mut self, ctx: &egui::Context) {
        let Some(notice) = self.state.notice.clone() else {
            return;
        };
        egui::TopBottomPanel::bottom("notice")
            .frame(
                Frame::none()
                    .fill(theme::TEXT)
                    .inner_margin(Margin::symmetric(20.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(notice).size(13.0).color(egui::Color32::WHITE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("Dismiss").color(egui::Color32::WHITE))
                                    .fill(egui::Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            self.state.notice = None;
                        }
                    });
                });
            });
    }
}
