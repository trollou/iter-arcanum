//! Spec #277 (C15, C16, C17, C23) et spec #284 : la barre d'action en bas du combat, contre les
//! monstres comme entre joueurs, avec son bouton principal à place fixe, la garde contre le
//! double-clic et la barre des phases de la tête.

use eframe::egui::{self, Color32, Frame, Rect, Sense, Stroke, pos2, vec2};

use super::widgets::shortcut_button;
use super::{CHOICE_STROKE, IterArcanumApp, SWATCH_STROKE};
use crate::{
    Button, Command, PRIMARY_GUARD_SECONDS, PhaseStep, PrimaryButton, StepState, primary_armed,
};

/// Spec #277 (C23) : la barre d'action garde sa hauteur, quoi qu'elle montre.
pub(super) const ACTION_BAR_HEIGHT: f32 = 132.0;
const PANEL_FILL: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
const DONE_PHASE: Color32 = Color32::from_rgb(0x5A, 0xA0, 0x5A);

impl IterArcanumApp {
    /// Spec #277 (C17) : retient quand le bouton principal a changé de sens (son libellé) ; vrai
    /// s'il agit.
    pub(super) fn primary_guard(&mut self, ctx: &egui::Context, label: &str) -> bool {
        let now = ctx.input(|input| input.time);
        let changed_at = match &self.primary_guard {
            Some((seen, at)) if seen == label => *at,
            _ => now,
        };
        self.primary_guard = Some((label.to_string(), changed_at));
        let armed = primary_armed(changed_at, now);
        if !armed {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                PRIMARY_GUARD_SECONDS - (now - changed_at),
            ));
        }
        armed
    }

    /// La barre des phases : étapes reliées par des traits ; l'étape suivante se clique quand elle
    /// a une commande et que la garde est levée (spec #277, C13, C14 ; spec #284, C4). Rend la
    /// commande cliquée et le rectangle de toutes les étapes.
    pub(super) fn phase_row(
        &self,
        ui: &mut egui::Ui,
        phases: &[PhaseStep],
        armed: bool,
    ) -> (Option<Command>, Option<Rect>) {
        let mut clicked = None;
        let mut all: Option<Rect> = None;
        for (index, step) in phases.iter().enumerate() {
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
            let mut response = super::combat::phase_step(ui, index, step);
            if let Some(tooltip) = &step.tooltip {
                response = response.on_hover_text(tooltip);
            }
            if step.command.is_some() {
                if response.clicked() && armed {
                    clicked = step.command;
                }
            }
            super::tutorial::mark(ui, crate::TutorialTarget::Phase(index), response.rect);
            let rect = Rect::from_min_max(start, pos2(ui.cursor().min.x, start.y + 28.0));
            all = Some(all.map_or(rect, |known| known.union(rect)));
        }
        (clicked, all)
    }

    /// Le cadre de la barre : à droite, toujours à la même place, « Annuler » puis le bouton
    /// principal ; à gauche, ce que dessine `left`, dans une zone qui défile.
    pub(super) fn action_bar_frame(
        &mut self,
        ui: &mut egui::Ui,
        stroke: Stroke,
        primary: Option<&PrimaryButton>,
        cancel: Option<&Button>,
        armed: bool,
        left: impl FnOnce(&mut Self, &mut egui::Ui) -> Option<Command>,
    ) -> Option<Command> {
        let mut clicked = None;
        Frame::group(ui.style())
            .stroke(stroke)
            .fill(PANEL_FILL)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(button) = primary {
                        clicked = self.primary_button(ui, button, armed).or(clicked);
                    }
                    if let Some(button) = cancel {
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
                            .id_salt("action_bar_left")
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                clicked = left(self, ui).or(clicked);
                            });
                    });
                });
            });
        clicked
    }

    /// Le bouton principal (spec #277, C15, C33, C35), grisé sans commande ; sa touche et son
    /// infobulle au survol.
    fn primary_button(
        &self,
        ui: &mut egui::Ui,
        button: &PrimaryButton,
        armed: bool,
    ) -> Option<Command> {
        let text = egui::RichText::new(&button.label).size(16.0).strong();
        // Spec #277 (C33) : la victoire met « Fin du combat » en avant.
        let widget = if button.emphasized {
            egui::Button::new(text.color(Color32::WHITE))
                .fill(DONE_PHASE)
                .stroke(Stroke::new(2.0, CHOICE_STROKE))
        } else {
            egui::Button::new(text)
        };
        let response = ui.add_enabled(button.command.is_some(), widget.min_size(vec2(160.0, 36.0)));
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
        (response.clicked() && armed)
            .then_some(button.command)
            .flatten()
    }
}
