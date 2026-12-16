//! Spec #194 : la fenêtre du combat entre joueurs, à la place du plateau de jeu ; les cartes se
//! jouent depuis la main, dans le panneau du bas, comme en combat.

use eframe::egui::{self, Color32, Frame};

use super::IterArcanumApp;
use super::widgets::{shortcut_button, toggle_button};
use super::window_cards::lone_card;
use crate::{
    Button, Command, DiscardToggle, DuelAction, DuelFighter, DuelResult, DuelScreen, DuelTargetRow,
    plain_text,
};

const DUEL_BACKGROUND: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
pub(super) const OUTCOME: Color32 = Color32::from_rgb(0xE8, 0xA0, 0x3C);
const FIGHTER_WIDTH: f32 = 220.0;
/// Spec #252 : le fond du bandeau d'action.
const ACTION_FILL: Color32 = Color32::from_rgb(0x3A, 0x30, 0x22);
/// Spec #252 (C7) : la durée du clignotement du bandeau, en secondes.
const FLASH_SECONDS: f64 = 1.2;
const PORTRAIT_SIZE: f32 = 64.0;

impl IterArcanumApp {
    /// « Voir le plateau » ou « Retour au combat », au-dessus du plateau (spec 031 ; spec #252,
    /// C16).
    pub(super) fn board_toggle(&mut self, ui: &mut egui::Ui, toggle: &Button) {
        let clicked = ui
            .horizontal(|ui| {
                ui.add_space(8.0);
                shortcut_button(ui, &toggle.label, toggle.shortcut.as_deref(), &self.catalog)
                    .clicked()
            })
            .inner;
        if clicked {
            self.client.command(toggle.command);
            ui.ctx().request_repaint();
        }
    }

    /// Spec #252 (C31) : « Défense finie : … », en tête du plateau.
    pub(super) fn duel_aftermath(&mut self, ui: &mut egui::Ui, line: &str) {
        Frame::NONE
            .fill(ACTION_FILL)
            .stroke(egui::Stroke::new(1.5, OUTCOME))
            .inner_margin(egui::Margin::symmetric(16, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(line)
                        .size(18.0)
                        .strong()
                        .color(Color32::WHITE),
                );
            });
    }

    /// Titre et barre des phases, bandeau d'action ; l'agresseur à gauche, le défenseur à droite,
    /// l'échange au centre.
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
                    // Spec #252 (C5) : la barre des phases, comme l'écran de combat.
                    for (index, step) in duel.phases.iter().enumerate() {
                        if index > 0 {
                            ui.label(egui::RichText::new("›").weak());
                        }
                        super::combat::phase_step(ui, index, step);
                    }
                    if let Some(passed) = &duel.passed {
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new(passed).italics().color(OUTCOME));
                    }
                    // Spec #252 (C16) : « Voir le plateau », au bout de la barre des phases.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(&duel.board_toggle.label).clicked() {
                            clicked = Some(duel.board_toggle.command);
                        }
                    });
                });
                if let Some(action) = &duel.action {
                    ui.add_space(8.0);
                    clicked = self.duel_action(ui, action).or(clicked);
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
                            clicked = self.duel_exchange(ui, duel).or(clicked);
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

    /// Spec #252 (C1, C2, C7) : la consigne en gros, le bouton principal à sa droite, la touche
    /// en infobulle ; le cadre clignote quand l'étape change sans changer de joueur.
    fn duel_action(&mut self, ui: &mut egui::Ui, action: &DuelAction) -> Option<Command> {
        let mut clicked = None;
        let now = ui.input(|input| input.time);
        let id = egui::Id::unique("duel_action_flash");
        let (seen, started) = ui
            .data(|data| data.get_temp::<(String, f64)>(id))
            .unwrap_or_default();
        let started = if seen == action.text {
            started
        } else {
            let started = if action.same_player {
                now
            } else {
                f64::NEG_INFINITY
            };
            ui.data_mut(|data| data.insert_temp(id, (action.text.clone(), started)));
            started
        };
        let elapsed = now - started;
        let stroke = if elapsed < FLASH_SECONDS {
            ui.ctx().request_repaint();
            // Trois éclats pendant la durée du clignotement.
            let pulse = (elapsed / FLASH_SECONDS * 3.0 * std::f64::consts::TAU).cos();
            egui::Stroke::new(if pulse > 0.0 { 4.0 } else { 1.5 }, OUTCOME)
        } else {
            egui::Stroke::new(1.5, OUTCOME)
        };
        Frame::NONE
            .fill(ACTION_FILL)
            .stroke(stroke)
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let size = egui::vec2(ui.available_width(), 40.0);
                ui.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            egui::RichText::new(&action.text)
                                .size(22.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(primary) = &action.primary
                                && let Some(command) = primary.command
                            {
                                let button = Button {
                                    label: primary.label.clone(),
                                    command,
                                    shortcut: primary.shortcut.clone(),
                                };
                                clicked = self.main_button(ui, &button).or(clicked);
                            }
                        });
                    },
                );
            });
        clicked
    }

    /// Le bouton principal, en gros sur fond orangé, sa touche en infobulle (C2, C25).
    fn main_button(&self, ui: &mut egui::Ui, button: &Button) -> Option<Command> {
        let response = ui.add(
            super::widgets::primary_button(egui::RichText::new(&button.label).size(18.0))
                .min_size(egui::vec2(180.0, 40.0)),
        );
        let response = match crate::hover_text(None, button.shortcut.as_deref(), &self.catalog) {
            Some(text) => response.on_hover_text(text),
            None => response,
        };
        response.clicked().then_some(button.command)
    }

    /// Spec #252 (C25) : le panneau de résultat, à la place de l'échange : le titre en gros, une
    /// ligne par conséquence, « Continuer ».
    fn duel_result(&mut self, ui: &mut egui::Ui, result: &DuelResult) -> Option<Command> {
        ui.label(
            egui::RichText::new(&result.title)
                .size(28.0)
                .strong()
                .color(OUTCOME),
        );
        ui.add_space(6.0);
        for line in &result.lines {
            self.marked_label(ui, line, |text| egui::RichText::new(text).size(16.0));
        }
        None
    }

    fn duel_fighter(&mut self, ui: &mut egui::Ui, fighter: &DuelFighter) {
        Frame::NONE
            .fill(PANEL_FILL)
            // Spec #252 (C6) : la colonne du joueur qui agit est encadrée.
            .stroke(if fighter.acting {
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
                    // Spec #252 (C17) : rôle, armure, Gloire et niveau, main, Blessures reçues.
                    ui.label(egui::RichText::new(&fighter.role).color(OUTCOME));
                    self.marked_label(ui, &fighter.armor, egui::RichText::new);
                    self.marked_label(ui, &fighter.fame, egui::RichText::new);
                    ui.label(&fighter.hand);
                    ui.label(&fighter.wounds);
                    if !fighter.units.is_empty() {
                        ui.add_space(4.0);
                    }
                    for unit in &fighter.units {
                        self.marked_label(ui, unit, egui::RichText::new);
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
                if let Some(result) = &duel.result {
                    clicked = self.duel_result(ui, result);
                }
                if let Some(attack) = duel.attack.as_ref().filter(|_| duel.result.is_none()) {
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
                // Spec #252 (C10, C11) : ce que donne la parade, avant de la valider.
                if let Some(reduction) = &duel.reduction {
                    ui.label(egui::RichText::new(reduction).size(15.0).strong());
                }
                for line in &duel.block_outcome {
                    ui.label(egui::RichText::new(line).size(15.0).color(OUTCOME));
                }
                if let Some(damage) = &duel.damage_left {
                    ui.label(egui::RichText::new(damage).strong());
                }
                if !duel.targets.is_empty() {
                    clicked = self.duel_targets(ui, &duel.targets).or(clicked);
                }
                if let Some(outcome) = duel.outcome.as_ref().filter(|_| duel.result.is_none()) {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(outcome).strong().color(OUTCOME));
                }
                if !duel.history.is_empty() {
                    ui.add_space(8.0);
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("duel_history")
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for section in &duel.history {
                                if !section.title.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(&section.title).strong());
                                }
                                for line in &section.lines {
                                    ui.label(format!("   {line}"));
                                }
                            }
                        });
                }
            });
        clicked
    }

    /// Spec #252 (C12 à C14) : la liste fixe des cibles, l'effet à droite du bouton et en
    /// infobulle, la carte de l'artefact au survol.
    fn duel_targets(&mut self, ui: &mut egui::Ui, targets: &[DuelTargetRow]) -> Option<Command> {
        let mut clicked = None;
        let thumbnails = self.thumbnails(
            ui.ctx(),
            targets
                .iter()
                .filter_map(|row| row.card_view.as_ref())
                .map(|card| card.illustration),
        );
        ui.add_space(4.0);
        egui::Grid::new("duel_targets")
            .num_columns(2)
            .spacing(egui::vec2(12.0, 6.0))
            .show(ui, |ui| {
                for row in targets {
                    let text = match &row.done {
                        Some(done) => egui::RichText::new(format!("{}   {done}", row.label)).weak(),
                        None => egui::RichText::new(&row.label).size(15.0),
                    };
                    let response = ui.add_enabled(
                        row.command.is_some(),
                        egui::Button::new(text).min_size(egui::vec2(260.0, 28.0)),
                    );
                    let response = match &row.card_view {
                        Some(card) => {
                            let catalog = &self.catalog;
                            let show =
                                |ui: &mut egui::Ui| lone_card(ui, card, &thumbnails, catalog);
                            response.on_hover_ui(show).on_disabled_hover_ui(show)
                        }
                        None => response
                            .on_hover_text(&row.effect)
                            .on_disabled_hover_text(&row.effect),
                    };
                    if response.clicked() {
                        clicked = row.command;
                    }
                    ui.add(egui::Label::new(egui::RichText::new(&row.effect).weak()).wrap());
                    ui.end_row();
                }
            });
        clicked
    }
}
