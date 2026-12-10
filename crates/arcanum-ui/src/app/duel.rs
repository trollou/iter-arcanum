//! Spec #194 : la fenêtre du combat entre joueurs, à la place du plateau de jeu ; les cartes se
//! jouent depuis la main, dans le panneau du bas, comme en combat.

use eframe::egui::{self, Color32, Frame};

use super::IterArcanumApp;
use super::widgets::toggle_button;
use crate::{Command, DiscardToggle, DuelFighter, DuelScreen, plain_text};

const DUEL_BACKGROUND: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
const OUTCOME: Color32 = Color32::from_rgb(0xE8, 0xA0, 0x3C);
const FIGHTER_WIDTH: f32 = 220.0;
const ACTION_FILL: Color32 = Color32::from_rgb(0x3A, 0x30, 0x22);
const PORTRAIT_SIZE: f32 = 64.0;

impl IterArcanumApp {
    /// MAQUETTE #252 : barre des phases, bandeau d'action, colonnes, échange ou résultat, historique.
    pub(super) fn duel_area(&mut self, ui: &mut egui::Ui, duel: &DuelScreen) {
        let mut clicked = None;
        let mock = &duel.mock;
        Frame::NONE
            .fill(DUEL_BACKGROUND)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    ui.heading(&duel.title);
                    ui.add_space(16.0);
                    for (index, step) in mock.phases.iter().enumerate() {
                        if index > 0 {
                            ui.label(egui::RichText::new("›").weak());
                        }
                        super::combat::phase_step(ui, index, step);
                    }
                    if let Some(passed) = &mock.passed {
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new(passed).italics().color(OUTCOME));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let _ = ui.button(self.catalog.text("combat.show_board"));
                    });
                });
                ui.add_space(8.0);
                if !mock.action.is_empty() {
                    Frame::NONE
                        .fill(ACTION_FILL)
                        .stroke(egui::Stroke::new(1.5, OUTCOME))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&mock.action)
                                        .size(22.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if let Some(button) = &mock.button {
                                            let text = match &button.shortcut {
                                                Some(key) => format!("{}   {key}", button.label),
                                                None => button.label.clone(),
                                            };
                                            let response = ui.add(
                                                egui::Button::new(
                                                    egui::RichText::new(text)
                                                        .size(18.0)
                                                        .strong()
                                                        .color(Color32::BLACK),
                                                )
                                                .fill(OUTCOME)
                                                .min_size(egui::vec2(180.0, 40.0)),
                                            );
                                            if response.clicked() {
                                                clicked = Some(button.command);
                                            }
                                        }
                                    },
                                );
                            });
                        });
                }
                if let Some(line) = &duel.knocked_out {
                    ui.label(egui::RichText::new(line).color(OUTCOME));
                }
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    if let Some(fighter) = duel.fighters.first() {
                        self.duel_fighter_mock(ui, fighter, mock, 0);
                    }
                    let width = (ui.available_width() - FIGHTER_WIDTH - 16.0).max(240.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, ui.available_height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            clicked = self.duel_exchange(ui, duel).or(clicked);
                        },
                    );
                    if let Some(fighter) = duel.fighters.get(1) {
                        self.duel_fighter_mock(ui, fighter, mock, 1);
                    }
                });
            });
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
    }

    fn duel_fighter_mock(
        &mut self,
        ui: &mut egui::Ui,
        fighter: &DuelFighter,
        mock: &crate::screen::DuelMock,
        index: usize,
    ) {
        let acting = mock.acting == Some(index);
        Frame::NONE
            .fill(PANEL_FILL)
            .stroke(if acting {
                egui::Stroke::new(2.0, OUTCOME)
            } else {
                egui::Stroke::NONE
            })
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.set_width(FIGHTER_WIDTH);
                ui.vertical(|ui| {
                    self.figure(
                        ui,
                        fighter.portrait.image,
                        fighter.portrait.fallback,
                        PORTRAIT_SIZE,
                    );
                    ui.strong(&fighter.title);
                    self.marked_label(ui, &fighter.armor, egui::RichText::new);
                    for line in mock.fighter_lines.get(index).into_iter().flatten() {
                        ui.label(line);
                    }
                    if !fighter.units.is_empty() {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Unités").strong());
                    }
                    for unit in &fighter.units {
                        self.marked_label(ui, unit, egui::RichText::new);
                    }
                });
            });
    }

    fn duel_fighter(&mut self, ui: &mut egui::Ui, fighter: &DuelFighter) {
        Frame::NONE
            .fill(PANEL_FILL)
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.set_width(FIGHTER_WIDTH);
                ui.vertical(|ui| {
                    self.figure(
                        ui,
                        fighter.portrait.image,
                        fighter.portrait.fallback,
                        PORTRAIT_SIZE,
                    );
                    ui.strong(&fighter.title);
                    self.marked_label(ui, &fighter.armor, egui::RichText::new);
                    for unit in &fighter.units {
                        self.marked_label(ui, unit, |text| egui::RichText::new(text).small());
                    }
                });
            });
    }

    /// MAQUETTE #252 : l'échange (ou le résultat), puis l'historique par phase.
    fn duel_exchange(&mut self, ui: &mut egui::Ui, duel: &DuelScreen) -> Option<Command> {
        let mut clicked = None;
        let mock = &duel.mock;
        let empty = mock.result.is_none()
            && duel.attack.is_none()
            && duel.cards.is_empty()
            && mock.block_lines.is_empty()
            && mock.rows.is_empty()
            && duel.effect_targets.is_empty();
        if !empty {
            Frame::NONE
                .fill(PANEL_FILL)
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some((title, lines)) = &mock.result {
                        ui.label(
                            egui::RichText::new(title)
                                .size(28.0)
                                .strong()
                                .color(OUTCOME),
                        );
                        ui.add_space(6.0);
                        for line in lines {
                            ui.label(egui::RichText::new(line).size(16.0));
                        }
                        ui.add_space(10.0);
                        let _ = ui.add(
                            egui::Button::new(
                                egui::RichText::new("Continuer   Entrée")
                                    .size(18.0)
                                    .strong()
                                    .color(Color32::BLACK),
                            )
                            .fill(OUTCOME)
                            .min_size(egui::vec2(180.0, 40.0)),
                        );
                        return;
                    }
                    if let Some(attack) = &duel.attack {
                        ui.label(egui::RichText::new(attack).size(16.0).strong());
                    }
                    for line in &duel.cancelled {
                        ui.label(egui::RichText::new(line).weak());
                    }
                    if !duel.cards.is_empty() {
                        ui.add(egui::Label::new(duel.cards.join(", ")).wrap());
                    }
                    if !duel.effect_targets.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(self.catalog.text("combat.target"));
                            for toggle in &duel.effect_targets {
                                let shown = DiscardToggle {
                                    label: plain_text(
                                        &toggle.label.replace(
                                            "[[armor]]",
                                            &format!(
                                                "{} ",
                                                self.catalog.text(crate::Icon::Armor.name_key())
                                            ),
                                        ),
                                        &self.catalog,
                                    ),
                                    ..toggle.clone()
                                };
                                if let Some(command) = toggle_button(ui, &shown) {
                                    clicked = Some(command);
                                }
                            }
                        });
                    }
                    for (index, line) in mock.block_lines.iter().enumerate() {
                        let text = egui::RichText::new(line).size(15.0);
                        ui.label(if index + 1 == mock.block_lines.len() {
                            text.color(OUTCOME)
                        } else {
                            text.strong()
                        });
                    }
                    if !mock.rows.is_empty() {
                        ui.add_space(4.0);
                        egui::Grid::new("duel_targets")
                            .num_columns(2)
                            .spacing(egui::vec2(12.0, 6.0))
                            .show(ui, |ui| {
                                for (label, tip, command, done) in &mock.rows {
                                    let text = if *done {
                                        egui::RichText::new(format!("{label}   fait")).weak()
                                    } else {
                                        egui::RichText::new(label).size(15.0)
                                    };
                                    let response = ui
                                        .add_enabled(
                                            command.is_some(),
                                            egui::Button::new(text)
                                                .min_size(egui::vec2(260.0, 28.0)),
                                        )
                                        .on_hover_text(tip)
                                        .on_disabled_hover_text(tip);
                                    if response.clicked() {
                                        clicked = *command;
                                    }
                                    ui.label(egui::RichText::new(tip).weak());
                                    ui.end_row();
                                }
                            });
                    }
                });
            ui.add_space(8.0);
        }
        if !mock.history.is_empty() {
            Frame::NONE
                .fill(PANEL_FILL)
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(ui.available_height() - 24.0);
                    egui::ScrollArea::vertical()
                        .id_salt("duel_history")
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for (title, lines) in &mock.history {
                                if !title.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(title).strong());
                                }
                                for line in lines {
                                    ui.label(format!("   {line}"));
                                }
                            }
                        });
                });
        }
        clicked
    }
}
