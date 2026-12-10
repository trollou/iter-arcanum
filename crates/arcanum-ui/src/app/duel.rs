//! Spec #194 : la fenêtre du combat entre joueurs, à la place du plateau de jeu ; les cartes se
//! jouent depuis la main, dans le panneau du bas, comme en combat.

use eframe::egui::{self, Color32, Frame};

use super::IterArcanumApp;
use super::widgets::{enabled_shortcut_button, shortcut_button, toggle_button};
use crate::{Command, DiscardToggle, DuelFighter, DuelScreen, plain_text};

const DUEL_BACKGROUND: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
const OUTCOME: Color32 = Color32::from_rgb(0xE8, 0xA0, 0x3C);
const FIGHTER_WIDTH: f32 = 200.0;
const PORTRAIT_SIZE: f32 = 64.0;

impl IterArcanumApp {
    /// Titre, phase et étape ; l'agresseur à gauche, le défenseur à droite, l'échange au centre.
    pub(super) fn duel_area(&mut self, ui: &mut egui::Ui, duel: &DuelScreen) {
        let mut clicked = None;
        Frame::NONE
            .fill(DUEL_BACKGROUND)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    ui.heading(&duel.title);
                    ui.add_space(16.0);
                    ui.label(egui::RichText::new(&duel.phase).strong());
                    if !duel.step.is_empty() {
                        ui.label("·");
                        ui.label(&duel.step);
                    }
                });
                if let Some(line) = &duel.siege_only {
                    ui.label(egui::RichText::new(line).weak());
                }
                if let Some(line) = &duel.knocked_out {
                    ui.label(egui::RichText::new(line).color(OUTCOME));
                }
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    if let Some(fighter) = duel.fighters.first() {
                        self.duel_fighter(ui, fighter);
                    }
                    let width = (ui.available_width() - FIGHTER_WIDTH - 16.0).max(240.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, ui.available_height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            clicked = self.duel_exchange(ui, duel);
                        },
                    );
                    if let Some(fighter) = duel.fighters.get(1) {
                        self.duel_fighter(ui, fighter);
                    }
                });
            });
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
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

    /// L'attaque, la parade, les dégâts et leurs boutons, puis l'historique et l'issue.
    fn duel_exchange(&mut self, ui: &mut egui::Ui, duel: &DuelScreen) -> Option<Command> {
        let mut clicked = None;
        Frame::NONE
            .fill(PANEL_FILL)
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(attack) = &duel.attack {
                    ui.label(egui::RichText::new(attack).strong());
                }
                // Spec #228 (C30) : les parts annulées de l'attaque.
                for line in &duel.cancelled {
                    ui.label(egui::RichText::new(line).weak());
                }
                if !duel.cards.is_empty() {
                    ui.add(egui::Label::new(duel.cards.join(", ")).wrap());
                }
                // Spec #228 (C28) : les unités de l'autre que visent les effets, à cocher.
                if !duel.effect_targets.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(self.catalog.text("combat.target"));
                        for toggle in &duel.effect_targets {
                            let shown = DiscardToggle {
                                // Le repère d'armure devient son nom : « (Armure 4) ».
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
                if let Some(reduction) = &duel.reduction {
                    ui.label(reduction);
                }
                if let Some(damage) = &duel.damage_left {
                    ui.label(egui::RichText::new(damage).strong());
                }
                ui.horizontal_wrapped(|ui| {
                    for target in &duel.targets {
                        let response = enabled_shortcut_button(
                            ui,
                            target.command.is_some(),
                            &target.label,
                            None,
                            &self.catalog,
                        );
                        if response.clicked() {
                            clicked = target.command;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    for button in duel.end_damage.iter().chain(&duel.resolve) {
                        let response = shortcut_button(
                            ui,
                            &button.label,
                            button.shortcut.as_deref(),
                            &self.catalog,
                        );
                        if response.clicked() {
                            clicked = Some(button.command);
                        }
                    }
                });
                if let Some(outcome) = &duel.outcome {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(outcome).strong().color(OUTCOME));
                }
                if !duel.history.is_empty() {
                    ui.add_space(8.0);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("duel_history")
                        .show(ui, |ui| {
                            for line in &duel.history {
                                ui.label(line);
                            }
                        });
                }
            });
        clicked
    }
}
