//! Fenêtre du tableau des scores (spec #74) : une liste déroulante de filtre sous chaque en-tête
//! cliquable, puis les lignes, qui défilent et se déplient (spec #307). Tout le texte vient de `ScoresWindow`.

use eframe::egui::{self, Rect, vec2};
use egui_extras::{Column, TableBuilder};

use arcanum_i18n::Catalog;

use super::score_detail::{self, Portraits};
use super::widgets::shortcut_button;
use super::window_cards::window_limits;
use crate::{Command, ScoresWindow};

/// Largeur des colonnes autres que Joueurs, espacements compris.
const OTHER_COLUMNS: f32 = 835.0;
/// Hauteur d'une ligne du tableau, et de l'en-tête (libellé puis liste déroulante).
const ROW_HEIGHT: f32 = 22.0;
const HEADER_HEIGHT: f32 = 52.0;

/// La fenêtre, redimensionnable et centrée ; la croix fait comme « Fermer ».
pub(super) fn scores_window(
    ctx: &egui::Context,
    window: &ScoresWindow,
    portraits: &Portraits,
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
        .default_size(vec2(max_width.min(1180.0), max_height.min(520.0)))
        .max_width(max_width)
        .max_height(max_height)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if let Some(command) = table(ui, window, portraits) {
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
fn table(ui: &mut egui::Ui, window: &ScoresWindow, portraits: &Portraits) -> Option<Command> {
    let mut clicked = None;
    let mut shown = None;
    let body_height = (ui.available_height() - 40.0).max(ROW_HEIGHT);
    let full_width = ui.available_width();
    // Sur un petit écran, la colonne Joueurs cède sa place aux autres.
    let players_width = (full_width - OTHER_COLUMNS).clamp(120.0, 330.0);
    TableBuilder::new(ui)
        .id_salt("tableau-des-scores")
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(16.0))
        .column(Column::initial(125.0))
        .column(Column::initial(165.0))
        .column(Column::initial(players_width).clip(true))
        .column(Column::initial(135.0))
        .column(Column::initial(120.0).clip(true))
        .column(Column::initial(105.0))
        .column(Column::remainder())
        .sense(egui::Sense::click())
        // La fenêtre garde sa taille quand un filtre retire des lignes.
        .auto_shrink(false)
        .min_scrolled_height(0.0)
        .max_scroll_height(body_height)
        .header(HEADER_HEIGHT, |mut row| {
            row.col(|_| {});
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
                let detail_height = line.detail.as_ref().map_or(0.0, score_detail::height);
                body.row(ROW_HEIGHT + detail_height, |mut row| {
                    row.col(|ui| {
                        paint_fold_icon(ui, line.detail.is_some());
                        if let Some(detail) = &line.detail {
                            let rect = Rect::from_min_size(
                                ui.max_rect().min + vec2(24.0, ROW_HEIGHT + 4.0),
                                vec2(full_width - 40.0, detail_height - 8.0),
                            );
                            shown = Some((rect, ui.clip_rect().y_range(), detail));
                        }
                    });
                    for cell in &line.cells {
                        row.col(|ui| {
                            let top = ui.max_rect();
                            let line = Rect::from_min_size(top.min, vec2(top.width(), ROW_HEIGHT));
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(line)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                // Coupé par « … », le texte entier s'affiche au survol. Non
                                // sélectionnable : le clic va à la ligne.
                                |ui| ui.add(egui::Label::new(cell).truncate().selectable(false)),
                            );
                        });
                    }
                    if row.response().clicked() {
                        clicked = Some(line.toggle);
                    }
                });
            }
        });
    // Dessiné après le tableau : une cellule coupe ce qui la dépasse.
    if let Some((rect, visible, detail)) = shown {
        let clip = Rect::from_x_y_ranges(rect.x_range(), visible).intersect(ui.clip_rect());
        score_detail::show(ui, rect, clip, detail, portraits);
    }
    if let Some(message) = &window.message {
        ui.add_space(12.0);
        ui.label(egui::RichText::new(message).italics());
    }
    clicked
}

/// Le triangle à gauche d'une ligne, couché ou tourné vers le bas.
fn paint_fold_icon(ui: &mut egui::Ui, open: bool) {
    let rect = Rect::from_center_size(
        ui.max_rect().left_top() + vec2(8.0, ROW_HEIGHT / 2.0),
        vec2(12.0, 12.0),
    );
    let response = ui.interact(rect, ui.scope_id().with("pli"), egui::Sense::hover());
    let openness = if open { 1.0 } else { 0.0 };
    egui::collapsing_header::paint_default_icon(ui, openness, &response);
}
