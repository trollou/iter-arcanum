//! Écran de combat (spec 031) : phases, cartes d'ennemis, attaque ou parade en cours.

use super::widgets::{shortcut_button, toggle_button};
use eframe::egui::{self, Color32, Frame, Rect, Sense, Stroke, Vec2, vec2};

use super::board::{figure_base_overhang, paint_figure_base, standing_image_rect};
use super::{CHOICE_STROKE, IterArcanumApp, RESISTANCE_TEXT, SWATCH_STROKE, TILE_STROKE, full_uv};
use crate::{CombatScreen, Command, EnemyCard, ImagePaint, StepState};

/// Écran de combat (spec 031), couleurs et tailles provisoires.
const COMBAT_BACKGROUND: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const CURRENT_PHASE: Color32 = Color32::from_rgb(0x4D, 0x8B, 0xE0);
const DONE_PHASE: Color32 = Color32::from_rgb(0x5A, 0xA0, 0x5A);
const ENEMY_CARD_WIDTH: f32 = 340.0;
const ENEMY_TOKEN_SIZE: f32 = 72.0;
const ENGAGED_STROKE: Stroke = Stroke {
    width: 3.0,
    color: CHOICE_STROKE,
};

impl IterArcanumApp {
    /// Écran de combat (spec 031) : phases, cartes d'ennemis, attaque ou parade en cours ; la
    /// main et les unités sont dans le panneau du bas (spec 073, C37).
    pub(super) fn combat_area(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) {
        let mut clicked = None;
        Frame::NONE
            .fill(COMBAT_BACKGROUND)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(&combat.title);
                        ui.add_space(12.0);
                        let mut phases: Option<egui::Rect> = None;
                        for (index, step) in combat.phases.iter().enumerate() {
                            if index > 0 {
                                ui.weak("›");
                            }
                            // Les polices d'egui n'ont pas de coche : elle est dessinée.
                            if step.state == StepState::Done {
                                check_mark(ui);
                            }
                            let text = egui::RichText::new(&step.label);
                            let label = ui.label(match step.state {
                                StepState::Current => text.strong().color(CURRENT_PHASE),
                                StepState::Done => text,
                                StepState::Upcoming => text.weak(),
                            });
                            phases = Some(phases.map_or(label.rect, |rect| rect.union(label.rect)));
                        }
                        // Spec #156, 2.3 : la barre des phases visée par le tutoriel.
                        if let Some(rect) = phases {
                            super::tutorial::mark(
                                ui.ctx(),
                                crate::TutorialTarget::CombatPhases,
                                rect,
                            );
                        }
                        ui.add_space(12.0);
                        if let Some(button) = &combat.phase_button {
                            let response = shortcut_button(
                                ui,
                                &button.label,
                                button.shortcut.as_deref(),
                                &self.catalog,
                            );
                            super::tutorial::mark_command(
                                ui.ctx(),
                                Some(button.command),
                                response.rect,
                            );
                            if response.clicked() {
                                clicked = Some(button.command);
                            }
                        }
                        if shortcut_button(
                            ui,
                            &combat.board_toggle.label,
                            combat.board_toggle.shortcut.as_deref(),
                            &self.catalog,
                        )
                        .clicked()
                        {
                            clicked = Some(combat.board_toggle.command);
                        }
                    });
                    // Spec 044 : au donjon et au tombeau, les règles de Nuit et le combat seul, en
                    // tête de l'écran.
                    if let Some(note) = &combat.night_rules {
                        ui.colored_label(CHOICE_STROKE, note);
                    }
                    if let (Some(note), Some(_)) = (&combat.units_excluded, &combat.night_rules) {
                        ui.colored_label(CHOICE_STROKE, note);
                    }
                    // Spec 033, Q1 : l'invocation est un point de non-retour.
                    if let Some(warning) = &combat.summon_warning {
                        self.marked_label(ui, warning, |text| {
                            egui::RichText::new(text).color(CHOICE_STROKE)
                        });
                    }
                    // Spec 034 : assommé, jusqu'à la fin du combat.
                    if let Some(note) = &combat.knocked_out {
                        ui.colored_label(CHOICE_STROKE, note);
                    }
                    // Spec 042 : l'assignation des dégâts, à la place de « Phase suivante ».
                    for group in &combat.damage {
                        Frame::group(ui.style())
                            .stroke(Stroke::new(1.0, CHOICE_STROKE))
                            .show(ui, |ui| {
                                ui.strong(&group.text);
                                ui.horizontal_wrapped(|ui| {
                                    for button in &group.buttons {
                                        if shortcut_button(
                                            ui,
                                            &button.label,
                                            button.shortcut.as_deref(),
                                            &self.catalog,
                                        )
                                        .clicked()
                                        {
                                            clicked = Some(button.command);
                                        }
                                    }
                                });
                            });
                    }
                    ui.add_space(8.0);
                    // Issue #119 : un cadre ne dit pas sa largeur avant d'être posé, et la rangée
                    // ne passait jamais à la ligne. Réserver la largeur de la carte, cadre compris,
                    // laisse la rangée renvoyer à la ligne les cartes qui ne tiennent pas.
                    let card_width = ENEMY_CARD_WIDTH
                        + enemy_card_frame(ui, ENGAGED_STROKE).total_margin().sum().x;
                    // Alignées en haut : une carte plus haute ne décale pas ses voisines.
                    let row = egui::Layout::left_to_right(egui::Align::TOP).with_main_wrap(true);
                    ui.with_layout(row, |ui| {
                        for enemy in &combat.enemies {
                            let card = ui.allocate_ui(vec2(card_width, 0.0), |ui| {
                                self.enemy_card(ui, enemy)
                            });
                            if let Some(command) = card.inner {
                                clicked = Some(command);
                            }
                        }
                    });
                    if let Some(attack) = &combat.attack {
                        let response = ui.add_enabled(
                            attack.command.is_some(),
                            egui::Button::new(&attack.label),
                        );
                        super::tutorial::mark_command(ui.ctx(), attack.command, response.rect);
                        if response.clicked() {
                            clicked = attack.command;
                        }
                    }
                    if let Some(panel) = &combat.in_progress {
                        Frame::group(ui.style())
                            .stroke(Stroke::new(2.0, CHOICE_STROKE))
                            .show(ui, |ui| {
                                // Sur une ligne : la main ne descend pas à chaque carte jouée.
                                if !panel.cards.is_empty() {
                                    ui.add(egui::Label::new(panel.cards.join(", ")).wrap());
                                }
                                if let Some(needed) = &panel.needed {
                                    ui.label(needed);
                                }
                                // Spec 032 : ce que le groupe partage, l'élément qui pare, le calcul.
                                // Spec 033 : la parade doublée contre un ennemi vif.
                                for line in [&panel.shared, &panel.block_rule, &panel.swift]
                                    .into_iter()
                                    .flatten()
                                {
                                    self.marked_label(ui, line, |text| {
                                        egui::RichText::new(text).color(RESISTANCE_TEXT)
                                    });
                                }
                                if let Some(calculation) = &panel.calculation {
                                    ui.weak(calculation);
                                }
                                self.icon_value(ui, &panel.total, true);
                                // Spec 052, Q4 : un point converti par clic.
                                if let Some(button) = &panel.conversion
                                    && ui.button(&button.label).clicked()
                                {
                                    clicked = Some(button.command);
                                }
                                if let Some(button) = &panel.resolve {
                                    let response = shortcut_button(
                                        ui,
                                        &button.label,
                                        button.shortcut.as_deref(),
                                        &self.catalog,
                                    );
                                    super::tutorial::mark_command(
                                        ui.ctx(),
                                        Some(button.command),
                                        response.rect,
                                    );
                                    if response.clicked() {
                                        clicked = Some(button.command);
                                    }
                                }
                            });
                    }
                    ui.add_space(self.banner_height);
                });
            });
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
    }

    /// Figurine d'une carte d'ennemi, sur son socle (spec 075, C20b ; spec #14, C13) ; grisée
    /// une fois vaincu.
    fn enemy_figure(&mut self, ui: &egui::Ui, rect: egui::Rect, enemy: &EnemyCard) {
        let pixels_per_point = ui.ctx().pixels_per_point();
        let tint = if enemy.defeated {
            Color32::from_white_alpha(100)
        } else {
            Color32::WHITE
        };
        // Spec #14, C13 : le socle à la couleur de sa catégorie, sous la figurine.
        paint_figure_base(
            ui.painter(),
            rect.center_bottom(),
            rect.width(),
            enemy
                .base
                .gamma_multiply(if enemy.defeated { 0.4 } else { 1.0 }),
        );
        match self.paint_of(ui, enemy.image, enemy.fallback, rect, pixels_per_point) {
            ImagePaint::Texture(texture) => {
                // La figurine debout, à ses proportions (spec 075, C20b).
                let size = ui
                    .ctx()
                    .tex_manager()
                    .read()
                    .meta(texture)
                    .map(|meta| meta.size);
                let figure = standing_image_rect(rect, size);
                ui.painter().image(texture, figure, full_uv(), tint);
            }
            ImagePaint::Fallback(color) | ImagePaint::Pending(color) => {
                ui.painter().circle(
                    rect.center(),
                    rect.width() / 2.0,
                    color.gamma_multiply(if enemy.defeated { 0.4 } else { 1.0 }),
                    Stroke::new(1.5, TILE_STROKE),
                );
            }
        }
    }

    /// Carte d'un ennemi : son jeton, son nom, ses valeurs, son état, ses boutons et ce qui lui
    /// est arrivé dans ce combat.
    fn enemy_card(&mut self, ui: &mut egui::Ui, enemy: &EnemyCard) -> Option<Command> {
        let mut clicked = None;
        let stroke = if enemy.engaged {
            ENGAGED_STROKE
        } else {
            Stroke::new(1.0, SWATCH_STROKE)
        };
        // Dans la rangée des ennemis : la carte se lit de haut en bas.
        enemy_card_frame(ui, stroke).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ENEMY_CARD_WIDTH);
                ui.horizontal_top(|ui| {
                    // Issue #116 : la place du socle, qui dépasse sous le pied de la figurine,
                    // pour qu'il ne déborde pas de la carte.
                    let overhang = figure_base_overhang(ENEMY_TOKEN_SIZE);
                    let (rect, token) = ui.allocate_exact_size(
                        vec2(ENEMY_TOKEN_SIZE, ENEMY_TOKEN_SIZE + overhang),
                        Sense::hover(),
                    );
                    // Spec 070, C13 : la famille de l'ennemi au survol de sa figurine.
                    token.on_hover_text(&enemy.family);
                    let figure = Rect::from_min_size(rect.min, Vec2::splat(ENEMY_TOKEN_SIZE));
                    self.enemy_figure(ui, figure, enemy);
                    ui.vertical(|ui| {
                        let name = egui::RichText::new(&enemy.name).strong();
                        ui.label(if enemy.defeated { name.weak() } else { name });
                        self.value_pieces(ui, &enemy.values, &enemy.resistances);
                        // Spec #27 : ses capacités, une icône chacune.
                        self.icon_row(ui, &enemy.abilities);

                        if let Some(status) = &enemy.status {
                            self.marked_label(ui, status, super::icons::weak_text);
                        }
                        // Spec 033 : la créature invoquée, puis l'enjeu de la parade.
                        if let Some(summoned) = &enemy.summoned {
                            Frame::group(ui.style())
                                .stroke(Stroke::new(1.5, SUMMONED_STROKE))
                                .show(ui, |ui| {
                                    self.marked_label(ui, &summoned.title, |text| {
                                        egui::RichText::new(text).strong()
                                    });
                                    self.value_pieces(ui, &summoned.values, &[]);
                                    self.icon_row(ui, &summoned.abilities);
                                    ui.weak(&summoned.note);
                                });
                        }
                        for line in &enemy.stakes {
                            self.marked_label(ui, line, egui::RichText::new);
                        }
                        if let Some(toggle) = &enemy.target {
                            clicked = toggle_button(ui, toggle).or(clicked);
                        }
                        if let Some(button) = &enemy.block {
                            let response = shortcut_button(
                                ui,
                                &button.label,
                                button.shortcut.as_deref(),
                                &self.catalog,
                            );
                            super::tutorial::mark_command(
                                ui.ctx(),
                                Some(button.command),
                                response.rect,
                            );
                            if response.clicked() {
                                clicked = Some(button.command);
                            }
                        }
                    });
                });
                // Spec 070, C15 : replié par défaut, son titre compte les lignes.
                if let Some(title) = &enemy.history_title {
                    ui.separator();
                    egui::CollapsingHeader::new(egui::RichText::new(title).weak())
                        .id_salt(("combat_history", enemy.token.enemy(), enemy.token.copy()))
                        .default_open(false)
                        .show(ui, |ui| {
                            for line in &enemy.history {
                                self.marked_label(ui, line, egui::RichText::new);
                            }
                        });
                }
            })
        });
        clicked
    }
}

/// Cadre d'une carte d'ennemi : le trait épais marque l'ennemi engagé.
fn enemy_card_frame(ui: &egui::Ui, stroke: Stroke) -> Frame {
    Frame::group(ui.style()).stroke(stroke)
}

/// Coche d'une phase faite, de la hauteur du texte.
fn check_mark(ui: &mut egui::Ui) {
    let size = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let points = [
        rect.left_center() + vec2(size * 0.1, 0.0),
        rect.center_bottom() - vec2(size * 0.1, size * 0.2),
        rect.right_top() + vec2(-size * 0.1, size * 0.2),
    ];
    ui.painter()
        .line(points.to_vec(), Stroke::new(2.0, DONE_PHASE));
}

/// Cadre de la créature invoquée dans la carte de son Invocateur (spec 033).
const SUMMONED_STROKE: Color32 = Color32::from_rgb(0x8a, 0x6a, 0x40);
