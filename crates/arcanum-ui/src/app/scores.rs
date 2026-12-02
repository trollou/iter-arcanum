//! Fenêtre du tableau des scores (spec #74) : une liste déroulante de filtre sous chaque en-tête
//! cliquable, puis les lignes, qui défilent. Tout le texte vient de `ScoresWindow`.

use eframe::egui::{self, vec2};
use egui_extras::{Column, TableBuilder};

use arcanum_i18n::Catalog;

use super::widgets::shortcut_button;
use super::window_cards::window_limits;
use crate::{Command, ScoresWindow};

/// Hauteur d'une ligne du tableau, et de l'en-tête (libellé puis liste déroulante).
const ROW_HEIGHT: f32 = 22.0;
const HEADER_HEIGHT: f32 = 52.0;

/// La fenêtre, redimensionnable et centrée ; la croix fait comme « Fermer ».
pub(super) fn scores_window(
    ctx: &egui::Context,
    window: &ScoresWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    let mut open = true;
    let (max_width, max_height) = window_limits(ctx);
    egui::Window::new(&window.title)
        .collapsible(false)
        .resizable(true)
        .open(&mut open)
        // Au-dessus de l'écran de lancement et de la fenêtre de fin, comme « À propos ».
        .order(egui::Order::Foreground)
        .default_size(vec2(max_width.min(900.0), max_height.min(520.0)))
        .max_width(max_width)
        .max_height(max_height)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if let Some(command) = table(ui, window) {
                clicked = Some(command);
            }
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let close = &window.close;
                if shortcut_button(ui, &close.label, close.shortcut.as_deref(), catalog).clicked() {
                    clicked = Some(close.command);
                }
            });
        });
    if !open {
        clicked = Some(window.close.command);
    }
    clicked
}

/// En-têtes (tri au clic, filtre dessous), puis les lignes ou le message qui les remplace (C24).
fn table(ui: &mut egui::Ui, window: &ScoresWindow) -> Option<Command> {
    let mut clicked = None;
    let body_height = (ui.available_height() - 40.0).max(ROW_HEIGHT);
    let score = window
        .columns
        .iter()
        .position(|header| header.column == crate::ScoreColumn::Score);
    TableBuilder::new(ui)
        .id_salt("tableau-des-scores")
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .columns(Column::auto().at_least(90.0), window.columns.len())
        // La fenêtre garde sa taille quand un filtre retire des lignes.
        .auto_shrink(false)
        .min_scrolled_height(0.0)
        .max_scroll_height(body_height)
        .header(HEADER_HEIGHT, |mut row| {
            for header in &window.columns {
                row.col(|ui| {
                    ui.vertical(|ui| {
                        // Sur une ligne : un libellé coupé décalerait la liste de sa colonne.
                        let label = egui::Button::new(egui::RichText::new(&header.label).strong())
                            .wrap_mode(egui::TextWrapMode::Extend);
                        if ui.add(label).clicked() {
                            clicked = Some(header.sort);
                        }
                        let selected = header
                            .filter_options
                            .get(header.filter_selected)
                            .cloned()
                            .unwrap_or_default();
                        egui::ComboBox::from_id_salt(("filtre-des-scores", header.column))
                            .selected_text(selected)
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .show_ui(ui, |ui| {
                                for (index, option) in header.filter_options.iter().enumerate() {
                                    if ui
                                        .selectable_label(index == header.filter_selected, option)
                                        .clicked()
                                    {
                                        clicked = Some(header.filter_command(index));
                                    }
                                }
                            });
                    });
                });
            }
        })
        .body(|mut body| {
            for line in &window.rows {
                body.row(ROW_HEIGHT, |mut row| {
                    for (index, cell) in line.cells.iter().enumerate() {
                        row.col(|ui| {
                            let label = ui.label(cell);
                            // C21 : le détail du décompte au survol du score.
                            if Some(index) == score {
                                label.on_hover_ui(|ui| {
                                    for detail in &line.tooltip {
                                        ui.label(detail);
                                    }
                                });
                            }
                        });
                    }
                });
            }
        });
    if let Some(message) = &window.message {
        ui.add_space(12.0);
        ui.label(egui::RichText::new(message).italics());
    }
    clicked
}
