//! MAQUETTE de l'issue #159 (branche maquette/159-avancement-du-tour, jamais fusionnée) :
//! quatre mises en forme de l'avancement du tour, choisies par `ARCANUM_MAQUETTE_159`
//! (`barre`, `panneau`, `figurine`, `pastilles`). Textes en dur : maquette seulement.

use arcanum_core::PlayerView;
use eframe::egui::{self, Color32, Pos2, Stroke, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Step {
    Todo,
    Current,
    Done,
    Unavailable,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Progress {
    pub movement: Step,
    pub action: Step,
}

pub(super) fn mode() -> String {
    std::env::var("ARCANUM_MAQUETTE_159").unwrap_or_default()
}

pub(super) fn progress(view: &PlayerView) -> Option<Progress> {
    if view.game_end.is_some() || !view.tactic_choice.is_empty() {
        return None;
    }
    let started = view.combat.is_some()
        || view.interaction.is_some()
        || view.adventure.is_some()
        || !view.enemies_to_fight.is_empty();
    let ongoing = view.combat.as_ref().is_some_and(|combat| !combat.ended)
        || view.interaction.is_some()
        || (!view.enemies_to_fight.is_empty() && view.combat.is_none());
    let action = if ongoing {
        Step::Current
    } else if started {
        Step::Done
    } else if view.turn_action_taken {
        Step::Unavailable
    } else {
        Step::Todo
    };
    let movement = if view.movement_ended || started || view.turn_action_taken {
        Step::Done
    } else {
        Step::Current
    };
    Some(Progress { movement, action })
}

const CURRENT: Color32 = Color32::from_rgb(0xF2, 0xB8, 0x3A);
const DONE: Color32 = Color32::from_rgb(0x6F, 0xB5, 0x6F);
const TODO: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x9A);

fn color(step: Step) -> Color32 {
    match step {
        Step::Current => CURRENT,
        Step::Done => DONE,
        Step::Todo | Step::Unavailable => TODO,
    }
}

fn word(step: Step, action: bool) -> &'static str {
    match (step, action) {
        (Step::Current, _) => "en cours",
        (Step::Done, false) => "terminé",
        (Step::Done, true) => "faite",
        (Step::Todo, _) => "à faire",
        (Step::Unavailable, _) => "impossible",
    }
}

fn tooltip(progress: Progress) -> String {
    format!(
        "Mouvement : {}\nAction : {}\n\nLe mouvement vient avant l'action : commencer l'action\n(combat, interaction, site) termine le mouvement du tour.",
        word(progress.movement, false),
        word(progress.action, true)
    )
}

/// A : fil d'étapes dans la barre du haut, après la manche.
pub(super) fn bar(ui: &mut egui::Ui, progress: Progress) {
    let step = |ui: &mut egui::Ui, label: &str, step: Step| {
        let text = egui::RichText::new(label).color(color(step));
        let text = match step {
            Step::Current => text.strong().underline(),
            Step::Done => text.strikethrough(),
            Step::Todo | Step::Unavailable => text,
        };
        ui.label(text)
    };
    let tip = tooltip(progress);
    let r1 = step(ui, "Mouvement", progress.movement);
    ui.weak("›");
    let r2 = step(ui, "Action", progress.action);
    ui.weak("›");
    let r3 = step(ui, "Fin du tour", Step::Todo);
    for r in [r1, r2, r3] {
        r.on_hover_text(&tip);
    }
}

/// B : deux lignes en tête du panneau de droite.
pub(super) fn panel(ui: &mut egui::Ui, progress: Progress) {
    let tip = tooltip(progress);
    let response = egui::Frame::new()
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (label, step, action) in [
                ("Mouvement", progress.movement, false),
                ("Action", progress.action, true),
            ] {
                ui.horizontal(|ui| {
                    dot(ui, step);
                    ui.label(
                        egui::RichText::new(format!("{label} : {}", word(step, action)))
                            .color(color(step)),
                    );
                });
            }
        })
        .response;
    response.on_hover_text(tip);
}

fn dot(ui: &mut egui::Ui, step: Step) {
    let size = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(vec2(size * 0.7, size), egui::Sense::hover());
    let c = rect.center();
    let r = size * 0.3;
    match step {
        Step::Current => {
            ui.painter().circle_filled(c, r, CURRENT);
        }
        Step::Done => {
            ui.painter().circle_filled(c, r, DONE);
        }
        Step::Todo | Step::Unavailable => {
            ui.painter().circle_stroke(c, r, Stroke::new(1.5, TODO));
        }
    }
}

/// C : deux médaillons empilés à droite de la figurine du héros, sur le plateau.
pub(super) fn figure(painter: &egui::Painter, anchor: Pos2, width: f32, progress: Progress) {
    let r = (width * 0.2).clamp(10.0, 15.0);
    let font = egui::FontId::proportional(r * 1.1);
    for (i, (letter, step)) in [("M", progress.movement), ("A", progress.action)]
        .into_iter()
        .enumerate()
    {
        let center = anchor + vec2(r, (i as f32 - 0.5) * r * 2.3);
        let fill = match step {
            Step::Current => CURRENT,
            Step::Done => DONE.gamma_multiply(0.85),
            Step::Todo | Step::Unavailable => Color32::from_gray(40),
        };
        painter.circle(center, r, fill, Stroke::new(1.5, Color32::from_gray(20)));
        let text = if step == Step::Done { "✔" } else { letter };
        let text_color = match step {
            Step::Todo | Step::Unavailable => TODO,
            _ => Color32::from_gray(20),
        };
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            font.clone(),
            text_color,
        );
    }
}

/// D : pastilles à côté des boutons du bas du panneau de droite.
pub(super) fn pills(ui: &mut egui::Ui, progress: Progress) {
    let tip = tooltip(progress);
    ui.horizontal(|ui| {
        for (label, step) in [
            ("Mouvement", progress.movement),
            ("Action", progress.action),
        ] {
            let fill = match step {
                Step::Current => CURRENT,
                Step::Done => DONE,
                Step::Todo | Step::Unavailable => Color32::from_gray(60),
            };
            let text_color = match step {
                Step::Todo | Step::Unavailable => Color32::from_gray(200),
                _ => Color32::from_gray(20),
            };
            egui::Frame::new()
                .fill(fill)
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(label).color(text_color));
                })
                .response
                .on_hover_text(&tip);
        }
    });
}
