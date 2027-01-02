//! Fenêtres : chargement (spec 024), préférences (spec 080), « À propos » (spec #33) et fin de
//! partie (spec 063). Le tableau des scores (spec #74) est dans `scores.rs`, l'écran de nouvelle
//! partie dans `new_game.rs` (spec 078).

use super::widgets::{enabled_shortcut_button, shortcut_button};
use eframe::egui::{self, Color32, Sense, TextStyle, Vec2, vec2};

use arcanum_i18n::Catalog;

use super::window_cards::{card_rows, choice_card_rows, natural_width, window_limits};
use super::{IterArcanumApp, Thumbnails};
use crate::{
    AboutWindow, AltarWindow, AttendanceWindow, Button, CARD_GAP, CardChoiceWindow, Command,
    CrystalChoice, LevelChoiceWindow, MeditationWindow, OffersWindow, PreferencesWindow,
    ReclaimWindow, RepetitionWindow, ScoreWindow, SkillOffer, TacticCard, TacticDecision,
    TacticWindow, TokenChoice, row_width, volume_value_label,
};

/// Largeur à réserver pour que le titre d'une fenêtre ne soit pas tronqué : egui ne le fait pas
/// revenir à la ligne, il suit la largeur du contenu (issue privée 135).
fn title_min_width(ctx: &egui::Context, title: &str) -> f32 {
    let style = ctx.global_style();
    // Issue privée 236 : la barre de titre d'egui (0.37) entoure le titre de la marge intérieure de la
    // fenêtre et de deux espacements (un de chaque côté), et le cadre en ajoute son trait ; la
    // largeur minimale ne compte ni la marge intérieure du contenu ni le trait.
    let margin = style.spacing.window_margin.sum().x
        + 2.0 * style.spacing.item_spacing.x
        + 2.0 * style.visuals.window_stroke.width;
    let font = TextStyle::Heading.resolve(&style);
    let text = ctx.fonts_mut(|f| f.layout_no_wrap(title.to_owned(), font, Color32::WHITE));
    text.size().x + margin
}

impl IterArcanumApp {
    /// Les médaillons du détail d'une partie du tableau des scores (spec #307).
    fn score_portraits(&mut self, ctx: &egui::Context) -> super::score_detail::Portraits {
        let medallion = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::splat(super::score_detail::MEDALLION),
        );
        arcanum_core::Hero::ALL.map(|hero| {
            let (image, color) = (crate::hero_image(hero), crate::hero_color(hero));
            let paint = self.paint_in(ctx, image, color, medallion, ctx.pixels_per_point());
            (hero, paint)
        })
    }

    /// Fenêtres communes au lancement et à la partie : chargement (spec 024) et nouvelle partie
    /// (spec 065).
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        let mut clicked = None;
        if let Some(window) = self.client.load_window(&self.catalog) {
            egui::Window::new(&window.title)
                .min_width(title_min_width(ctx, &window.title))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    if let Some(empty) = &window.empty {
                        ui.label(empty);
                    }
                    for line in &window.lines {
                        ui.horizontal(|ui| {
                            ui.add_enabled(line.load.is_some(), egui::Label::new(&line.text));
                            if let Some(button) = &line.load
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
                    if shortcut_button(
                        ui,
                        &window.close.label,
                        window.close.shortcut.as_deref(),
                        &self.catalog,
                    )
                    .clicked()
                    {
                        clicked = Some(window.close.command);
                    }
                });
        }
        // Spec 080 : la fenêtre des préférences, au-dessus de l'écran et de ses fenêtres.
        if let Some(window) = self.client.preferences_window(&self.catalog) {
            let edit = preferences_window(ctx, &window, &self.catalog);
            clicked = edit.clicked.or(clicked);
            // Spec 081 : un curseur réglé au clavier s'enregistre 1 s après son dernier
            // changement (C21) ; glissé, il s'enregistre au lâcher.
            if edit.keyboard_volume {
                self.volume_save_at = Some(ctx.input(|input| input.time) + VOLUME_KEY_DELAY);
            }
            for command in edit.volumes {
                self.client.command(command);
                ctx.request_repaint();
            }
        }
        // Spec #33 : « À propos », exclusive des préférences (C7).
        if let Some(window) = self.client.about_window(&self.catalog) {
            clicked = about_window(ctx, &window, &self.catalog).or(clicked);
        }
        // Spec #74 : le tableau des scores, par-dessus la partie ou le lancement.
        if let Some(window) = self.client.scores_window(&self.catalog) {
            let portraits = self.score_portraits(ctx);
            clicked =
                super::scores::scores_window(ctx, &window, &portraits, &self.catalog).or(clicked);
        }
        if let Some(deadline) = self.volume_save_at {
            let now = ctx.input(|input| input.time);
            if now >= deadline {
                self.volume_save_at = None;
                self.client.command(Command::SaveVolumes);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(deadline - now));
            }
        }
        // Spec 074, Q1 : la confirmation de Quitter, par-dessus tout le reste.
        if let Some(window) = self.client.quit_window(&self.catalog) {
            egui::Window::new(&window.title)
                .min_width(title_min_width(ctx, &window.title))
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label(&window.text);
                    ui.horizontal(|ui| {
                        for button in [&window.quit, &window.cancel] {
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
        if let Some(command) = clicked {
            self.client.command(command);
            ctx.request_repaint();
        }
    }
}

/// Délai entre le dernier changement d'un curseur au clavier et l'enregistrement (spec 081).
const VOLUME_KEY_DELAY: f64 = 1.0;

/// Ce que la fenêtre des préférences a reçu dans l'image.
struct PreferencesEdit {
    /// La commande cliquée.
    clicked: Option<Command>,
    /// Spec 081 : `SetVolume` pendant un glissé ou au clavier, `SaveVolumes` au lâcher.
    volumes: Vec<Command>,
    /// Un curseur a changé sans glissé (flèches du clavier).
    keyboard_volume: bool,
}

/// Fenêtre des préférences (spec 080) : la langue, le plein écran au lancement, les volumes
/// (spec 081). La croix fait comme « Fermer ».
fn preferences_window(
    ctx: &egui::Context,
    window: &PreferencesWindow,
    catalog: &Catalog,
) -> PreferencesEdit {
    let mut clicked = None;
    let mut volumes = Vec::new();
    let mut keyboard_volume = false;
    let mut open = true;
    egui::Window::new(&window.title)
        .min_width(title_min_width(ctx, &window.title).max(320.0))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.strong(&window.language_label);
            let selected = window
                .languages
                .iter()
                .find(|option| option.checked)
                .map_or("", |option| option.label.as_str());
            egui::ComboBox::from_id_salt("preferences_language")
                .selected_text(selected)
                .width(280.0)
                .show_ui(ui, |ui| {
                    for option in &window.languages {
                        if ui.selectable_label(option.checked, &option.label).clicked()
                            && !option.checked
                        {
                            clicked = Some(option.command);
                        }
                    }
                });
            ui.add_space(12.0);
            // Spec #5 : la section « Affichage », en gras comme « Langue » et « Son ».
            ui.strong(&window.display_label);
            let mut fullscreen = window.fullscreen_at_launch;
            if ui
                .checkbox(&mut fullscreen, &window.fullscreen_label)
                .changed()
            {
                clicked = Some(Command::SetFullscreenAtLaunch(fullscreen));
            }
            ui.label(egui::RichText::new(&window.fullscreen_hint).weak());
            let mut animations = window.animations;
            if ui
                .checkbox(&mut animations, &window.animations_label)
                .changed()
            {
                clicked = Some(Command::SetAnimations(animations));
            }
            // Spec #200 (C28) : la vitesse de l'ordinateur, trois boutons radio.
            ui.horizontal(|ui| {
                ui.label(&window.ai_speed_label);
                for option in &window.ai_speeds {
                    if ui.radio(option.checked, &option.label).clicked() {
                        clicked = Some(option.command);
                    }
                }
            });
            // Spec #313 (C17) : la pause après chaque tour de l'ordinateur.
            let mut pause = window.ai_turn_pause;
            if ui
                .checkbox(&mut pause, &window.ai_turn_pause_label)
                .changed()
            {
                clicked = Some(Command::SetAiTurnPause(pause));
            }
            ui.add_space(12.0);
            ui.strong(&window.sound_label);
            egui::Grid::new("preferences_volumes")
                .num_columns(2)
                .show(ui, |ui| {
                    for slider in &window.volumes {
                        ui.label(&slider.label);
                        let mut value = slider.value;
                        let response = ui.add(
                            egui::Slider::new(&mut value, 0..=100).custom_formatter(|v, _| {
                                // Valeur entière de 0 à 100 : la conversion ne perd rien.
                                volume_value_label(v.round().clamp(0.0, 100.0) as u8, catalog)
                            }),
                        );
                        if response.changed() {
                            volumes.push(Command::SetVolume(slider.category, value));
                            keyboard_volume |= !response.dragged();
                        }
                        if response.drag_stopped() {
                            volumes.push(Command::SaveVolumes);
                        }
                        ui.end_row();
                    }
                });
            if let Some(no_audio) = &window.no_audio {
                ui.colored_label(ui.visuals().warn_fg_color, no_audio);
            }
            if let Some(not_saved) = &window.not_saved {
                ui.add_space(8.0);
                ui.colored_label(ui.visuals().warn_fg_color, not_saved);
            }
            ui.add_space(8.0);
            if close_button(ui, &window.close, catalog) {
                clicked = Some(window.close.command);
            }
        });
    if !open {
        clicked = Some(window.close.command);
    }
    PreferencesEdit {
        clicked,
        volumes,
        keyboard_volume,
    }
}

/// Le bouton « Fermer » des préférences et d'« À propos », calé à droite ; `true` s'il est cliqué.
fn close_button(ui: &mut egui::Ui, close: &Button, catalog: &Catalog) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
        shortcut_button(ui, &close.label, close.shortcut.as_deref(), catalog).clicked()
    })
    .inner
}

/// Fenêtre « À propos » (spec #33, C4) : centrée, comme les préférences ; la croix fait comme
/// « Fermer ». Le lien « Code source » ouvre le navigateur.
fn about_window(ctx: &egui::Context, window: &AboutWindow, catalog: &Catalog) -> Option<Command> {
    let mut clicked = None;
    let mut open = true;
    // Plus large que les préférences : les lignes de licence tiennent sur une ligne.
    egui::Window::new(&window.title)
        .min_width(title_min_width(ctx, &window.title).max(480.0))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.heading(&window.name);
            ui.label(&window.version);
            ui.add_space(12.0);
            ui.label(&window.license_code);
            ui.label(&window.license_assets);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&window.unofficial).weak());
            ui.add_space(8.0);
            ui.add(egui::Hyperlink::from_label_and_url(
                &window.repository_label,
                &window.repository_url,
            ));
            ui.label(&window.sounds);
            ui.add_space(8.0);
            if close_button(ui, &window.close, catalog) {
                clicked = Some(window.close.command);
            }
        });
    if !open {
        clicked = Some(window.close.command);
    }
    clicked
}

/// Fenêtre de fin (spec 063), centrée, avec « Nouvelle partie… » (spec 065) : la commande cliquée.
pub(super) fn score_window(
    ctx: &egui::Context,
    window: &ScoreWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(&window.reason);
            // Spec 064 : la mission accomplie ou échouée, en gras sous la raison.
            if let Some(outcome) = &window.outcome {
                ui.strong(outcome);
            }
            ui.add_space(8.0);
            // Spec #192 (C23) : à plusieurs, le vainqueur et une colonne par joueur.
            if let (Some(winner), Some(table)) = (&window.winner, &window.table) {
                ui.heading(winner);
                ui.add_space(6.0);
                score_table(ui, table, true);
            } else {
                // Spec #439 (C37) : le vainqueur seul, puis où chacun a fini.
                if let Some(winner) = &window.winner {
                    ui.heading(winner);
                    ui.add_space(6.0);
                }
                // Spec #198 (C38) : en coopération, le tableau puis le score d'équipe.
                if let Some(table) = &window.table {
                    score_table(ui, table, false);
                    ui.add_space(6.0);
                }
                for line in &window.lines {
                    ui.label(line);
                }
                if !window.total.is_empty() {
                    ui.strong(&window.total);
                    ui.small(&window.no_titles);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if shortcut_button(
                    ui,
                    &window.close.label,
                    window.close.shortcut.as_deref(),
                    catalog,
                )
                .clicked()
                {
                    clicked = Some(window.close.command);
                }
                // Spec 065 : à côté de « Voir le plateau ».
                if shortcut_button(
                    ui,
                    &window.new_game.label,
                    window.new_game.shortcut.as_deref(),
                    catalog,
                )
                .clicked()
                {
                    clicked = Some(window.new_game.command);
                }
                // Spec #74 C18 : à côté de « Nouvelle partie… ».
                if shortcut_button(
                    ui,
                    &window.scores.label,
                    window.scores.shortcut.as_deref(),
                    catalog,
                )
                .clicked()
                {
                    clicked = Some(window.scores.command);
                }
            });
        });
    clicked
}

/// Spec #192 (C23) : le décompte de chaque joueur, une colonne par joueur ; il défile en hauteur
/// si besoin. Spec #193 (C28) : la fenêtre s'élargit à la ligne Cités, plus longue, au lieu de
/// cacher les colonnes suivantes.
fn score_table(ui: &mut egui::Ui, table: &crate::ScoreTable, total_row: bool) {
    egui::ScrollArea::vertical()
        .max_height(360.0)
        .show(ui, |ui| {
            egui::Grid::new("score_table")
                .striped(true)
                .spacing(vec2(16.0, 4.0))
                .show(ui, |ui| {
                    ui.label("");
                    for column in &table.columns {
                        ui.strong(column);
                    }
                    ui.end_row();
                    let last = table.rows.len().saturating_sub(1);
                    for (index, row) in table.rows.iter().enumerate() {
                        if total_row && index == last {
                            ui.strong(&row.label);
                            for cell in &row.cells {
                                ui.strong(cell);
                            }
                        } else {
                            ui.label(&row.label);
                            for cell in &row.cells {
                                ui.label(cell);
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

/// Fenêtre Offres (spec 050), centrée : les cartes de la main en rangées (spec #32) ; actions
/// avancées et sorts côte à côte quand la largeur le permet, unités dessous (Q1) ; elle défile
/// plutôt que de dépasser l'écran (L2). « Prendre » pendant le choix d'une action avancée ; la
/// croix et « Fermer » seulement hors du choix.
pub(super) fn offers_window(
    ctx: &egui::Context,
    window: &OffersWindow,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    let mut open = true;
    let (max_width, max_height) = window_limits(ctx);
    let frame = egui::Window::new(&window.title)
        .id(egui::Id::unique("offers_window"))
        .min_width(title_min_width(ctx, &window.title))
        .max_width(max_width)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .open(&mut open);
    frame.show(ctx, |ui| {
        let id = egui::Id::unique("offers_rows");
        egui::ScrollArea::vertical()
            .max_height(max_height)
            .show(ui, |ui| {
                let (top, bottom) = window.columns.split_at(window.columns.len().min(2));
                let gap = 2.0 * CARD_GAP;
                let side_by_side = top
                    .iter()
                    .map(|column| natural_width(&column.cards))
                    .sum::<f32>()
                    + gap
                    <= max_width;
                let mut offer =
                    |ui: &mut egui::Ui, index: usize, width: f32, peer: Option<usize>| {
                        let column = &window.columns[index];
                        ui.vertical(|ui| {
                            ui.strong(&column.title);
                            let shown = card_rows(
                                ui,
                                id.with(index),
                                peer.map(|peer| id.with(peer)),
                                &column.cards,
                                width,
                                thumbnails,
                                catalog,
                            );
                            clicked = shown.or(clicked);
                        });
                    };
                if side_by_side {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (index, column) in top.iter().enumerate() {
                            offer(ui, index, natural_width(&column.cards), Some(1 - index));
                        }
                    });
                } else {
                    for index in 0..top.len() {
                        offer(ui, index, max_width, None);
                    }
                }
                for index in top.len()..top.len() + bottom.len() {
                    offer(ui, index, max_width, None);
                }
            });
        if shortcut_button(
            ui,
            &window.close.label,
            window.close.shortcut.as_deref(),
            catalog,
        )
        .clicked()
        {
            clicked = Some(window.close.command);
        }
    });
    if !open {
        clicked = Some(window.close.command);
    }
    clicked
}

/// Fenêtre « Récompense : prenez un artefact » (spec 041) : un artefact par colonne, nom, texte et
/// « Valider » ; elle ne se ferme pas, le choix est obligatoire.
/// La fenêtre du choix de la couleur du cristal (spec 044, C46) : un bouton par couleur, grisé
/// si l'inventaire en est plein.
pub(super) fn crystal_window(
    ctx: &egui::Context,
    window: &CrystalChoice,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("crystal_window"))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for button in &window.colors {
                    super::bottom_panel::crystal_swatch(ui, button.color);
                    if enabled_shortcut_button(
                        ui,
                        button.command.is_some(),
                        &button.label,
                        button.shortcut.as_deref(),
                        catalog,
                    )
                    .clicked()
                    {
                        clicked = button.command;
                    }
                    ui.add_space(6.0);
                }
            });
        });
    clicked
}

/// Spec #194 (C36) : « Léa vous attaque », le pillage s'il est légal, puis les deux défenses,
/// chacune avec son aide ; la défense complète grisée porte sa raison.
pub(super) fn attendance_window(
    ctx: &egui::Context,
    window: &AttendanceWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("attendance_window"))
        .min_width(title_min_width(ctx, &window.title).max(360.0))
        .max_width(420.0)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            if let Some(button) = &window.plunder
                && shortcut_button(ui, &button.label, button.shortcut.as_deref(), catalog).clicked()
            {
                clicked = Some(button.command);
            }
            for option in &window.options {
                ui.add_space(8.0);
                let response = enabled_shortcut_button(
                    ui,
                    option.command.is_some(),
                    &option.label,
                    None,
                    catalog,
                );
                if response.clicked() {
                    clicked = option.command;
                }
                ui.add(egui::Label::new(&option.hint).wrap());
                if let Some(refused) = &option.refused {
                    ui.add(egui::Label::new(egui::RichText::new(refused).weak()).wrap());
                }
            }
        });
    clicked
}

/// La fenêtre du choix en attente de Rituel de sang renforcé (spec 056, C4, C5) : six couleurs de
/// jeton, puis les paiements du cristal et « Non merci ».
pub(super) fn token_window(
    ctx: &egui::Context,
    window: &TokenChoice,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        // Une fenêtre par étape : egui garde la largeur d'une fenêtre, le titre plus long du
        // cristal serait tronqué.
        .id(egui::Id::unique(if window.tokens.is_empty() {
            "token_window_crystal"
        } else {
            "token_window"
        }))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // Sur une seule ligne : repliée, elle séparerait un jeton de son bouton.
            ui.horizontal(|ui| {
                for button in &window.tokens {
                    super::bottom_panel::mana_swatch(ui, button.color);
                    if shortcut_button(ui, &button.label, button.shortcut.as_deref(), catalog)
                        .clicked()
                    {
                        clicked = Some(button.command);
                    }
                    ui.add_space(6.0);
                }
            });
            for button in window.payments.iter().chain(&window.decline) {
                if shortcut_button(ui, &button.label, button.shortcut.as_deref(), catalog).clicked()
                {
                    clicked = Some(button.command);
                }
            }
        });
    clicked
}

/// La fenêtre de répétition de l'Effet maximum en cours (spec #6, C27) : un bouton par répétition,
/// placée comme celle de Rituel de sang renforcé.
pub(super) fn repetition_window(
    ctx: &egui::Context,
    window: &RepetitionWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("repetition_window"))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            for button in &window.buttons {
                if shortcut_button(ui, &button.label, button.shortcut.as_deref(), catalog).clicked()
                {
                    clicked = Some(button.command);
                }
            }
        });
    clicked
}

/// La fenêtre de Méditation (spec 057) : les cartes, numérotées dans l'ordre choisi, puis « Sur le
/// deck » et « Sous le deck ».
pub(super) fn meditation_window(
    ctx: &egui::Context,
    window: &MeditationWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("meditation_window"))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for card in &window.cards {
                    let label = match card.place {
                        Some(place) => format!("{place}. {}", card.name),
                        None => card.name.clone(),
                    };
                    let button = egui::Button::new(label).selected(card.place.is_some());
                    if ui.add_enabled(card.pick.is_some(), button).clicked() {
                        clicked = card.pick;
                    }
                }
            });
            ui.horizontal(|ui| {
                for button in [&window.top, &window.bottom].into_iter().flatten() {
                    if shortcut_button(ui, &button.label, button.shortcut.as_deref(), catalog)
                        .clicked()
                    {
                        clicked = Some(button.command);
                    }
                }
            });
        });
    clicked
}

pub(super) fn card_choice_window(
    ctx: &egui::Context,
    window: &CardChoiceWindow,
    id: &'static str,
    panel_top: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let (max_width, mut max_height) = window_limits(ctx);
    let mut area = ctx.content_rect();
    // Issue #377 : les unités à renvoyer se cliquent dans le panneau du bas, la fenêtre reste
    // au-dessus.
    if window.prompt.is_some() {
        max_height = (max_height - (area.bottom() - panel_top)).max(100.0);
        area.max.y = panel_top;
    }
    egui::Window::new(&window.title)
        .id(egui::Id::unique(id))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .constrain_to(area)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .max_width(max_width)
        .show(ctx, |ui| {
            let mut clicked = egui::ScrollArea::vertical()
                .max_height(max_height)
                .show(ui, |ui| {
                    let id = egui::Id::unique(("choice_rows", id));
                    choice_card_rows(ui, id, &window.cards, max_width, thumbnails, catalog)
                })
                .inner;
            // Spec #369, L4 : sous la zone qui défile, toujours visibles ; « Valider » au centre,
            // « Renoncer » ou « Annuler » (spec #20) à gauche.
            ui.add_space(4.0);
            let close = |ui: &mut egui::Ui| {
                let close = window.close.as_ref()?;
                shortcut_button(ui, &close.label, close.shortcut.as_deref(), catalog)
                    .clicked()
                    .then_some(close.command)
            };
            if let Some(validate) = &window.validate {
                let top = ui.cursor().top();
                clicked = validate_button(ui, validate, catalog).or(clicked);
                let row = egui::Rect::from_min_max(
                    egui::pos2(ui.min_rect().left(), top),
                    ui.min_rect().max,
                );
                let mut beside = ui.new_child(egui::UiBuilder::new().max_rect(row));
                clicked = close(&mut beside).or(clicked);
            } else if let Some(prompt) = &window.prompt {
                // Issue #377 : sur la rangée des boutons, sans agrandir la fenêtre.
                ui.horizontal_wrapped(|ui| {
                    clicked = close(ui).or(clicked);
                    ui.add_space(12.0);
                    ui.strong(&prompt.text);
                    let cancel = &prompt.cancel;
                    if shortcut_button(ui, &cancel.label, cancel.shortcut.as_deref(), catalog)
                        .clicked()
                    {
                        clicked = Some(cancel.command);
                    }
                });
            } else {
                clicked = close(ui).or(clicked);
            }
            clicked
        })
        .and_then(|response| response.inner)
        .flatten()
}

/// La fenêtre de la victime ou du lanceur d'un sort contre les autres joueurs (spec #206, C61,
/// C62) : les mains montrées, puis les cartes, les unités ou les cristaux au choix, et « Aucun ».
pub(super) fn rival_window(
    ctx: &egui::Context,
    window: &crate::RivalWindow,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let (max_width, max_height) = window_limits(ctx);
    let mut clicked = None;
    egui::Window::new(&window.title)
        // egui garde la largeur d'une fenêtre : une par titre, comme `token_window`.
        .id(egui::Id::unique(("rival_window", &window.title)))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .max_width(max_width)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .show(ui, |ui| {
                    // Le choix d'abord : sous une main montrée, il faudrait défiler pour « Aucun ».
                    let choosing = !window.cards.is_empty() || !window.crystals.is_empty();
                    if !choosing {
                        shown_hands(ui, window, max_width, thumbnails, catalog);
                    }
                    if !window.cards.is_empty() {
                        let id = egui::Id::unique("rival_cards");
                        clicked =
                            card_rows(ui, id, None, &window.cards, max_width, thumbnails, catalog);
                    }
                    ui.horizontal_wrapped(|ui| {
                        for button in &window.crystals {
                            if let arcanum_core::ManaColor::Basic(color) = button.color {
                                super::bottom_panel::crystal_swatch(ui, color);
                            }
                            let label =
                                super::widgets::rich_text(ui.style(), &button.label, catalog);
                            if ui.button(label).clicked() {
                                clicked = Some(button.command);
                            }
                            ui.add_space(6.0);
                        }
                    });
                    if let Some(decline) = &window.decline
                        && shortcut_button(ui, &decline.label, decline.shortcut.as_deref(), catalog)
                            .clicked()
                    {
                        clicked = Some(decline.command);
                    }
                    if choosing && !window.hands.is_empty() {
                        ui.separator();
                        shown_hands(ui, window, max_width, thumbnails, catalog);
                    }
                });
        });
    clicked
}

/// Les mains montrées par Lecture d'esprit (spec #206, C62), sans bouton.
fn shown_hands(
    ui: &mut egui::Ui,
    window: &crate::RivalWindow,
    max_width: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) {
    for (index, hand) in window.hands.iter().enumerate() {
        ui.label(&hand.text);
        let id = egui::Id::unique(("rival_hand", index));
        card_rows(ui, id, None, &hand.cards, max_width, thumbnails, catalog);
    }
}

/// Taille d'une tactique dans la grille du choix (spec 060).
const TACTIC_CARD: Vec2 = vec2(230.0, 120.0);
const TACTIC_NUMBER_SIZE: f32 = 36.0;
/// Marge intérieure et contour d'une tuile, d'un côté : le contour épais de la tuile choisie
/// prend sur la marge, pour que la tuile garde sa taille (issue #465).
const TACTIC_EDGE: f32 = 7.0;

/// La fenêtre du choix de la tactique (spec 060) : 2 lignes de 3, chaque tactique à la place de
/// son numéro, un trou pour une tactique retirée ; un clic l'encadre, « Valider » la prend.
pub(super) fn tactic_window(
    ctx: &egui::Context,
    window: &TacticWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    // Issue #465 : les six places ont la hauteur de la tuile la plus haute, relevée à l'image
    // d'avant (egui ne la connaît qu'après l'avoir dessinée).
    let height_id = egui::Id::unique("tactic_card_height");
    let height: f32 = ctx
        .data(|data| data.get_temp(height_id))
        .unwrap_or(TACTIC_CARD.y);
    let mut tallest = TACTIC_CARD.y;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("tactic_window"))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        // En haut : la main reste visible dessous, pour choisir en connaissance de cause.
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 60.0))
        .show(ctx, |ui| {
            for row in window.slots.chunks(3) {
                ui.horizontal_top(|ui| {
                    for slot in row {
                        let (command, needed) = tactic_card(ui, slot.as_ref(), height, catalog);
                        clicked = command.or(clicked);
                        tallest = tallest.max(needed);
                    }
                });
            }
            // Spec #198 (C37) : pendant le retrait de l'équipe, un clic suffit, pas de bouton.
            if let Some(button) = &window.take {
                ui.add_space(4.0);
                clicked = validate_button(ui, button, catalog).or(clicked);
            }
            super::tutorial::mark(ui, crate::TutorialTarget::Tactics, ui.min_rect());
        });
    if tallest != height {
        ctx.data_mut(|data| data.insert_temp(height_id, tallest));
        ctx.request_discard("hauteur des tuiles des tactiques");
    }
    clicked
}

/// Une place de la grille, haute de `height` : la tactique (grand numéro, nom, texte), ou un trou.
/// Rend aussi la hauteur qu'il faut à son contenu.
fn tactic_card(
    ui: &mut egui::Ui,
    card: Option<&TacticCard>,
    height: f32,
    catalog: &Catalog,
) -> (Option<Command>, f32) {
    let Some(card) = card else {
        // Retirée de la partie : la place reste vide, les autres ne bougent pas.
        let size = vec2(TACTIC_CARD.x, height) + Vec2::splat(2.0 * TACTIC_EDGE);
        ui.allocate_exact_size(size, Sense::hover());
        return (None, TACTIC_CARD.y);
    };
    let visuals = ui.visuals();
    let stroke = if card.selected {
        egui::Stroke::new(3.0, visuals.selection.stroke.color)
    } else {
        egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color)
    };
    let fill = if card.selected {
        visuals.selection.bg_fill.gamma_multiply(0.4)
    } else {
        visuals.extreme_bg_color
    };
    let mut needed = TACTIC_CARD.y;
    let response = egui::Frame::group(ui.style())
        .stroke(stroke)
        .fill(fill)
        .inner_margin(egui::Margin::same((TACTIC_EDGE - stroke.width) as i8))
        .show(ui, |ui| {
            ui.set_width(TACTIC_CARD.x);
            ui.set_min_height(height);
            let enabled = card.select.is_some();
            // Dans la rangée de la grille, le cadre hérite d'une mise en page horizontale.
            let content = ui.vertical(|ui| {
                ui.set_width(TACTIC_CARD.x);
                // La carte entière se clique : pas de curseur de sélection de texte dessus.
                ui.style_mut().interaction.selectable_labels = false;
                if !enabled {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(card.number.to_string())
                            .size(TACTIC_NUMBER_SIZE)
                            .strong(),
                    );
                    ui.add(egui::Label::new(egui::RichText::new(&card.name).heading()).wrap());
                });
                // Spec #68 : le texte réécrit, ses mots de couleur colorés.
                super::icons::marked_label(ui, &card.text, egui::RichText::new, catalog);
                // Spec #192 (C19) : « Prise par Léa ».
                if let Some(taken) = &card.taken_by {
                    ui.strong(taken);
                }
            });
            needed = content.response.rect.height();
        })
        .response;
    let response = ui.interact(response.rect, response.id.with("tactic"), Sense::click());
    super::tutorial::mark_command(ui, card.select, response.rect);
    if card.select.is_some() {
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let command = response.clicked().then_some(card.select).flatten();
    (command, needed)
}

/// Provisions avant le tour, Longue Nuit pendant la pioche (spec 060) : le texte et deux boutons.
pub(super) fn tactic_decision_window(
    ctx: &egui::Context,
    window: &TacticDecision,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.text)
        .id(egui::Id::unique("tactic_decision_window"))
        .min_width(title_min_width(ctx, &window.text))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // Spec #369, C6 : avant le dernier tour de la manche.
            if let Some(warning) = &window.warning {
                ui.label(
                    egui::RichText::new(warning)
                        .strong()
                        .color(ui.visuals().warn_fg_color),
                );
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                for button in &window.buttons {
                    let shown = if button.primary {
                        egui::Button::new(egui::RichText::new(&button.label).strong())
                            .stroke(egui::Stroke::new(2.0, super::CHOICE_STROKE))
                    } else {
                        egui::Button::new(&button.label)
                    };
                    if ui.add_enabled(button.command.is_some(), shown).clicked() {
                        clicked = button.command;
                    }
                }
            });
        });
    clicked
}

/// Largeur d'une tuile de compétence : celle d'une carte, cadre compris (maquette de la spec #20).
const SKILL_TILE_WIDTH: f32 = crate::CARD_WIDTH - 16.0;
/// Espace entre deux tuiles (celui d'egui par défaut) et entre les deux listes.
const SKILL_TILE_GAP: f32 = 8.0;
const SKILL_GROUP_GAP: f32 = 16.0;

/// Hauteur visée de la zone qui défile de la fenêtre du niveau pair : compétences et une rangée
/// de cartes en 1600 × 900.
const LEVEL_WINDOW_HEIGHT: f32 = 560.0;

/// Fenêtre du niveau pair (spec #20, maquette) : en haut du plateau, compétences révélées et
/// offre commune côte à côte (la note sous l'offre commune), une tuile par compétence qu'un clic
/// encadre comme une tactique ; dessous, « Actions avancées », l'aide tant que rien n'est encadré,
/// et l'offre en cartes hors zone, grisées quand la compétence ne les laisse pas prendre ; « Valider »
/// reste sous la zone qui défile (spec #369).
pub(super) fn level_choice_window(
    ctx: &egui::Context,
    window: &LevelChoiceWindow,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    let (max_width, max_height) = window_limits(ctx);
    egui::Window::new(&window.title)
        .id(egui::Id::unique("level_choice_window"))
        .min_width(title_min_width(ctx, &window.title))
        .max_width(max_width)
        .collapsible(false)
        .resizable(false)
        // En haut : la main reste visible dessous, comme pour la tactique (spec 060).
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 40.0))
        .show(ctx, |ui| {
            // Sans hauteur minimale, egui ne donne à la zone qui défile que sa hauteur de
            // l'image précédente : les cartes seraient coupées (L1).
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .min_scrolled_height(max_height.min(LEVEL_WINDOW_HEIGHT))
                .show(ui, |ui| {
                    // Côte à côte seulement si les deux listes tiennent sur la largeur ; sinon
                    // l'une sous l'autre, chacune à la ligne : sur un petit écran, une offre
                    // commune de plusieurs joueurs débordait à droite (issue d'écran 1366x768).
                    let side_by_side = skills_width(window.revealed.len())
                        + skills_width(window.common.len())
                        + SKILL_GROUP_GAP
                        <= max_width;
                    let revealed = |ui: &mut egui::Ui| {
                        let mut clicked = None;
                        if !window.revealed.is_empty() {
                            ui.vertical(|ui| {
                                ui.strong(&window.revealed_title);
                                clicked = skill_row(ui, &window.revealed, max_width, catalog);
                            });
                        }
                        clicked
                    };
                    let common = |ui: &mut egui::Ui| {
                        let mut clicked = None;
                        if !window.common.is_empty() {
                            ui.vertical(|ui| {
                                ui.set_max_width(skills_width(window.common.len()).min(max_width));
                                ui.strong(&window.common_title);
                                clicked = skill_row(ui, &window.common, max_width, catalog);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&window.common_note).weak(),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                        clicked
                    };
                    let skills = if side_by_side {
                        ui.horizontal_top(|ui| {
                            let first = revealed(ui);
                            if !window.common.is_empty() {
                                ui.add_space(SKILL_GROUP_GAP);
                            }
                            common(ui).or(first)
                        })
                    } else {
                        ui.vertical(|ui| {
                            let first = revealed(ui);
                            common(ui).or(first)
                        })
                    };
                    clicked = skills.inner.or(clicked);
                    // Spec #156 : les compétences, puis l'offre, visées par le tutoriel.
                    super::tutorial::mark(
                        ui,
                        crate::TutorialTarget::LevelSkills,
                        skills.response.rect,
                    );
                    let offer_top = ui.cursor().top();
                    if !window.advanced_actions.is_empty() {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.strong(&window.advanced_actions_title);
                            if let Some(hint) = &window.hint {
                                let color = ui.visuals().warn_fg_color;
                                ui.label(egui::RichText::new(hint).color(color));
                            }
                        });
                        let id = egui::Id::unique("level_choice_rows");
                        let width = row_width(window.advanced_actions.len()).min(max_width);
                        if let Some(command) = choice_card_rows(
                            ui,
                            id,
                            &window.advanced_actions,
                            width,
                            thumbnails,
                            catalog,
                        ) {
                            clicked = Some(command);
                        }
                        let offer = egui::Rect::from_min_max(
                            egui::pos2(ui.min_rect().left(), offer_top),
                            egui::pos2(ui.min_rect().right(), ui.cursor().top()),
                        );
                        super::tutorial::mark(ui, crate::TutorialTarget::LevelOffer, offer);
                    }
                });
            // Spec #369, L4 : sous la zone qui défile, toujours visible.
            if let Some(validate) = &window.validate {
                ui.add_space(4.0);
                clicked = validate_button(ui, validate, catalog).or(clicked);
            }
        });
    clicked
}

/// « Valider », au centre sous les cartes (spec #369), comme dans la fenêtre de la tactique.
fn validate_button(
    ui: &mut egui::Ui,
    button: &crate::PurchaseButton,
    catalog: &Catalog,
) -> Option<Command> {
    ui.vertical_centered(|ui| {
        let response = enabled_shortcut_button(
            ui,
            button.command.is_some(),
            &button.label,
            button.shortcut.as_deref(),
            catalog,
        );
        super::tutorial::mark_command(ui, button.command, response.rect);
        response.clicked().then_some(button.command).flatten()
    })
    .inner
}

/// Une rangée de tuiles de compétence ; rend la commande cliquée (encadrer).
fn skill_row(
    ui: &mut egui::Ui,
    offers: &[SkillOffer],
    width: f32,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    let per_row =
        (((width + SKILL_TILE_GAP) / (crate::CARD_WIDTH + SKILL_TILE_GAP)) as usize).max(1);
    for row in offers.chunks(per_row) {
        ui.horizontal_top(|ui| {
            for offer in row {
                clicked = skill_tile(ui, offer, catalog).or(clicked);
            }
        });
    }
    clicked
}

/// Largeur de `count` tuiles de compétence côte à côte.
fn skills_width(count: usize) -> f32 {
    count as f32 * (crate::CARD_WIDTH + SKILL_TILE_GAP)
}

/// Une tuile de compétence : nom, fréquence, texte, encadrée comme une tactique (spec 060) ;
/// grisée quand elle ne se prend pas (compétence du héros dans l'offre commune).
fn skill_tile(ui: &mut egui::Ui, offer: &SkillOffer, catalog: &Catalog) -> Option<Command> {
    let mut clicked = None;
    let visuals = ui.visuals();
    let stroke = if offer.selected {
        egui::Stroke::new(2.5, visuals.selection.stroke.color)
    } else {
        egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color)
    };
    let fill = if offer.selected {
        visuals.selection.bg_fill.gamma_multiply(0.4)
    } else {
        Color32::TRANSPARENT
    };
    let response = egui::Frame::group(ui.style())
        .stroke(stroke)
        .fill(fill)
        .show(ui, |ui| {
            ui.set_width(SKILL_TILE_WIDTH);
            ui.vertical(|ui| {
                ui.set_width(SKILL_TILE_WIDTH);
                // La tuile entière se clique : pas de curseur de sélection de texte dessus.
                ui.style_mut().interaction.selectable_labels = false;
                ui.add_enabled_ui(offer.select.is_some(), |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&offer.name);
                        ui.weak(&offer.usage);
                    });
                    super::icons::marked_label(ui, &offer.text, egui::RichText::new, catalog);
                });
                if let Some(note) = &offer.note {
                    ui.add(egui::Label::new(egui::RichText::new(note).weak().italics()).wrap());
                }
            });
        })
        .response;
    if let Some(select) = offer.select {
        let response = ui.interact(response.rect, response.id.with("skill"), Sense::click());
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            clicked = clicked.or(Some(select));
        }
    }
    clicked
}

/// Fenêtre de l'offrande à l'autel (spec 045, C34), centrée : une ligne-bouton par paiement,
/// numérotée pour les touches 1 à 9, la note et « Annuler ».
pub(super) fn altar_window(
    ctx: &egui::Context,
    window: &AltarWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    // Issue #106 : une barre de titre n'écrit que du texte simple, sans la balise de couleur.
    let title = crate::plain_text(&window.title, catalog);
    egui::Window::new(&title)
        .id(egui::Id::unique("altar_window"))
        .min_width(title_min_width(ctx, &title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            for (place, payment) in window.payments.iter().enumerate() {
                let label = if place < 9 {
                    format!("{}  {}", place + 1, payment.label)
                } else {
                    payment.label.clone()
                };
                if shortcut_button(ui, &label, payment.shortcut.as_deref(), catalog).clicked() {
                    clicked = Some(payment.command);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(&window.note);
                if shortcut_button(
                    ui,
                    &window.cancel.label,
                    window.cancel.shortcut.as_deref(),
                    catalog,
                )
                .clicked()
                {
                    clicked = Some(window.cancel.command);
                }
            });
        });
    clicked
}

/// La fenêtre de fin de manche (spec 055, C9) : une ligne par bannière, « Garder sur l'unité » ou
/// « Reprendre » (le choix en surbrillance), puis « Valider ».
pub(super) fn reclaim_window(ctx: &egui::Context, window: &ReclaimWindow) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("reclaim_window"))
        .min_width(title_min_width(ctx, &window.title))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            for line in &window.banners {
                ui.horizontal(|ui| {
                    ui.label(&line.text);
                    for (button, selected) in [(&line.keep, !line.taken), (&line.take, line.taken)]
                    {
                        if ui
                            .add(egui::Button::new(&button.label).selected(selected))
                            .clicked()
                        {
                            clicked = Some(button.command);
                        }
                    }
                });
            }
            if let Some(confirm) = &window.confirm
                && ui.button(&confirm.label).clicked()
            {
                clicked = Some(confirm.command);
            }
        });
    clicked
}

/// Spec #197 (C32) : la fenêtre de proposition d'un assaut coopératif : une ligne par
/// participant possible, sa case « Inviter » et son compteur d'ennemis ; « Proposer » grisé tant
/// que la répartition ne va pas.
pub(super) fn cooperative_window(
    ctx: &egui::Context,
    window: &crate::ProposalWindow,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    egui::Window::new(&window.title)
        .id(egui::Id::unique("cooperative_window"))
        .min_width(title_min_width(ctx, &window.title).max(360.0))
        .max_width(440.0)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(&window.defenders);
            ui.add_space(6.0);
            egui::Grid::new("cooperative_rows")
                .spacing(vec2(12.0, 6.0))
                .show(ui, |ui| {
                    for row in &window.rows {
                        ui.strong(&row.name);
                        match &row.invite {
                            Some(invite) => {
                                let mut checked = invite.checked;
                                if ui.checkbox(&mut checked, &invite.label).clicked() {
                                    clicked = Some(invite.command);
                                }
                            }
                            None => {
                                ui.label("");
                            }
                        }
                        ui.label(&row.enemies);
                        ui.horizontal(|ui| {
                            let fewer = catalog.text("cooperative.fewer");
                            if ui
                                .add_enabled(row.minus.is_some(), egui::Button::new(fewer))
                                .clicked()
                            {
                                clicked = row.minus;
                            }
                            ui.strong(row.count.to_string());
                            let more = catalog.text("cooperative.more");
                            if ui
                                .add_enabled(row.plus.is_some(), egui::Button::new(more))
                                .clicked()
                            {
                                clicked = row.plus;
                            }
                        });
                        ui.end_row();
                    }
                });
            if let Some(hint) = &window.total_hint {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(egui::RichText::new(hint).color(super::CHOICE_STROKE)).wrap(),
                );
            }
            if let Some(line) = &window.by_spell {
                ui.add_space(4.0);
                ui.add(egui::Label::new(line).wrap());
            }
            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(&window.rules_hint).weak()).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let send = &window.send;
                if enabled_shortcut_button(ui, send.command.is_some(), &send.label, None, catalog)
                    .clicked()
                {
                    clicked = send.command;
                }
                if shortcut_button(ui, &window.cancel.label, None, catalog).clicked() {
                    clicked = Some(window.cancel.command);
                }
            });
        });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::BasicColor;

    use crate::CrystalButton;

    /// Fait tourner `show` sur quelques images, puis dit si un texte affiché a été tronqué (« … »).
    /// egui fixe la largeur d'une fenêtre à taille automatique d'après l'image précédente.
    fn shows_elided_text(mut show: impl FnMut(&egui::Context)) -> bool {
        let ctx = egui::Context::default();
        let mut elided = false;
        for _ in 0..4 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| show(ui.ctx()));
            out.textures_delta.clear();
            elided = out.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::epaint::Shape::Text(text) if text.galley.elided)
            });
        }
        elided
    }

    fn empty_catalog() -> Catalog {
        Catalog::from_json_str(arcanum_i18n::Language("fr".into()), "{}").expect("catalogue vide")
    }

    // Issues privées 135 et 236 : un titre plus large que la largeur par défaut d'une fenêtre ne doit
    // pas être tronqué ; c'est le cas où la marge de la barre de titre compte.
    #[test]
    fn long_window_title_is_not_elided() {
        let title = "Récompense : choisissez la couleur du cristal (dé or)";
        assert!(!shows_elided_text(|ctx| {
            egui::Window::new(title)
                .min_width(title_min_width(ctx, title))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label("x");
                });
        }));
    }

    // Issue privée 135 : le titre long de la fenêtre du cristal ne doit pas être coupé.
    #[test]
    fn crystal_window_title_is_not_elided() {
        let window = CrystalChoice {
            title: "Récompense : choisissez la couleur du cristal (dé or)".into(),
            colors: vec![CrystalButton {
                color: BasicColor::Red,
                label: "R".into(),
                command: None,
                shortcut: None,
            }],
        };
        let catalog = empty_catalog();
        assert!(!shows_elided_text(|ctx| {
            crystal_window(ctx, &window, &catalog);
        }));
    }

    // Spec 056 : le titre du choix du cristal de Rituel de sang renforcé, vu tronqué sous Xvfb.
    #[test]
    fn blood_rite_crystal_window_title_is_not_elided() {
        let window = TokenChoice {
            title: "Rituel de sang : payer un mana de base pour un cristal ?".into(),
            tokens: Vec::new(),
            payments: Vec::new(),
            decline: None,
        };
        let catalog = empty_catalog();
        assert!(!shows_elided_text(|ctx| {
            token_window(ctx, &window, &catalog);
        }));
    }

    /// Les hauteurs des cadres des tuiles : les rectangles de leur largeur.
    fn card_heights(shapes: &[egui::epaint::ClippedShape]) -> Vec<f32> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Rect(shape)
                    if (shape.rect.width() - TACTIC_CARD.x).abs() < 20.0 =>
                {
                    Some(shape.rect.height().round())
                }
                _ => None,
            })
            .collect()
    }

    // Issue #465 : une place vide tient la même place qu'une tuile, même haute.
    #[test]
    fn removed_tactic_keeps_a_place_as_tall_as_the_cards() {
        let catalog = empty_catalog();
        let long = "Un texte bien trop long pour la tuile. ".repeat(12);
        // Où commence la tuile du numéro 4, sous une rangée de trois places.
        let second_row_top = |first_row: [bool; 3]| {
            let mut slots: Vec<Option<TacticCard>> = first_row
                .into_iter()
                .map(|present| present.then(|| long_card(1, &long)))
                .collect();
            slots.push(Some(long_card(4, &long)));
            let window = TacticWindow {
                title: "Choisir une tactique".into(),
                slots,
                take: None,
            };
            let ctx = egui::Context::default();
            let mut top = None;
            for _ in 0..4 {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    tactic_window(ui.ctx(), &window, &catalog);
                });
                out.textures_delta.clear();
                top = out
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::epaint::Shape::Rect(shape)
                            if (shape.rect.width() - TACTIC_CARD.x).abs() < 20.0 =>
                        {
                            Some(shape.rect.top().round())
                        }
                        _ => None,
                    })
                    .reduce(f32::max);
            }
            top.expect("une tuile au moins")
        };
        // Une rangée pleine puis une rangée avec deux trous : la seconde commence au même endroit.
        assert_eq!(
            second_row_top([true; 3]),
            second_row_top([false, false, false])
        );
    }

    fn long_card(number: u8, text: &str) -> TacticCard {
        TacticCard {
            tactic: arcanum_core::Tactic::of(arcanum_core::TimeOfDay::Day)
                .nth(usize::from(number) - 1)
                .expect("six tactiques de jour"),
            number,
            name: "Tactique".into(),
            text: text.into(),
            selected: false,
            select: None,
            taken_by: None,
        }
    }

    // Issue #465 : un texte long n'agrandit pas sa seule tuile, les six restent égales.
    #[test]
    fn tactic_cards_share_the_height_of_the_tallest() {
        let card = |number: u8, text: &str| TacticCard {
            tactic: arcanum_core::Tactic::of(arcanum_core::TimeOfDay::Day)
                .nth(usize::from(number) - 1)
                .expect("six tactiques de jour"),
            number,
            name: "Tactique".into(),
            text: text.into(),
            // Choisie, son contour est plus épais : elle ne doit pas grandir pour autant.
            selected: number == 5,
            select: None,
            taken_by: None,
        };
        let long = "Un texte bien trop long pour la tuile. ".repeat(12);
        let window = TacticWindow {
            title: "Choisir une tactique".into(),
            slots: vec![
                Some(card(1, "Court.")),
                Some(card(2, "Court.")),
                Some(card(3, &long)),
                Some(card(4, "Court.")),
                Some(card(5, "Court.")),
                Some(card(6, "Court.")),
            ],
            take: None,
        };
        let catalog = empty_catalog();
        let ctx = egui::Context::default();
        let mut heights = Vec::new();
        let mut passes = 0;
        for _ in 0..4 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                tactic_window(ui.ctx(), &window, &catalog);
            });
            out.textures_delta.clear();
            passes = out.platform_output.num_completed_passes;
            heights = card_heights(&out.shapes);
        }
        assert_eq!(heights.len(), 6, "six tuiles : {heights:?}");
        assert!(heights[2] > TACTIC_CARD.y + 20.0, "{heights:?}");
        assert!(
            heights.iter().all(|height| *height == heights[2]),
            "{heights:?}"
        );
        // La hauteur trouvée, la fenêtre ne se redessine plus deux fois par image.
        assert_eq!(passes, 1);
        // Le texte long disparu, les tuiles rétrécissent dès l'image suivante.
        let mut window = window;
        window.slots[2] = Some(card(3, "Court."));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            tactic_window(ui.ctx(), &window, &catalog);
        });
        out.textures_delta.clear();
        let shrunk = card_heights(&out.shapes);
        assert!(shrunk[0] < TACTIC_CARD.y + 20.0, "{shrunk:?}");
        assert!(shrunk.iter().all(|h| *h == shrunk[0]), "{shrunk:?}");
    }
}
