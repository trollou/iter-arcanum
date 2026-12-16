//! Écran de combat (spec 031) : phases, cartes d'ennemis, attaque ou parade en cours.

use super::widgets::{shortcut_button, toggle_button};
use eframe::egui::{self, Color32, Frame, Rect, Sense, Stroke, Vec2, pos2, vec2};

use super::board::{figure_base_overhang, paint_figure_base, standing_image_rect};
use super::{CHOICE_STROKE, IterArcanumApp, RESISTANCE_TEXT, SWATCH_STROKE, TILE_STROKE, full_uv};
use crate::screen::enemy_grid;
use crate::{
    CombatScreen, Command, EnemyCard, GameScreen, ImagePaint, PRIMARY_GUARD_SECONDS, StepState,
    primary_armed,
};

/// Écran de combat (spec 031), couleurs et tailles provisoires.
const COMBAT_BACKGROUND: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const CURRENT_PHASE: Color32 = Color32::from_rgb(0x4D, 0x8B, 0xE0);
const DONE_PHASE: Color32 = Color32::from_rgb(0x5A, 0xA0, 0x5A);
const DEFEATED_TOKEN_SIZE: f32 = 40.0;
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
/// Spec #277 (C23) : la barre d'action garde sa hauteur, quoi qu'elle montre.
const ACTION_BAR_HEIGHT: f32 = 132.0;
/// Spec #277 (C13) : l'étape suivante, qui se clique.
const NEXT_PHASE: Color32 = CHOICE_STROKE;
/// Spec #277 (C29) : le bilan des coups reçus.
const TAKEN_TEXT: Color32 = Color32::from_rgb(0xE0, 0x6A, 0x5A);
/// Spec #277 (C30) : durée et amplitude du tremblement de l'ennemi qui frappe.
const SHAKE_SECONDS: f64 = 0.45;
const SHAKE_PIXELS: f32 = 5.0;
/// Spec #277 (C34) : le bouclier d'un ennemi paré, à côté de son nom.
const BLOCKED_ICON: f32 = 20.0;
/// Spec #277 (C31) : le fond d'une Blessure en vol.
const WOUND_FILL: Color32 = Color32::from_rgb(0x5A, 0x1E, 0x1E);
const ENGAGED_STROKE: Stroke = Stroke {
    width: 3.0,
    color: CHOICE_STROKE,
};

impl IterArcanumApp {
    /// Écran de combat (spec 031) : phases, cartes d'ennemis, attaque ou parade en cours ; la
    /// main et les unités sont dans le panneau du bas (spec 073, C37).
    ///
    /// Spec #130 : barre d'étapes, cartes à la largeur de la zone, vaincus en vignettes.
    /// Spec #277 : la barre d'action en bas, juste au-dessus de la main, à hauteur fixe ; le
    /// bandeau du choix en cours s'y affiche (C23).
    pub(super) fn combat_area(
        &mut self,
        ui: &mut egui::Ui,
        combat: &CombatScreen,
        screen: &GameScreen,
    ) {
        let armed = self.primary_guard(ui.ctx(), combat);
        // Spec #277 (C30) : les ennemis qui frappent changent, leur tremblement repart.
        let struck: Vec<_> = combat
            .enemies
            .iter()
            .filter(|enemy| enemy.struck)
            .map(|enemy| enemy.token)
            .collect();
        if struck != self.struck_seen.0 {
            let now = ui.ctx().input(|input| input.time);
            // Sans animations, le tremblement est déjà fini (L7).
            let start = if self.client.preferences().animations {
                now
            } else {
                f64::NEG_INFINITY
            };
            self.struck_seen = (struck, start);
        }
        self.wound_flights(ui, screen);
        // Spec #277 (C28) : plus d'assignation, plus d'unité mise en évidence.
        if combat.damage.is_empty() {
            self.damage_hover = None;
        }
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
                        clicked = self.combat_header(ui, combat, armed).or(clicked);
                        ui.add_space(8.0);
                    });
                egui::Panel::bottom("combat_action_bar")
                    .frame(Frame::NONE.inner_margin(egui::Margin::symmetric(0, 8)))
                    .show_separator_line(false)
                    .exact_size(ACTION_BAR_HEIGHT)
                    .show(ui, |ui| {
                        clicked = self.action_bar(ui, combat, screen, armed).or(clicked);
                    });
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

    /// Spec #277 (C31) : les Blessures entrées en main pendant un coup volent de la carte de
    /// l'ennemi qui a frappé à leur place dans la main (la main est dessinée avant cette zone).
    fn wound_flights(&mut self, ui: &egui::Ui, screen: &GameScreen) {
        let now = ui.ctx().input(|input| input.time);
        let cards: Vec<_> = self.hand_rects.iter().map(|(card, _)| *card).collect();
        let from = self.struck_seen.0.first().and_then(|token| {
            self.enemy_rects
                .iter()
                .find(|(enemy, _)| enemy == token)
                .map(|(_, rect)| *rect)
        });
        if cards != self.hand_seen {
            if let Some(from) = from {
                let animations = self.client.preferences().animations;
                self.wound_flights.extend(crate::wound_flights(
                    &self.hand_seen,
                    &cards,
                    from,
                    animations,
                    now,
                ));
            }
            self.hand_seen = cards;
        }
        let scale = self.animation_scale;
        self.wound_flights.retain(|flight| {
            crate::flight_progress(flight, now, scale).is_some()
                && self.hand_seen.contains(&flight.card)
        });
        if self.wound_flights.is_empty() {
            return;
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("wound_flights"),
        ));
        for flight in self.wound_flights.clone() {
            let (Some(t), Some(&(_, to))) = (
                crate::flight_progress(&flight, now, scale),
                self.hand_rects
                    .iter()
                    .find(|(card, _)| *card == flight.card),
            ) else {
                continue;
            };
            // Part petite, au centre de la carte d'ennemi, et grandit jusqu'à sa place.
            let start = Rect::from_center_size(flight.from.center(), to.size() * 0.4);
            let lerp = |a: egui::Pos2, b: egui::Pos2| a + (b - a) * t;
            let rect = Rect::from_min_max(lerp(start.min, to.min), lerp(start.max, to.max));
            painter.rect_filled(rect.expand(3.0), 6.0, Color32::from_black_alpha(90));
            painter.rect_filled(rect, 6.0, WOUND_FILL);
            let illustration = screen
                .hand
                .iter()
                .find(|card| card.card == flight.card)
                .map(|card| card.illustration);
            if let Some(texture) =
                illustration.and_then(|id| self.illustration_texture(ui.ctx(), id))
            {
                painter.image(texture.id, rect.shrink(4.0), full_uv(), Color32::WHITE);
            }
            painter.rect_stroke(
                rect,
                6.0,
                Stroke::new(2.0, TAKEN_TEXT),
                egui::StrokeKind::Inside,
            );
        }
        ui.ctx().request_repaint();
    }

    /// Spec #277 (C17) : retient quand le bouton principal a changé de sens ; vrai s'il agit.
    fn primary_guard(&mut self, ctx: &egui::Context, combat: &CombatScreen) -> bool {
        let now = ctx.input(|input| input.time);
        let label = combat
            .primary
            .as_ref()
            .map(|button| button.label.clone())
            .unwrap_or_default();
        let changed_at = match &self.primary_guard {
            Some((seen, at)) if *seen == label => *at,
            _ => now,
        };
        self.primary_guard = Some((label, changed_at));
        let armed = primary_armed(changed_at, now);
        if !armed {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                PRIMARY_GUARD_SECONDS - (now - changed_at),
            ));
        }
        armed
    }

    /// titre, barre d'étapes, « Voir le plateau », notes du combat, dégâts.
    fn combat_header(
        &mut self,
        ui: &mut egui::Ui,
        combat: &CombatScreen,
        armed: bool,
    ) -> Option<Command> {
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.heading(&combat.title);
            ui.add_space(16.0);
            let mut phases: Option<Rect> = None;
            for (index, step) in combat.phases.iter().enumerate() {
                let start = ui.cursor().min;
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
                let mut response = phase_step(ui, index, step);
                // Spec #277 (C13, C14) : l'étape suivante dit la suite, et se clique.
                if let Some(tooltip) = &step.tooltip {
                    response = response.on_hover_text(tooltip);
                }
                if step.command.is_some() {
                    super::tutorial::mark_command(ui, step.command, response.rect);
                    if response.clicked() && armed {
                        clicked = step.command;
                    }
                }
                let rect = Rect::from_min_max(start, pos2(ui.cursor().min.x, start.y + 28.0));
                phases = Some(phases.map_or(rect, |all| all.union(rect)));
            }
            // Spec #156, 2.3 : la barre des phases visée par le tutoriel.
            if let Some(rect) = phases {
                super::tutorial::mark(ui, crate::TutorialTarget::CombatPhases, rect);
            }
            ui.add_space(16.0);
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
        // Spec #197 (C37) : la part de l'assaut coopératif, en tête.
        if let Some(share) = &combat.cooperative_share {
            ui.label(egui::RichText::new(share).strong());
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
        clicked
    }

    /// Spec #277 (C26 à C28) : l'assignation dans la barre d'action, un groupe par ennemi, un
    /// bouton par cible qui dit sa conséquence ; au survol, la tuile de l'unité visée est mise en
    /// évidence dans le panneau des unités. Les unités écartées dessous, avec leur raison.
    fn damage_lines(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) -> Option<Command> {
        let mut clicked = None;
        let mut hovered = None;
        for group in &combat.damage {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(&group.text)
                        .strong()
                        .color(CURRENT_PHASE),
                );
                for button in &group.buttons {
                    let response = ui.button(&button.label);
                    if response.hovered() {
                        hovered = button.unit;
                    }
                    if response.clicked() {
                        clicked = Some(button.command);
                    }
                }
            });
        }
        for line in &combat.excluded_units {
            ui.weak(line);
        }
        if self.damage_hover != hovered {
            self.damage_hover = hovered;
            ui.ctx().request_repaint();
        }
        clicked
    }

    /// Spec #277 : la barre d'action. À gauche, le choix en cours (C23), l'attaque ou la parade en
    /// cours (C21) ou la consigne (C20) ; à droite, toujours à la même place, « Annuler » (C22)
    /// puis le bouton principal (C15).
    fn action_bar(
        &mut self,
        ui: &mut egui::Ui,
        combat: &CombatScreen,
        screen: &GameScreen,
        armed: bool,
    ) -> Option<Command> {
        let mut clicked = None;
        Frame::group(ui.style())
            .stroke(Stroke::new(2.0, CHOICE_STROKE))
            .fill(PANEL_FILL)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(button) = &combat.primary {
                        let text = egui::RichText::new(&button.label).size(16.0).strong();
                        // Spec #277 (C33) : la victoire met « Fin du combat » en avant.
                        let widget = if button.emphasized {
                            egui::Button::new(text.color(Color32::WHITE))
                                .fill(DONE_PHASE)
                                .stroke(Stroke::new(2.0, CHOICE_STROKE))
                        } else {
                            egui::Button::new(text)
                        };
                        let response = ui.add_enabled(
                            button.command.is_some(),
                            widget.min_size(vec2(160.0, 36.0)),
                        );
                        let response = match crate::hover_text(
                            button.tooltip.as_deref(),
                            button.shortcut.as_deref(),
                            &self.catalog,
                        ) {
                            Some(text) => response
                                .on_hover_text(text.clone())
                                .on_disabled_hover_text(text),
                            None => response,
                        };
                        super::tutorial::mark_command(ui, button.command, response.rect);
                        if response.clicked() && armed {
                            clicked = button.command;
                        }
                    }
                    if let Some(button) = &combat.cancel {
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
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("combat_action_bar_left")
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let banner = super::bottom_panel::choice_banner_shown(screen);
                                // Spec #277 (C29) : les coups reçus, jusqu'à la commande suivante.
                                if !banner {
                                    for line in &combat.taken {
                                        ui.colored_label(TAKEN_TEXT, line);
                                    }
                                }
                                let left = if banner {
                                    self.choice_banner(ui, screen)
                                } else if !combat.damage.is_empty() {
                                    self.damage_lines(ui, combat)
                                } else if combat.in_progress.is_some() {
                                    self.in_progress_lines(ui, combat)
                                } else {
                                    if let Some(hint) = &combat.hint {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(hint)
                                                    .size(15.0)
                                                    .color(CURRENT_PHASE),
                                            )
                                            .wrap(),
                                        );
                                    }
                                    // Spec #277 (C35) : ce que coûte de ne rien parer.
                                    if let Some(cost) = &combat.no_block_cost {
                                        ui.colored_label(CHOICE_STROKE, cost);
                                    }
                                    None
                                };
                                clicked = left.or(clicked);
                            });
                    });
                });
            });
        clicked
    }

    /// les ennemis restants en grille à la largeur de la zone, puis les vaincus
    /// en vignettes.
    fn enemy_grid(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) -> Option<Command> {
        let mut clicked = None;
        let (alive, defeated): (Vec<_>, Vec<_>) =
            combat.enemies.iter().partition(|enemy| !enemy.defeated);
        let margin = enemy_card_frame(ui, ENGAGED_STROKE).total_margin().sum().x;
        let gap = ui.spacing().item_spacing.x;
        let (per_row, width, token) = enemy_grid(ui.available_width(), alive.len(), margin, gap);
        let now = ui.ctx().input(|input| input.time);
        self.enemy_rects.clear();
        for row in alive.chunks(per_row) {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                for enemy in row {
                    // Spec #277 (C30) : l'ennemi qui vient de frapper tremble.
                    let shake = if enemy.struck {
                        shake_offset(now - self.struck_seen.1, self.animation_scale)
                    } else {
                        0.0
                    };
                    if shake != 0.0 {
                        ui.ctx().request_repaint();
                    }
                    let card = ui.allocate_ui(vec2(width + margin, 0.0), |ui| {
                        ui.with_visual_transform(
                            egui::emath::TSTransform::from_translation(vec2(shake, 0.0)),
                            |ui| self.enemy_card(ui, enemy, width, token),
                        )
                        .inner
                    });
                    self.enemy_rects.push((enemy.token, card.response.rect));
                    if let Some(command) = card.inner {
                        clicked = Some(command);
                    }
                }
            });
        }
        if !defeated.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak(self.catalog.text("combat.defeated_row"));
                for enemy in defeated {
                    let overhang = figure_base_overhang(DEFEATED_TOKEN_SIZE);
                    let (rect, response) = ui.allocate_exact_size(
                        vec2(DEFEATED_TOKEN_SIZE, DEFEATED_TOKEN_SIZE + overhang),
                        Sense::hover(),
                    );
                    let figure = Rect::from_min_size(rect.min, Vec2::splat(DEFEATED_TOKEN_SIZE));
                    self.enemy_figure(ui, figure, enemy);
                    // Q3 : l'historique « Dans ce combat » dans l'infobulle de la vignette.
                    response.on_hover_ui(|ui| {
                        ui.strong(&enemy.name);
                        if let Some(title) = &enemy.history_title {
                            ui.weak(title);
                        }
                        for line in &enemy.history {
                            ui.label(line);
                        }
                    });
                    ui.weak(&enemy.name);
                    ui.add_space(8.0);
                }
            });
        }
        clicked
    }

    /// L'attaque ou la parade en cours, dans la barre d'action : cartes et ce qu'il faut, règles
    /// qui s'appliquent, total et ce qui manque (spec #277, C21), conversion.
    fn in_progress_lines(&mut self, ui: &mut egui::Ui, combat: &CombatScreen) -> Option<Command> {
        let mut clicked = None;
        let panel = combat.in_progress.as_ref()?;
        ui.horizontal_wrapped(|ui| {
            self.icon_value(ui, &panel.total, true);
            if let Some(missing) = &panel.missing {
                ui.colored_label(CHOICE_STROKE, missing);
            }
            if let Some(needed) = &panel.needed {
                ui.label(needed);
            }
            if !panel.cards.is_empty() {
                ui.weak(panel.cards.join(", "));
            }
            if let Some(button) = &panel.conversion
                && ui.button(&button.label).clicked()
            {
                clicked = Some(button.command);
            }
        });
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
        clicked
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
                    .map(|meta| meta.resolution);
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
                        ui.horizontal(|ui| {
                            ui.label(if enemy.defeated { name.weak() } else { name });
                            // Spec #277 (C34) : un ennemi paré porte un bouclier.
                            if enemy.blocked
                                && let Some(texture) = self.icon_texture(
                                    ui,
                                    crate::Icon::Block(arcanum_core::Element::Physical).image(),
                                    BLOCKED_ICON,
                                )
                            {
                                ui.add(egui::Image::new((texture, Vec2::splat(BLOCKED_ICON))));
                            }
                        });
                        // Spec #277 (C34) : et son attaque barrée (la deuxième valeur).
                        let struck = enemy.blocked.then_some(1);
                        self.value_pieces_struck(ui, &enemy.values, &enemy.resistances, struck);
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
                        // Spec #277 (C19) : cibler ou retirer l'ennemi de l'attaque.
                        if let Some(toggle) = &enemy.toggle {
                            let response = ui
                                .add_enabled(
                                    toggle.command.is_some(),
                                    egui::Button::new(&toggle.label).selected(enemy.targeted),
                                )
                                .on_disabled_hover_text(&toggle.label);
                            if response.clicked() {
                                clicked = toggle.command;
                            }
                        }
                        if let Some(button) = &enemy.block {
                            let response = shortcut_button(
                                ui,
                                &button.label,
                                button.shortcut.as_deref(),
                                &self.catalog,
                            );
                            super::tutorial::mark_command(ui, Some(button.command), response.rect);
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

/// une étape de la barre des phases, numérotée, en pastille.
pub(super) fn phase_step(
    ui: &mut egui::Ui,
    index: usize,
    step: &crate::PhaseStep,
) -> egui::Response {
    let clickable = step.command.is_some();
    let (fill, text) = match step.state {
        StepState::Current => (CURRENT_PHASE, Color32::WHITE),
        StepState::Done => (Color32::TRANSPARENT, DONE_PHASE),
        StepState::Upcoming if clickable => (Color32::TRANSPARENT, NEXT_PHASE),
        StepState::Upcoming => (Color32::TRANSPARENT, ui.visuals().weak_text_color()),
    };
    let stroke = match step.state {
        StepState::Current => Stroke::new(1.5, CURRENT_PHASE),
        StepState::Done => Stroke::new(1.5, DONE_PHASE),
        StepState::Upcoming if clickable => Stroke::new(2.0, NEXT_PHASE),
        StepState::Upcoming => Stroke::new(1.0, SWATCH_STROKE),
    };
    let shown = Frame::NONE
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
    if clickable {
        shown
            .response
            .interact(Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        shown.response
    }
}

/// Spec #277 (C30) : le décalage du tremblement, `elapsed` secondes après le coup ; 0 une fois
/// fini (durée fois le ralenti des animations).
fn shake_offset(elapsed: f64, scale: f64) -> f32 {
    let duration = SHAKE_SECONDS * scale.max(0.01);
    if !(0.0..duration).contains(&elapsed) {
        return 0.0;
    }
    let fade = 1.0 - (elapsed / duration) as f32;
    (elapsed as f32 * 50.0 / scale as f32).sin() * SHAKE_PIXELS * fade
}
