//! Écran de nouvelle partie en étapes (spec 078) : plein écran, en-tête avec la barre d'étapes,
//! liste à gauche, fiche à droite, volet « Avancé » et pied avec les boutons. Couleurs et tailles
//! de la maquette validée (issue privée 162).

use eframe::egui::{
    self, Color32, CornerRadius, Frame, Key, Margin, RichText, Sense, Stroke, Vec2, pos2, vec2,
};

use super::IterArcanumApp;
use super::widgets::{card_color, styled_rich_text};
use crate::{
    Button, CheckedOption, CityLevelButton, CityLevelOption, Command, DummyOption, HeroSheet,
    MegapolisOption, NAME_MAX_CHARS, NewGameScreen, NewGameSheet, NewGameStep, OptionsSheet,
    PlayerChip, PlayersStep, SEED_MAX_CHARS, ScenarioSheet, SheetSection, TutorialOption,
    hover_text,
};
use arcanum_i18n::Catalog;

const PAGE: Color32 = Color32::from_rgb(0x1B, 0x1C, 0x1F);
const SHEET: Color32 = Color32::from_rgb(0x24, 0x26, 0x2B);
const BOX: Color32 = Color32::from_rgb(0x1D, 0x1F, 0x23);
const BOX_STROKE: Color32 = Color32::from_rgb(0x30, 0x33, 0x3A);
const ROW_SELECTED: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x32);
const RECAP_FILL: Color32 = Color32::from_rgb(0x26, 0x28, 0x2D);
const GOLD: Color32 = Color32::from_rgb(0xE0, 0xB6, 0x4A);
const ON_GOLD: Color32 = Color32::from_rgb(0x1B, 0x1C, 0x1F);
const TITLE: Color32 = Color32::from_rgb(0xF6, 0xF3, 0xEA);
const STRONG: Color32 = Color32::from_rgb(0xF1, 0xEF, 0xE9);
const BODY: Color32 = Color32::from_rgb(0xDD, 0xDA, 0xD2);
const FLAVOR: Color32 = Color32::from_rgb(0xCF, 0xC8, 0xB4);
const MUTED: Color32 = Color32::from_rgb(0xA9, 0xA7, 0xA0);
const CAPTION: Color32 = Color32::from_rgb(0x9A, 0x98, 0x90);
const INACTIVE: Color32 = Color32::from_rgb(0x6B, 0x6E, 0x76);
const MISSING_FILL: Color32 = Color32::from_rgb(0x2B, 0x2A, 0x24);
const MISSING_STROKE: Color32 = Color32::from_rgb(0x4A, 0x45, 0x32);
const MISSING_TEXT: Color32 = Color32::from_rgb(0xD9, 0xCF, 0xA8);
const INVALID: Color32 = Color32::from_rgb(0xE5, 0x5B, 0x4B);

/// Largeur de la liste de gauche (spec 078, Interface).
const LIST_WIDTH: f32 = 340.0;
/// Illustration ronde d'un héros dans la liste, et sur sa fiche (plus petite si la fenêtre est
/// basse, L3).
const LIST_PORTRAIT: f32 = 56.0;
const SHEET_PORTRAIT: f32 = 300.0;
const SEED_FIELD_WIDTH: f32 = 220.0;
/// La place de « Votre partie : » dans l'en-tête, avant le récapitulatif.
const RECAP_LABEL_WIDTH: f32 = 130.0;
/// Côté des boutons « − » et « + » du niveau des cités.
const STEP_BUTTON: f32 = 32.0;

impl IterArcanumApp {
    /// L'écran plein, dans `ui` (la place sous la barre de menu) ; `enabled` est faux quand la
    /// fenêtre de chargement est ouverte par-dessus (L2). Rend la commande cliquée.
    pub(super) fn new_game_page(
        &mut self,
        ui: &mut egui::Ui,
        screen: &NewGameScreen,
        enabled: bool,
    ) -> Option<Command> {
        let mut clicked = None;
        let page = Frame::NONE.fill(PAGE);
        egui::Panel::top("new_game_header")
            .resizable(false)
            .frame(page.inner_margin(Margin::symmetric(40, 20)))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| header(ui, screen, &mut clicked));
            });
        egui::Panel::bottom("new_game_footer")
            .resizable(false)
            .frame(page.inner_margin(Margin::symmetric(40, 16)))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.footer(ui, screen, &mut clicked));
            });
        egui::Panel::left("new_game_list")
            .resizable(false)
            .exact_size(LIST_WIDTH + 40.0)
            .show_separator_line(false)
            .frame(page.inner_margin(Margin {
                left: 40,
                right: 0,
                top: 24,
                bottom: 24,
            }))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.list(ui, screen, &mut clicked));
            });
        egui::CentralPanel::default()
            .frame(page.inner_margin(Margin {
                left: 32,
                right: 40,
                top: 24,
                bottom: 24,
            }))
            .show(ui, |ui| {
                Frame::NONE
                    .fill(SHEET)
                    .stroke(Stroke::new(1.0, BOX_STROKE))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(36, 28))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        // L3 : la fiche défile, l'en-tête et le pied restent en place.
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match &screen.sheet {
                                NewGameSheet::Scenario(sheet) => {
                                    scenario_sheet(ui, sheet);
                                    if let Some(tutorial) = &screen.tutorial {
                                        ui.add_enabled_ui(enabled, |ui| {
                                            tutorial_option(ui, tutorial, &mut clicked)
                                        });
                                    }
                                }
                                NewGameSheet::Hero(sheet) => self.hero_sheet(ui, sheet),
                                NewGameSheet::Options(sheet) => {
                                    options_help(ui, sheet);
                                    if screen.step == NewGameStep::Options {
                                        ui.add_space(24.0);
                                        ui.add_enabled_ui(enabled, |ui| {
                                            self.seed_field(ui, screen, &mut clicked)
                                        });
                                    }
                                }
                            });
                    });
            });
        clicked
    }

    fn list(&mut self, ui: &mut egui::Ui, screen: &NewGameScreen, clicked: &mut Option<Command>) {
        ui.label(
            RichText::new(screen.list_title.to_uppercase())
                .size(14.0)
                .strong()
                .color(CAPTION),
        );
        ui.add_space(8.0);
        let rows: Vec<Row> = match screen.step {
            NewGameStep::Scenario => screen
                .scenarios
                .iter()
                .map(|choice| Row {
                    name: &choice.name,
                    tagline: &choice.tagline,
                    selected: choice.selected,
                    accent: GOLD,
                    portrait: None,
                    enabled: true,
                    command: choice.command,
                })
                .collect(),
            NewGameStep::Hero => {
                // Spec #192 (C9) : une pastille par joueur, au-dessus des héros.
                player_chips(ui, &screen.player_chips, &self.catalog, clicked);
                screen
                    .heroes
                    .iter()
                    .map(|choice| Row {
                        name: &choice.name,
                        tagline: &choice.tagline,
                        selected: choice.selected,
                        accent: crate::hero_color(choice.hero),
                        portrait: Some((choice.portrait, choice.image, choice.fallback)),
                        enabled: choice.enabled,
                        command: choice.command,
                    })
                    .collect()
            }
            // Spec #192 : le nombre de joueurs et leurs noms.
            NewGameStep::Players => {
                if let Some(players) = &screen.players {
                    self.players_list(ui, players, clicked);
                }
                return;
            }
            // Spec 061 : la case du fantôme et la liste de son héros.
            NewGameStep::Board | NewGameStep::Options => {
                if let NewGameSheet::Options(sheet) = &screen.sheet {
                    options_list(ui, sheet, clicked);
                }
                return;
            }
        };
        for row in rows {
            let frame = Frame::NONE
                .fill(if row.selected { ROW_SELECTED } else { PAGE })
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(16, 12));
            let response = frame
                .show(ui, |ui| {
                    ui.set_width(LIST_WIDTH - 32.0);
                    if !row.enabled {
                        ui.disable();
                    }
                    ui.horizontal(|ui| {
                        if let Some((portrait, image, fallback)) = row.portrait {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(LIST_PORTRAIT), Sense::hover());
                            self.paint_portrait(ui, portrait, image, fallback, rect);
                            ui.add_space(6.0);
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(row.name).size(18.0).strong().color(STRONG));
                            ui.label(RichText::new(row.tagline).size(14.0).color(MUTED));
                        });
                    });
                })
                .response;
            if row.selected {
                // Liseré à gauche : or pour un scénario, couleur du héros pour un héros.
                let rect = response.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(rect.min, pos2(rect.min.x + 4.0, rect.max.y)),
                    CornerRadius::same(2),
                    row.accent,
                );
            }
            if row.enabled {
                let response = ui.interact(response.rect, response.id.with("row"), Sense::click());
                if response.clicked() {
                    *clicked = Some(row.command);
                }
                response.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
            ui.add_space(6.0);
        }
        // Spec #156, C4 : « Le tutoriel se joue avec Tovak. » sous les héros.
        if screen.step == NewGameStep::Hero
            && let Some(locked) = &screen.hero_locked
        {
            locked_note(ui, locked);
        }
    }

    /// Spec #192 (C7, C8, L1) : les boutons 1 à 4, puis le champ du nom de chaque joueur.
    fn players_list(
        &mut self,
        ui: &mut egui::Ui,
        players: &PlayersStep,
        clicked: &mut Option<Command>,
    ) {
        ui.label(
            RichText::new(&players.count_label)
                .size(17.0)
                .strong()
                .color(TITLE),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for count in &players.counts {
                let text = RichText::new(&count.label)
                    .size(18.0)
                    .strong()
                    .color(if count.selected { ON_GOLD } else { STRONG });
                let button = egui::Button::new(text)
                    .min_size(vec2(48.0, 40.0))
                    .corner_radius(CornerRadius::same(8))
                    .fill(if count.selected { GOLD } else { ROW_SELECTED });
                if ui.add_enabled(count.enabled, button).clicked() {
                    *clicked = Some(count.command);
                }
            }
        });
        if let Some(locked) = &players.locked {
            locked_note(ui, locked);
        }
        ui.add_space(16.0);
        for row in &players.rows {
            ui.label(RichText::new(&row.label).size(14.0).color(CAPTION));
            let mut name = row.name.clone();
            let response = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .char_limit(NAME_MAX_CHARS)
                    .hint_text(&row.hint)
                    .font(egui::FontId::proportional(16.0))
                    .desired_width(LIST_WIDTH - 32.0),
            );
            if response.changed() {
                self.client.set_player_name(row.index, &name);
            }
            // Spec #200 (C26, L2) : « Humain », « Ordinateur » et le niveau.
            if let Some(seat) = &row.seat {
                ui.horizontal(|ui| {
                    for toggle in [&seat.human, &seat.ai] {
                        let response = ui.add_enabled(
                            toggle.enabled,
                            egui::Button::selectable(toggle.selected, &toggle.label),
                        );
                        let response = match &toggle.tooltip {
                            Some(tooltip) => response.on_disabled_hover_text(tooltip),
                            None => response,
                        };
                        if response.clicked() && !toggle.selected {
                            *clicked = Some(toggle.command);
                        }
                    }
                    if let Some(chosen) = seat.levels.iter().find(|level| level.selected) {
                        ui.add_space(12.0);
                        ui.label(RichText::new(&seat.level_label).color(CAPTION));
                        egui::ComboBox::from_id_salt(("ai_level", row.index))
                            .selected_text(&chosen.label)
                            .show_ui(ui, |ui| {
                                for level in &seat.levels {
                                    if ui.selectable_label(level.selected, &level.label).clicked() {
                                        *clicked = Some(level.command);
                                    }
                                }
                            });
                    }
                });
            }
            ui.add_space(8.0);
        }
    }

    fn hero_sheet(&mut self, ui: &mut egui::Ui, sheet: &HeroSheet) {
        // L3 : l'illustration se réduit quand la fenêtre est basse.
        let portrait = SHEET_PORTRAIT.min(ui.ctx().content_rect().height() * 0.3);
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(portrait), Sense::hover());
            self.paint_portrait(ui, sheet.portrait, sheet.image, sheet.fallback, rect);
            ui.add_space(28.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&sheet.name).size(34.0).strong().color(TITLE));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&sheet.description)
                        .size(18.0)
                        .italics()
                        .color(FLAVOR),
                );
                ui.add_space(16.0);
                section(ui, &sheet.style);
                ui.add_space(16.0);
                ui.label(
                    RichText::new(&sheet.own_cards_title)
                        .size(17.0)
                        .strong()
                        .color(GOLD),
                );
                ui.add_space(6.0);
                let catalog = &self.catalog;
                ui.columns(sheet.own_cards.len().max(1), |columns| {
                    for (ui, card) in columns.iter_mut().zip(&sheet.own_cards) {
                        let response = Frame::NONE
                            .fill(BOX)
                            .stroke(Stroke::new(1.0, BOX_STROKE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin {
                                left: 16,
                                right: 16,
                                top: 20,
                                bottom: 14,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // Hors de la disposition justifiée des colonnes, qui étirerait
                                // les espaces du texte.
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&card.name)
                                                .size(18.0)
                                                .strong()
                                                .color(STRONG),
                                        );
                                        ui.label(
                                            RichText::new(&card.replaces).size(13.0).color(MUTED),
                                        );
                                    });
                                    ui.add_space(6.0);
                                    effect_block(ui, &card.basic_title, &card.basic, catalog);
                                    ui.add_space(6.0);
                                    effect_block(ui, &card.strong_title, &card.strong, catalog);
                                });
                            })
                            .response;
                        // Bandeau de la couleur de la carte, en haut.
                        let rect = response.rect;
                        ui.painter().rect_filled(
                            egui::Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + 8.0)),
                            CornerRadius {
                                nw: 12,
                                ne: 12,
                                sw: 0,
                                se: 0,
                            },
                            card_color(card.color),
                        );
                    }
                });
            });
        });
    }

    /// Le portrait généré du héros, aux coins arrondis (C9b) ; sans lui, son médaillon SVG.
    fn paint_portrait(
        &mut self,
        ui: &egui::Ui,
        portrait: crate::Illustration,
        image: crate::ImageId,
        fallback: Color32,
        rect: egui::Rect,
    ) {
        match self.illustration_texture(ui.ctx(), portrait) {
            Some(texture) => {
                // Arrondi proportionnel : 10 points pour la liste, davantage en grand.
                let radius = (rect.width() / 6.0).clamp(8.0, 24.0);
                egui::Image::from_texture((texture.id, rect.size()))
                    .corner_radius(CornerRadius::same(radius as u8))
                    .paint_at(ui, rect);
            }
            None => self.paint_image(ui, image, fallback, rect),
        }
    }

    fn seed_field(
        &mut self,
        ui: &mut egui::Ui,
        screen: &NewGameScreen,
        clicked: &mut Option<Command>,
    ) {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&screen.seed_label)
                    .size(17.0)
                    .strong()
                    .color(TITLE),
            );
            let mut seed = self.client.seed_text().unwrap_or_default().to_string();
            // Spec #156, C4 : la graine est imposée par le tutoriel.
            let response = ui.add_enabled(
                screen.seed_locked.is_none(),
                egui::TextEdit::singleline(&mut seed)
                    .char_limit(SEED_MAX_CHARS)
                    .font(egui::FontId::proportional(16.0))
                    .desired_width(SEED_FIELD_WIDTH),
            );
            if response.changed() {
                self.client.set_seed_text(&seed);
            }
            // Entrée depuis le champ de la graine commence aussi la partie (spec 065).
            if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                *clicked = Some(screen.start.command);
            }
            let hint = screen.seed_locked.as_ref().unwrap_or(&screen.seed_hint);
            ui.add(egui::Label::new(RichText::new(hint).size(14.0).color(MUTED)).wrap());
        });
        if let Some(invalid) = &screen.seed_invalid {
            ui.label(RichText::new(invalid).size(14.0).color(INVALID));
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, screen: &NewGameScreen, clicked: &mut Option<Command>) {
        ui.horizontal(|ui| {
            for button in [
                &screen.continue_game,
                &screen.load,
                &screen.preferences,
                &screen.scores,
            ]
            .into_iter()
            .flatten()
            {
                if self.page_button(ui, button, true, false).clicked() {
                    *clicked = Some(button.command);
                }
            }
            ui.vertical(|ui| {
                if let Some(warning) = &screen.abandon_warning {
                    ui.label(RichText::new(warning).size(15.0).color(BODY));
                }
                if let Some(invalid) = &screen.seed_invalid {
                    ui.label(RichText::new(invalid).size(15.0).color(INVALID));
                }
                if let Some(notice) = &screen.notice {
                    ui.label(RichText::new(notice).size(15.0).color(INVALID));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // De droite à gauche : Suivant, Commencer, Annuler.
                if let Some(next) = &screen.next
                    && self.page_button(ui, next, true, true).clicked()
                {
                    *clicked = Some(next.command);
                }
                let start = Button {
                    label: screen.start.label.clone(),
                    command: screen.start.command,
                    shortcut: screen.start.shortcut.clone(),
                };
                // Bouton principal : Commencer à l'étape Héros, Suivant à l'étape Scénario.
                if self
                    .page_button(ui, &start, screen.start.enabled, screen.next.is_none())
                    .clicked()
                {
                    *clicked = Some(start.command);
                }
                if let Some(cancel) = &screen.cancel
                    && self.page_button(ui, cancel, true, false).clicked()
                {
                    *clicked = Some(cancel.command);
                }
            });
        });
    }

    /// Un bouton du pied, texte agrandi ; `primary` : fond or.
    fn page_button(
        &self,
        ui: &mut egui::Ui,
        button: &Button,
        enabled: bool,
        primary: bool,
    ) -> egui::Response {
        let text = RichText::new(&button.label).size(17.0);
        let widget = if primary {
            super::widgets::primary_button(text)
        } else {
            egui::Button::new(text)
        }
        .min_size(vec2(0.0, 40.0));
        let response = ui.add_enabled(enabled, widget);
        match hover_text(None, button.shortcut.as_deref(), &self.catalog) {
            Some(text) => response
                .on_hover_text(text.clone())
                .on_disabled_hover_text(text),
            None => response,
        }
    }
}

/// Une ligne de la liste de gauche.
struct Row<'a> {
    name: &'a str,
    tagline: &'a str,
    selected: bool,
    accent: Color32,
    portrait: Option<(crate::Illustration, crate::ImageId, Color32)>,
    /// Spec #156, C4 : héros grisé pendant le tutoriel.
    enabled: bool,
    command: Command,
}

/// En-tête : titre, barre d'étapes, récapitulatif à droite.
fn header(ui: &mut egui::Ui, screen: &NewGameScreen, clicked: &mut Option<Command>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&screen.title)
                .size(28.0)
                .strong()
                .color(TITLE),
        );
        ui.add_space(32.0);
        for (index, tab) in screen.steps.iter().enumerate() {
            if index > 0 {
                // Séparateur dessiné, pas écrit (spec 078, Libellés).
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                let c = rect.center();
                ui.painter().line_segment(
                    [pos2(c.x - 3.0, c.y - 5.0), pos2(c.x + 3.0, c.y)],
                    Stroke::new(1.5, INACTIVE),
                );
                ui.painter().line_segment(
                    [pos2(c.x + 3.0, c.y), pos2(c.x - 3.0, c.y + 5.0)],
                    Stroke::new(1.5, INACTIVE),
                );
            }
            let color = if tab.active { GOLD } else { BODY };
            let label = RichText::new(format!("{}  {}", tab.number, tab.label))
                .size(16.0)
                .strong()
                .color(if tab.active { ON_GOLD } else { color });
            let button = egui::Button::new(label)
                .corner_radius(CornerRadius::same(20))
                .min_size(vec2(0.0, 36.0));
            let button = if tab.active {
                button.fill(GOLD)
            } else {
                button.fill(PAGE).stroke(Stroke::new(1.0, BOX_STROKE))
            };
            if ui.add(button).clicked() {
                *clicked = Some(tab.command);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            Frame::NONE
                .fill(RECAP_FILL)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    // Spec #438 : avec toutes ses options, il passe à la ligne au lieu de couvrir
                    // les étapes ; « Votre partie : » garde sa place à gauche.
                    ui.set_max_width((ui.available_width() - RECAP_LABEL_WIDTH).max(200.0));
                    let recap = RichText::new(&screen.recap)
                        .size(15.0)
                        .strong()
                        .color(STRONG);
                    ui.add(egui::Label::new(recap).wrap());
                });
            ui.label(RichText::new(&screen.recap_label).size(15.0).color(MUTED));
        });
    });
}

/// Spec #472 : ce que le tutoriel impose, en orange pour être vu.
fn locked_note(ui: &mut egui::Ui, text: &str) {
    let text = RichText::new(text)
        .size(18.0)
        .strong()
        .color(Color32::from_rgb(0xF0, 0x9A, 0x30));
    ui.add(egui::Label::new(text).wrap());
}

/// L'étape Options à gauche : le joueur fantôme ou les cases à plusieurs, puis les cités (spec #438).
fn options_list(ui: &mut egui::Ui, sheet: &OptionsSheet, clicked: &mut Option<Command>) {
    if let Some(none) = &sheet.none {
        ui.label(RichText::new(none).size(16.0).color(MUTED));
    }
    for option in several_options(sheet) {
        checked_option_box(ui, option, clicked);
    }
    if let Some(board) = &sheet.board {
        board_option(ui, board, clicked);
    }
    if let Some(dummy) = &sheet.dummy {
        dummy_option(ui, dummy, clicked);
    }
    if let Some(level) = &sheet.city_level {
        ui.add_space(20.0);
        city_level_option(ui, level, clicked);
    }
    if let Some(random) = &sheet.random_cities {
        checked_option_box(ui, random, clicked);
    }
    if let Some(megapolis) = &sheet.megapolis {
        megapolis_option(ui, megapolis, clicked);
    }
}

/// Spec #442 : la forme, les compteurs de tuiles et l'orientation au hasard.
fn board_option(ui: &mut egui::Ui, board: &crate::BoardOption, clicked: &mut Option<Command>) {
    ui.label(RichText::new(&board.shape_label).size(14.0).color(CAPTION));
    egui::ComboBox::from_id_salt("map_shape")
        .selected_text(&board.shape_name)
        .width(LIST_WIDTH - 32.0)
        .show_ui(ui, |ui| {
            for (name, selected, command) in &board.shapes {
                if ui.selectable_label(*selected, name).clicked() {
                    *clicked = Some(*command);
                }
            }
        });
    ui.add_space(12.0);
    ui.label(RichText::new(&board.tiles_label).size(14.0).color(CAPTION));
    for counter in &board.tiles {
        ui.add_space(4.0);
        stepper_row(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(90.0, STEP_BUTTON),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(90.0);
                    ui.label(
                        RichText::new(&counter.label)
                            .size(18.0)
                            .strong()
                            .color(STRONG),
                    );
                },
            );
            stepper(ui, &counter.value, &counter.lower, &counter.raise, clicked);
            if let Some(planned) = &counter.planned {
                ui.label(RichText::new(planned).size(15.0).color(MUTED));
            }
        });
    }
    checked_option_box(ui, &board.rotation, clicked);
}

/// Spec #442 : le schéma de la forme, la côte en bas : départ, tuiles de la mise en place,
/// emplacements libres.
fn shape_preview(ui: &mut egui::Ui, shape: arcanum_core::MapShape) {
    use arcanum_core::TilePosition;
    let (rect, _) = ui.allocate_exact_size(vec2(210.0, 190.0), Sense::hover());
    let first = shape.first_positions();
    let spots: Vec<(TilePosition, egui::Pos2)> = (-1..=5)
        .flat_map(|i| (-3..=5).map(move |j| (i, j)))
        .filter(|(i, j)| (0..=3).contains(&(i + j)) || (*i, *j) == (1, -1))
        .map(|(i, j)| TilePosition::from_lattice(i, j))
        .filter(|position| shape.allows(*position))
        .map(|position| {
            let center = position.center();
            let (q, r) = (center.q as f32, center.r as f32);
            (position, pos2(3f32.sqrt() * (q + r / 2.0), 1.5 * r))
        })
        .collect();
    // Chaque tuile par ses sept cases, droites comme sur le plateau de jeu.
    let side = 3f32.sqrt();
    let cells: Vec<Vec2> = std::iter::once(Vec2::ZERO)
        .chain((0..6).map(|k| Vec2::angled(std::f32::consts::TAU * k as f32 / 6.0) * side))
        .collect();
    let bounds = egui::Rect::from_points(&spots.iter().map(|(_, p)| *p).collect::<Vec<_>>())
        .expand2(vec2(1.5 * side, 2.5));
    let scale = (rect.width() / bounds.width()).min(rect.height() / bounds.height());
    for (position, point) in spots {
        let center = rect.center() + (point - bounds.center()) * scale;
        let fill = if position == TilePosition::ORIGIN {
            GOLD
        } else if first.contains(&position) {
            Color32::from_rgb(0x6F, 0x8F, 0x5A)
        } else {
            BOX_STROKE
        };
        let hexagon = |center: egui::Pos2, radius: f32| -> Vec<egui::Pos2> {
            (0..6)
                .map(|k| {
                    center + Vec2::angled(std::f32::consts::TAU * (k as f32 + 0.5) / 6.0) * radius
                })
                .collect()
        };
        // Le contour d'abord, puis les cases par-dessus : seul le bord de la tuile se voit.
        for (radius, color) in [(1.0, INACTIVE), (0.88, fill)] {
            for cell in &cells {
                // Resserrées vers le centre, pour que les cases d'une tuile se touchent.
                let offset = *cell * scale * if radius < 1.0 { 0.9 } else { 1.0 };
                ui.painter().add(egui::Shape::convex_polygon(
                    hexagon(center + offset, radius * scale),
                    color,
                    Stroke::NONE,
                ));
            }
        }
    }
}

/// Spec #502 : « [x] Mégapole [−] 9 [+] », le compteur seulement une fois la case cochée.
fn megapolis_option(ui: &mut egui::Ui, option: &MegapolisOption, clicked: &mut Option<Command>) {
    let Some(level) = &option.level else {
        checked_option_box(ui, &option.case, clicked);
        return;
    };
    ui.add_space(12.0);
    stepper_row(ui, |ui| {
        option_checkbox(ui, &option.case, clicked);
        stepper(ui, &level.value, &level.lower, &level.raise, clicked);
    });
}

/// Une ligne dont le libellé se centre sur la hauteur des boutons « − » et « + ».
fn stepper_row(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = STEP_BUTTON;
        ui.horizontal(content);
    });
}

/// « [−] +2 [+] », un bouton grisé à sa borne.
fn stepper(
    ui: &mut egui::Ui,
    value: &str,
    lower: &CityLevelButton,
    raise: &CityLevelButton,
    clicked: &mut Option<Command>,
) {
    ui.add_space(12.0);
    let mut button = |ui: &mut egui::Ui, sign: &str, button: &CityLevelButton| {
        let widget = egui::Button::new(RichText::new(sign).size(18.0).strong())
            .min_size(Vec2::splat(STEP_BUTTON));
        if ui.add_enabled(button.enabled, widget).clicked() {
            *clicked = Some(button.command);
        }
    };
    button(ui, "\u{2212}", lower);
    // Largeur fixe : « + » ne bouge pas sous la souris quand le nombre change.
    ui.add_sized(
        Vec2::splat(STEP_BUTTON),
        egui::Label::new(RichText::new(value).size(18.0).strong().color(STRONG)),
    );
    button(ui, "+", raise);
}

/// Spec #438 : « Niveau des cités [−] +2 [+] », et dessous les niveaux obtenus.
fn city_level_option(ui: &mut egui::Ui, option: &CityLevelOption, clicked: &mut Option<Command>) {
    stepper_row(ui, |ui| {
        ui.label(
            RichText::new(&option.label)
                .size(18.0)
                .strong()
                .color(STRONG),
        );
        stepper(ui, &option.change, &option.lower, &option.raise, clicked);
    });
    ui.label(RichText::new(&option.result).size(15.0).color(MUTED));
}

/// Spec 061 (C41) : la case du fantôme, puis la liste déroulante de son héros, grisée sans fantôme.
fn dummy_option(ui: &mut egui::Ui, dummy: &DummyOption, clicked: &mut Option<Command>) {
    let mut checked = dummy.checked;
    // Spec 064, Q3 : fantôme obligatoire, le texte à la place de la case.
    if let Some(required) = &dummy.required {
        ui.add(egui::Label::new(RichText::new(required).size(16.0).color(STRONG)).wrap());
    } else if ui
        .add_enabled(
            dummy.locked.is_none(),
            egui::Checkbox::new(
                &mut checked,
                RichText::new(&dummy.label)
                    .size(18.0)
                    .strong()
                    .color(STRONG),
            ),
        )
        .changed()
    {
        *clicked = Some(dummy.command);
    }
    // Spec #156, C4 : « Imposé par le tutoriel. »
    if let Some(locked) = &dummy.locked {
        locked_note(ui, locked);
    }
    ui.add_space(12.0);
    ui.add_enabled_ui(dummy.hero_enabled, |ui| {
        ui.label(RichText::new(&dummy.hero_label).size(14.0).color(CAPTION));
        egui::ComboBox::from_id_salt("dummy_hero")
            .selected_text(&dummy.hero_selected)
            .width(LIST_WIDTH - 32.0)
            .show_ui(ui, |ui| {
                for item in &dummy.heroes {
                    if ui.selectable_label(item.selected, &item.label).clicked() {
                        *clicked = Some(item.command);
                    }
                }
            });
    });
}

/// Spec #192 (C9) : les pastilles des joueurs, la sélectionnée en couleur d'accent.
fn player_chips(
    ui: &mut egui::Ui,
    chips: &[PlayerChip],
    catalog: &Catalog,
    clicked: &mut Option<Command>,
) {
    if chips.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for chip in chips {
            let accent = crate::hero_color(chip.hero);
            let text = RichText::new(&chip.label)
                .size(15.0)
                .strong()
                .color(if chip.selected { ON_GOLD } else { STRONG });
            let button = egui::Button::new(text)
                .corner_radius(CornerRadius::same(12))
                .fill(if chip.selected { GOLD } else { ROW_SELECTED })
                .stroke(Stroke::new(2.0, accent));
            let response = ui.add(button);
            if response.clicked() {
                *clicked = Some(chip.command);
            }
            if let Some(text) = hover_text(None, chip.shortcut.as_deref(), catalog) {
                response.on_hover_text(text);
            }
        }
    });
    ui.add_space(10.0);
}

/// Spec #156 : la case « Tutoriel » et son aide, sous la fiche de Première reconnaissance (C2).
fn tutorial_option(ui: &mut egui::Ui, option: &TutorialOption, clicked: &mut Option<Command>) {
    ui.add_space(20.0);
    ui.separator();
    ui.add_space(8.0);
    let mut checked = option.checked;
    if ui
        .checkbox(
            &mut checked,
            RichText::new(&option.label)
                .size(18.0)
                .strong()
                .color(STRONG),
        )
        .changed()
    {
        *clicked = Some(option.command);
    }
    ui.add(egui::Label::new(RichText::new(&option.help).size(15.0).color(BODY)).wrap());
}

/// Les cases d'une partie à plusieurs, de haut en bas : l'assaut coopératif (spec #274), les
/// interactions (spec #206).
fn several_options(sheet: &OptionsSheet) -> impl Iterator<Item = &CheckedOption> {
    [&sheet.cooperative_assault, &sheet.interactions]
        .into_iter()
        .filter_map(|option| option.as_deref())
}

/// Une de ces cases (son aide est à droite, comme celle du fantôme).
fn checked_option_box(ui: &mut egui::Ui, option: &CheckedOption, clicked: &mut Option<Command>) {
    ui.add_space(12.0);
    option_checkbox(ui, option, clicked);
}

fn option_checkbox(ui: &mut egui::Ui, option: &CheckedOption, clicked: &mut Option<Command>) {
    let mut checked = option.checked;
    if ui
        .add(egui::Checkbox::new(
            &mut checked,
            RichText::new(&option.label)
                .size(18.0)
                .strong()
                .color(STRONG),
        ))
        .changed()
    {
        *clicked = Some(option.command);
    }
}

/// L'étape Options à droite : l'aide de chaque option, dans l'ordre de la liste.
fn options_help(ui: &mut egui::Ui, sheet: &OptionsSheet) {
    if let Some(board) = &sheet.board {
        ui.horizontal_top(|ui| {
            shape_preview(ui, board.shape);
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&board.shape_name)
                        .size(24.0)
                        .strong()
                        .color(TITLE),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(RichText::new(&board.shape_help).size(16.0).color(BODY))
                        .wrap(),
                );
            });
        });
        ui.add_space(16.0);
    }
    let helps = several_options(sheet)
        .map(|option| (&option.label, &option.help))
        .chain(sheet.board.iter().flat_map(|board| {
            [
                (&board.tiles_label, &board.tiles_help),
                (&board.rotation.label, &board.rotation.help),
            ]
        }))
        .chain(sheet.dummy.iter().map(|dummy| (&dummy.label, &dummy.help)))
        .chain(
            sheet
                .city_level
                .iter()
                .map(|level| (&level.label, &level.help)),
        )
        .chain(
            sheet
                .random_cities
                .iter()
                .map(|random| (&random.label, &random.help)),
        )
        .chain(
            sheet
                .megapolis
                .iter()
                .map(|megapolis| (&megapolis.case.label, &megapolis.case.help)),
        );
    // Quatre aides et la graine tiennent en 1366 × 768 (spec #438).
    for (index, (label, help)) in helps.enumerate() {
        if index > 0 {
            ui.add_space(16.0);
        }
        ui.label(RichText::new(label).size(24.0).strong().color(TITLE));
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(help).size(17.0).color(BODY)).wrap());
    }
}

fn scenario_sheet(ui: &mut egui::Ui, sheet: &ScenarioSheet) {
    ui.label(RichText::new(&sheet.name).size(32.0).strong().color(TITLE));
    ui.add_space(6.0);
    ui.label(
        RichText::new(&sheet.flavor)
            .size(18.0)
            .italics()
            .color(FLAVOR),
    );
    ui.add_space(18.0);
    ui.columns(sheet.facts.len().max(1), |columns| {
        for (ui, fact) in columns.iter_mut().zip(&sheet.facts) {
            Frame::NONE
                .fill(BOX)
                .stroke(Stroke::new(1.0, BOX_STROKE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.label(
                            RichText::new(fact.label.to_uppercase())
                                .size(13.0)
                                .strong()
                                .color(CAPTION),
                        );
                        ui.label(RichText::new(&fact.value).size(17.0).color(STRONG));
                    });
                });
        }
    });
    ui.add_space(18.0);
    // Rubriques sur deux colonnes : Objectif et Fin de partie à gauche, Règles spéciales et
    // Décompte à droite, dans l'ordre de lecture ligne par ligne.
    for pair in sheet.sections.chunks(2) {
        ui.columns(2, |columns| {
            for (ui, section_data) in columns.iter_mut().zip(pair) {
                section(ui, section_data);
            }
        });
        ui.add_space(18.0);
    }
    if let Some(missing) = &sheet.missing {
        Frame::NONE
            .fill(MISSING_FILL)
            .stroke(Stroke::new(1.0, MISSING_STROKE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(missing).size(15.0).color(MISSING_TEXT));
            });
    }
}

/// Une rubrique : titre en or, puis ses puces.
fn section(ui: &mut egui::Ui, section: &SheetSection) {
    ui.label(
        RichText::new(&section.title)
            .size(17.0)
            .strong()
            .color(GOLD),
    );
    ui.add_space(4.0);
    for bullet in &section.bullets {
        ui.horizontal_top(|ui| {
            // Puce dessinée : aucun caractère nouveau dans la police.
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 20.0), Sense::hover());
            ui.painter()
                .circle_filled(pos2(rect.center().x, rect.min.y + 11.0), 2.5, BODY);
            ui.add(egui::Label::new(RichText::new(bullet).size(16.0).color(BODY)).wrap());
        });
    }
}

/// Un effet de carte propre : titre en petites capitales, puis le texte.
fn effect_block(ui: &mut egui::Ui, title: &str, text: &str, catalog: &Catalog) {
    ui.label(
        RichText::new(title.to_uppercase())
            .size(12.0)
            .strong()
            .color(CAPTION),
    );
    let text = effect_text(ui.style(), text, catalog);
    ui.add(egui::Label::new(text).wrap());
}

/// Le texte d'un effet de carte propre : mots de couleur colorés comme ailleurs (`rich_text`),
/// le reste à la taille et dans la couleur de la fiche (issue #151).
fn effect_text(style: &egui::Style, text: &str, catalog: &Catalog) -> egui::text::LayoutJob {
    styled_rich_text(style, text, catalog, 15.0, BODY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::ManaColor;

    fn empty_catalog() -> Catalog {
        Catalog::from_json_str(arcanum_i18n::Language("fr".into()), "{}").expect("catalogue vide")
    }

    // Issue #151 : la fiche du héros affichait « <black>noir</black> » au lieu du mot coloré.
    #[test]
    fn own_card_effect_hides_color_tags() {
        let job = effect_text(
            &egui::Style::default(),
            "S'il est <black>noir</black>, il donne un mana.",
            &empty_catalog(),
        );
        assert_eq!(job.text, "S'il est noir, il donne un mana.");
    }

    #[test]
    fn own_card_effect_colors_the_tagged_word_and_keeps_sheet_style() {
        let job = effect_text(
            &egui::Style::default(),
            "S'il est <black>noir</black>, il donne un mana.",
            &empty_catalog(),
        );
        let colors: Vec<(&str, Color32, f32)> = job
            .sections
            .iter()
            .map(|section| {
                (
                    &job.text[section.byte_range.start.0..section.byte_range.end.0],
                    section.format.color,
                    section.format.font_id.size,
                )
            })
            .collect();
        assert_eq!(
            colors,
            [
                ("S'il est ", BODY, 15.0),
                (
                    "noir",
                    super::super::widgets::mana_text_color(ManaColor::Black),
                    15.0
                ),
                (", il donne un mana.", BODY, 15.0),
            ]
        );
    }
}
