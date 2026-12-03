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
// MAQUETTE #130.
const MIN_CARD_WIDTH: f32 = 340.0;
const MAX_CARD_WIDTH: f32 = 520.0;
const DEFEATED_TOKEN_SIZE: f32 = 40.0;
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
const PHASE_HINTS: [&str; 4] = [
    "Choisir les ennemis à attaquer à distance ou par siège, ou passer à la parade.",
    "Parer un ennemi avec des cartes de Parade, ou passer : ses attaques non parées blessent.",
    "Répartir les dégâts des attaques non parées entre le héros et ses unités.",
    "Choisir les ennemis à attaquer et jouer des cartes d'Attaque.",
];
const ENGAGED_STROKE: Stroke = Stroke {
    width: 3.0,
    color: CHOICE_STROKE,
};

impl IterArcanumApp {
    /// Écran de combat (spec 031) : phases, cartes d'ennemis, attaque ou parade en cours ; la
    /// main et les unités sont dans le panneau du bas (spec 073, C37).
    ///
    /// MAQUETTE #130 (jamais fusionnée) : barre d'étapes, cartes à la largeur de la zone,
    /// vaincus en vignettes, panneau en cours à place fixe, en bas (`ARCANUM_MAQUETTE_130=bas`,
    /// défaut) ou à droite (`droite`). `avant` garde l'écran d'origine.
    pub(super) fn combat_area(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) {
        let mode = std::env::var("ARCANUM_MAQUETTE_130").unwrap_or_default();
        if mode == "avant" {
            return self.combat_area_before(ui, combat);
        }
        let right = mode == "droite";
        let mut clicked = None;
        Frame::NONE
            .fill(COMBAT_BACKGROUND)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::Panel::top("combat_header")
                    .frame(Frame::NONE)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        clicked = self.combat_header(ui, combat).or(clicked);
                        ui.add_space(8.0);
                    });
                // Le bandeau du bas recouvre la zone : le panneau en cours se pose au-dessus.
                egui::Panel::bottom("combat_banner_room")
                    .frame(Frame::NONE)
                    .show_separator_line(false)
                    .exact_size(self.banner_height.max(1.0))
                    .show(ui, |_| {});
                let has_panel = combat.in_progress.is_some() || combat.attack.is_some();
                if has_panel {
                    let panel = if right {
                        egui::Panel::right("combat_in_progress").exact_size(340.0)
                    } else {
                        egui::Panel::bottom("combat_in_progress")
                    };
                    panel
                        .frame(Frame::NONE.inner_margin(egui::Margin::symmetric(0, 8)))
                        .show_separator_line(false)
                        .show(ui, |ui| {
                            clicked = self.in_progress_panel(ui, combat, right).or(clicked);
                        });
                }
                egui::CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            clicked = self.enemy_grid(ui, combat).or(clicked);
                        });
                    });
            });
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
    }

    /// MAQUETTE #130 : titre, barre d'étapes et sa phrase, boutons, notes du combat, dégâts.
    fn combat_header(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) -> Option<Command> {
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.heading(&combat.title);
            ui.add_space(16.0);
            for (index, step) in combat.phases.iter().enumerate() {
                if index > 0 {
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 4.0), Sense::hover());
                    let color = if step.state == StepState::Upcoming {
                        SWATCH_STROKE
                    } else {
                        DONE_PHASE
                    };
                    ui.painter().line_segment(
                        [rect.left_center(), rect.right_center()],
                        Stroke::new(2.0, color),
                    );
                }
                phase_step(ui, index, step);
            }
            ui.add_space(16.0);
            if let Some(button) = &combat.phase_button
                && shortcut_button(ui, &button.label, button.shortcut.as_deref(), &self.catalog)
                    .clicked()
            {
                clicked = Some(button.command);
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
        if let Some(current) = combat
            .phases
            .iter()
            .position(|step| step.state == StepState::Current)
        {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(PHASE_HINTS.get(current).copied().unwrap_or_default())
                    .size(15.0)
                    .color(CURRENT_PHASE),
            );
        }
        if let Some(note) = &combat.night_rules {
            ui.colored_label(CHOICE_STROKE, note);
        }
        if let (Some(note), Some(_)) = (&combat.units_excluded, &combat.night_rules) {
            ui.colored_label(CHOICE_STROKE, note);
        }
        if let Some(warning) = &combat.summon_warning {
            self.marked_label(ui, warning, |text| {
                egui::RichText::new(text).color(CHOICE_STROKE)
            });
        }
        if let Some(note) = &combat.knocked_out {
            ui.colored_label(CHOICE_STROKE, note);
        }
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
        clicked
    }

    /// MAQUETTE #130 : les ennemis restants en grille à la largeur de la zone, puis les vaincus
    /// en vignettes.
    fn enemy_grid(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) -> Option<Command> {
        let mut clicked = None;
        let (alive, defeated): (Vec<_>, Vec<_>) =
            combat.enemies.iter().partition(|enemy| !enemy.defeated);
        let margin = enemy_card_frame(ui, ENGAGED_STROKE).total_margin().sum().x;
        let gap = ui.spacing().item_spacing.x;
        let available = ui.available_width();
        let fit = (((available + gap) / (MIN_CARD_WIDTH + margin + gap)).floor() as usize).max(1);
        let per_row = fit.min(3).min(alive.len().max(1));
        let width = ((available - gap * (per_row as f32 - 1.0)) / per_row as f32 - margin)
            .min(MAX_CARD_WIDTH);
        let token = (width * 0.34).clamp(ENEMY_TOKEN_SIZE, 150.0);
        for row in alive.chunks(per_row) {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                for enemy in row {
                    let card = ui.allocate_ui(vec2(width + margin, 0.0), |ui| {
                        self.enemy_card(ui, enemy, width, token)
                    });
                    if let Some(command) = card.inner {
                        clicked = Some(command);
                    }
                }
            });
        }
        if !defeated.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak("Vaincus :");
                for enemy in defeated {
                    let overhang = figure_base_overhang(DEFEATED_TOKEN_SIZE);
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(DEFEATED_TOKEN_SIZE, DEFEATED_TOKEN_SIZE + overhang),
                        Sense::hover(),
                    );
                    let figure = Rect::from_min_size(rect.min, Vec2::splat(DEFEATED_TOKEN_SIZE));
                    self.enemy_figure(ui, figure, enemy);
                    response.on_hover_text(&enemy.name);
                    ui.weak(&enemy.name);
                    ui.add_space(8.0);
                }
            });
        }
        clicked
    }

    /// MAQUETTE #130 : « Attaquer » puis l'attaque ou la parade en cours, à place fixe.
    fn in_progress_panel(
        &mut self,
        ui: &mut egui::Ui,
        combat: &CombatScreen,
        right: bool,
    ) -> Option<Command> {
        let mut clicked = None;
        Frame::group(ui.style())
            .stroke(Stroke::new(2.0, CHOICE_STROKE))
            .fill(PANEL_FILL)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if right {
                    ui.set_min_height(160.0);
                }
                if let Some(attack) = &combat.attack
                    && ui
                        .add_enabled(attack.command.is_some(), egui::Button::new(&attack.label))
                        .clicked()
                {
                    clicked = attack.command;
                }
                let Some(panel) = &combat.in_progress else {
                    ui.weak("Choisir les cibles, puis « Attaquer » ou une carte d'Attaque.");
                    return;
                };
                if !panel.cards.is_empty() {
                    ui.add(egui::Label::new(panel.cards.join(", ")).wrap());
                }
                if let Some(needed) = &panel.needed {
                    ui.label(needed);
                }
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
                if let Some(button) = &panel.conversion
                    && ui.button(&button.label).clicked()
                {
                    clicked = Some(button.command);
                }
                if let Some(button) = &panel.resolve
                    && shortcut_button(ui, &button.label, button.shortcut.as_deref(), &self.catalog)
                        .clicked()
                {
                    clicked = Some(button.command);
                }
            });
        clicked
    }

    /// L'écran d'origine, pour comparer (MAQUETTE #130, `ARCANUM_MAQUETTE_130=avant`).
    fn combat_area_before(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) {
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
                        for (index, step) in combat.phases.iter().enumerate() {
                            if index > 0 {
                                ui.weak("›");
                            }
                            // Les polices d'egui n'ont pas de coche : elle est dessinée.
                            if step.state == StepState::Done {
                                check_mark(ui);
                            }
                            let text = egui::RichText::new(&step.label);
                            ui.label(match step.state {
                                StepState::Current => text.strong().color(CURRENT_PHASE),
                                StepState::Done => text,
                                StepState::Upcoming => text.weak(),
                            });
                        }
                        ui.add_space(12.0);
                        if let Some(button) = &combat.phase_button
                            && shortcut_button(
                                ui,
                                &button.label,
                                button.shortcut.as_deref(),
                                &self.catalog,
                            )
                            .clicked()
                        {
                            clicked = Some(button.command);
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
                                self.enemy_card(ui, enemy, ENEMY_CARD_WIDTH, ENEMY_TOKEN_SIZE)
                            });
                            if let Some(command) = card.inner {
                                clicked = Some(command);
                            }
                        }
                    });
                    if let Some(attack) = &combat.attack
                        && ui
                            .add_enabled(attack.command.is_some(), egui::Button::new(&attack.label))
                            .clicked()
                    {
                        clicked = attack.command;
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
                                if let Some(button) = &panel.resolve
                                    && shortcut_button(
                                        ui,
                                        &button.label,
                                        button.shortcut.as_deref(),
                                        &self.catalog,
                                    )
                                    .clicked()
                                {
                                    clicked = Some(button.command);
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
    fn enemy_card(
        &mut self,
        ui: &mut egui::Ui,
        enemy: &EnemyCard,
        width: f32,
        token_size: f32,
    ) -> Option<Command> {
        let mut clicked = None;
        let stroke = if enemy.engaged {
            ENGAGED_STROKE
        } else {
            Stroke::new(1.0, SWATCH_STROKE)
        };
        // Dans la rangée des ennemis : la carte se lit de haut en bas.
        enemy_card_frame(ui, stroke).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.horizontal_top(|ui| {
                    // Issue #116 : la place du socle, qui dépasse sous le pied de la figurine,
                    // pour qu'il ne déborde pas de la carte.
                    let overhang = figure_base_overhang(token_size);
                    let (rect, token) = ui.allocate_exact_size(
                        vec2(token_size, token_size + overhang),
                        Sense::hover(),
                    );
                    // Spec 070, C13 : la famille de l'ennemi au survol de sa figurine.
                    token.on_hover_text(&enemy.family);
                    let figure = Rect::from_min_size(rect.min, Vec2::splat(token_size));
                    self.enemy_figure(ui, figure, enemy);
                    ui.vertical(|ui| {
                        let name = egui::RichText::new(&enemy.name).strong().size(16.0);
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
                        if let Some(button) = &enemy.block
                            && shortcut_button(
                                ui,
                                &button.label,
                                button.shortcut.as_deref(),
                                &self.catalog,
                            )
                            .clicked()
                        {
                            clicked = Some(button.command);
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

/// MAQUETTE #130 : une étape de la barre des phases, numérotée, en pastille.
fn phase_step(ui: &mut egui::Ui, index: usize, step: &crate::PhaseStep) {
    let (fill, text) = match step.state {
        StepState::Current => (CURRENT_PHASE, Color32::WHITE),
        StepState::Done => (Color32::TRANSPARENT, DONE_PHASE),
        StepState::Upcoming => (Color32::TRANSPARENT, ui.visuals().weak_text_color()),
    };
    let stroke = match step.state {
        StepState::Current => Stroke::new(1.5, CURRENT_PHASE),
        StepState::Done => Stroke::new(1.5, DONE_PHASE),
        StepState::Upcoming => Stroke::new(1.0, SWATCH_STROKE),
    };
    Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if step.state == StepState::Done {
                    check_mark(ui);
                } else {
                    ui.label(
                        egui::RichText::new(format!("{}", index + 1))
                            .strong()
                            .color(text),
                    );
                }
                let label = egui::RichText::new(&step.label).color(text);
                ui.label(if step.state == StepState::Current {
                    label.strong()
                } else {
                    label
                });
            });
        });
}
