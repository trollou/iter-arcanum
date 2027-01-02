//! Barre de menu en haut de la fenêtre (spec 074) : le Menu, puis le scénario, la manche, les
//! pioches de tuiles, la Source (spec #10) et, à droite, le message de la dernière sauvegarde.

use arcanum_core::TimeOfDay;
use eframe::egui::{self, Color32, Sense, Vec2};

use super::widgets::{source_line, source_width};
use super::{IterArcanumApp, full_uv};
use crate::{
    Clock, Command, ImagePaint, MenuBar, MenuItem, SourceLine, TurnProgress, TurnStep,
    TurnStepState, time_of_day_image,
};

/// Couleurs de repli de l'icône du moment de la journée (spec 023).
const CLOCK_DAY: Color32 = Color32::from_rgb(0xFF, 0xD5, 0x4A);
const CLOCK_NIGHT: Color32 = Color32::from_rgb(0xC9, 0xD4, 0xF2);

/// Couleurs des étapes du tour (spec #159, reprises de la maquette) : en cours, finie, à venir.
const STEP_CURRENT: Color32 = Color32::from_rgb(0xF2, 0xB8, 0x3A);
const STEP_DONE: Color32 = Color32::from_rgb(0x6F, 0xB5, 0x6F);
const STEP_TODO: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x9A);

/// Place gardée pour le fil « Mouvement › Action » quand le nom du scénario est tronqué.
const PROGRESS_WIDTH: f32 = 170.0;

impl IterArcanumApp {
    /// La ligne de la barre ; rend la commande choisie dans le Menu ou le dé cliqué de la Source.
    pub(super) fn menu_bar(
        &mut self,
        ui: &mut egui::Ui,
        bar: &MenuBar,
        source: Option<&SourceLine>,
    ) -> Option<Command> {
        let mut clicked = None;
        egui::MenuBar::new().ui(ui, |ui| {
            let menu = ui.menu_button(&bar.title, |ui| {
                for item in &bar.items {
                    match item {
                        MenuItem::Separator => {
                            ui.separator();
                        }
                        MenuItem::Entry(entry) => {
                            let mut button = egui::Button::new(&entry.label);
                            if let Some(key) = &entry.shortcut {
                                button = button.shortcut_text(key.as_str());
                            }
                            if let Some(checked) = entry.checked {
                                button = button.selected(checked);
                            }
                            let mut response = ui.add_enabled(entry.enabled, button);
                            if let Some(hint) = &entry.hint {
                                response =
                                    response.on_hover_text(hint).on_disabled_hover_text(hint);
                            }
                            if response.clicked() {
                                clicked = Some(entry.command);
                                ui.close();
                            }
                        }
                    }
                }
            });
            super::tutorial::mark(ui, crate::TutorialTarget::Menu, menu.response.rect);
            ui.separator();
            // L7 : à droite d'abord le message, puis le reste de gauche à droite ; le nom du
            // scénario se tronque en dernier recours ; la place réservée compte la Source (spec #10,
            // L1).
            let notice_width = bar
                .notice
                .as_ref()
                .map_or(0.0, |notice| text_width(ui, notice));
            // L'objectif du scénario : les cités conquises, ou le portail (spec #439, C30).
            let goal = bar.cities_progress.as_ref().or(bar.portal.as_ref());
            let goal_tooltip = bar.cities_tooltip.as_ref().or(bar.portal_tooltip.as_ref());
            if let Some(scenario) = &bar.scenario {
                let source = source.map_or(0.0, |source| source_width(ui, source, &self.catalog));
                let progress = if bar.turn_progress.is_some() {
                    PROGRESS_WIDTH
                } else {
                    0.0
                };
                // Le trait qui suit les cités, et ses deux espaces.
                let cities = goal.map_or(0.0, |cities| {
                    text_width(ui, cities) + 6.0 + 2.0 * ui.spacing().item_spacing.x
                });
                let right = notice_width + 260.0 + source + progress + cities;
                let width = (ui.available_width() - right).max(40.0);
                ui.scope(|ui| {
                    ui.set_max_width(width);
                    let label =
                        ui.add(egui::Label::new(egui::RichText::new(scenario).strong()).truncate());
                    super::tutorial::mark(ui, crate::TutorialTarget::Scenario, label.rect);
                });
                ui.separator();
            }
            // Issue #464 : l'objectif du scénario, à côté de son nom.
            if let Some(cities) = goal {
                let label = ui.label(cities);
                // Spec #438 (C19) : les niveaux des cités ; spec #439 (C31).
                if let Some(tooltip) = goal_tooltip {
                    label.on_hover_text(tooltip);
                }
                ui.separator();
            }
            let start = ui.cursor().min;
            self.clock_icon(ui, &bar.clock);
            let round = ui.label(&bar.round).rect;
            super::tutorial::mark(
                ui,
                crate::TutorialTarget::Round,
                egui::Rect::from_min_max(start, round.max),
            );
            // Spec #159 : où en est le tour, entre la manche et les pioches de tuiles.
            if let Some(progress) = &bar.turn_progress {
                ui.separator();
                turn_progress(ui, progress);
            }
            ui.separator();
            let start = ui.cursor().min;
            for deck in &bar.tile_decks {
                self.icon_value(ui, deck, false);
            }
            let end = egui::pos2(ui.cursor().min.x - 6.0, start.y + 20.0);
            super::tutorial::mark(
                ui,
                crate::TutorialTarget::Tiles,
                egui::Rect::from_min_max(start, end),
            );
            // Spec #10, C6 : la Source après les pioches de tuiles (Q1, retour de Mathieu).
            if let Some(source) = source {
                ui.separator();
                // Spec #157 : la Source, cible de l'explication de la Nuit.
                let line = ui.scope(|ui| source_line(ui, source, &self.catalog));
                super::tutorial::mark(ui, crate::TutorialTarget::Source, line.response.rect);
                clicked = line.inner.or(clicked);
            }
            if let Some(notice) = &bar.notice {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Fenêtre étroite : il se tronque au lieu de recouvrir la Source (issue #464).
                    ui.add(egui::Label::new(notice).truncate());
                });
            }
        });
        clicked
    }

    /// Soleil ou lune de la hauteur du texte, avec son info-bulle (spec 023).
    fn clock_icon(&mut self, ui: &mut egui::Ui, clock: &Clock) {
        let size = ui.text_style_height(&egui::TextStyle::Body) + 2.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let fallback = match clock.time_of_day {
            TimeOfDay::Day => CLOCK_DAY,
            TimeOfDay::Night => CLOCK_NIGHT,
        };
        let pixels_per_point = ui.ctx().pixels_per_point();
        match self.paint_of(
            ui,
            time_of_day_image(clock.time_of_day),
            fallback,
            rect,
            pixels_per_point,
        ) {
            ImagePaint::Texture(texture) => {
                ui.painter().image(texture, rect, full_uv(), Color32::WHITE);
            }
            ImagePaint::Fallback(color) | ImagePaint::Pending(color) => {
                ui.painter()
                    .circle_filled(rect.center(), size / 2.0 - 1.0, color);
            }
        }
        response.on_hover_text(&clock.tooltip);
    }
}

/// La largeur d'un texte de la barre sur une ligne.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
            .size()
            .x
    })
}

/// Spec #159 : « Mouvement › Action », l'étape en cours soulignée, l'étape finie barrée ; une
/// infobulle sur tout le fil.
fn turn_progress(ui: &mut egui::Ui, progress: &TurnProgress) {
    let step = |ui: &mut egui::Ui, step: &TurnStep| {
        let text = egui::RichText::new(&step.label);
        let text = match step.state {
            TurnStepState::Current => text.color(STEP_CURRENT).strong().underline(),
            TurnStepState::Done => text.color(STEP_DONE).strikethrough(),
            TurnStepState::Todo => text.color(STEP_TODO),
            TurnStepState::Unavailable => text.color(STEP_TODO).strikethrough(),
        };
        ui.label(text)
    };
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Spec #252 (C8) : le défenseur ne voit que « Défense ».
            if let Some(defense) = &progress.defense {
                return step(ui, defense);
            }
            let movement = step(ui, &progress.movement);
            let separator = ui.weak("›");
            let action = step(ui, &progress.action);
            movement.union(separator).union(action)
        })
        .inner;
    // Spec #156, 1.2 : le fil visé par le tutoriel.
    super::tutorial::mark(ui, crate::TutorialTarget::TurnProgress, response.rect);
    response.on_hover_text(&progress.tooltip);
}
