//! Panneau latéral : bandeaux, héros, zone de jeu et boutons.

use super::bottom_panel::bottom_hint;
use super::widgets::rich_text;
use super::widgets::shortcut_button;
use arcanum_i18n::Catalog;
use eframe::egui::{self, Color32, Rect, Sense, Vec2};

use super::board::standing_image_rect;
use super::widgets::card_color;
use super::windows::{
    altar_window, attendance_window, card_choice_window, crystal_window, level_choice_window,
    meditation_window, offers_window, reclaim_window, repetition_window, score_window,
    tactic_decision_window, tactic_window, token_window,
};
use super::{IterArcanumApp, Thumbnails, full_uv};
use crate::{
    AltarWindow, AttendanceWindow, CardChoiceWindow, CellMark, Command, CrystalChoice, DummyPile,
    DummySection, FameBar, GameScreen, HeroSide, ImageId, ImagePaint, LevelChoiceWindow,
    MeditationWindow, OffersWindow, PILE_CELL_WIDTH, PurchaseButton, ReclaimWindow,
    RepetitionWindow, ScoreWindow, TacticDecision, TacticWindow, TokenChoice, TurnOrderCard,
    TurnOrderSection, pile_cell_step,
};

/// Portrait du héros dans le panneau (spec 065).
const PORTRAIT_SIZE: f32 = 48.0;
/// Orange de l'annonce de la fin de la manche par le fantôme (spec 061, retour de Mathieu).
const ANNOUNCEMENT: Color32 = Color32::from_rgb(0xF0, 0x8C, 0x2A);
/// Barre de Gloire (spec #102) : fine, dorée ; blanc doré pour la Gloire déjà gagnée vers le
/// niveau d'après quand une ligne est franchie pendant le tour (Q1, teinte jugée à l'œil).
const FAME_BAR_HEIGHT: f32 = 10.0;
const FAME_BAR_TRACK: Color32 = Color32::from_rgb(0x3A, 0x33, 0x24);
const FAME_BAR_FILL: Color32 = Color32::from_rgb(0xD6, 0xAA, 0x3C);
const FAME_BAR_PENDING: Color32 = Color32::from_rgb(0xFF, 0xF1, 0xC4);
/// Portrait du fantôme et des autres joueurs, plus petit (spec 061).
const DUMMY_PORTRAIT_SIZE: f32 = 32.0;
/// Issue #468 : le ruban de l'ordre du tour et la pastille du numéro de tactique (rayon).
const RIBBON_HEIGHT: f32 = 28.0;
const RIBBON_BADGE: f32 = 9.0;
/// Texte des petits boutons des encarts.
const SMALL_BUTTON_TEXT: f32 = 11.0;
/// Spec #192, issue #468 : le liseré du joueur actif, 2 points à la couleur d'accent.
const TURN_ORDER_RING: f32 = 2.0;
const TURN_ORDER_ACCENT: Color32 = Color32::from_rgb(0xE0, 0xB6, 0x4A);

/// Hauteur des cases des barres du fantôme (spec #21).
const PILE_CELL_HEIGHT: f32 = 16.0;
/// Dos de carte des cases du deck du fantôme (spec #21, Q1 : brun).
const CARD_BACK: Color32 = Color32::from_rgb(0x6B, 0x4A, 0x2B);
/// Cadre des 3 cartes du dernier tour du fantôme, puis de celles en plus (spec #21, C2).
const LAST_TURN_RING: Color32 = Color32::WHITE;
const EXTRA_RING: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);

/// Spec #21 : le deck et la défausse du fantôme, deux barres alignées d'une case par carte ; les
/// cases se superposent quand elles ne tiennent pas (L1). Rend la commande de la défausse cliquée.
fn dummy_piles(
    ui: &mut egui::Ui,
    deck: &DummyPile,
    discard: &DummyPile,
    catalog: &Catalog,
) -> Option<Command> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let strong = ui.visuals().strong_text_color();
    let labels = [deck, discard].map(|pile| {
        ui.painter()
            .layout_no_wrap(pile.label.clone(), font.clone(), strong)
    });
    let label_width = labels
        .iter()
        .map(|galley| galley.size().x)
        .fold(0.0, f32::max)
        + ui.spacing().item_spacing.x;
    let row_height = PILE_CELL_HEIGHT.max(labels[0].size().y);
    let cells_width = ui.available_width() - label_width;
    let step = pile_cell_step(deck.cells.len() + discard.cells.len(), cells_width);
    let mut clicked = None;
    for (pile, galley) in [deck, discard].into_iter().zip(labels) {
        let sense = if pile.command.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), sense);
        let painter = ui.painter_at(rect.expand(2.0));
        painter.galley(
            egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            strong,
        );
        let left = rect.left() + label_width;
        let cell_rect = |index: usize| {
            egui::Rect::from_min_size(
                egui::pos2(
                    left + index as f32 * step,
                    rect.center().y - PILE_CELL_HEIGHT / 2.0,
                ),
                Vec2::new(PILE_CELL_WIDTH, PILE_CELL_HEIGHT),
            )
        };
        // La plus récente au-dessus, comme des cartes en éventail (L1).
        for (index, cell) in pile.cells.iter().enumerate() {
            let cell_rect = cell_rect(index);
            let fill = cell.color.map_or(CARD_BACK, card_color);
            painter.rect_filled(cell_rect, 2.0, fill);
            // Un liseré sombre sépare la case de son cadre : un cadre blanc reste visible
            // autour d'une carte blanche, un rouge autour d'une rouge.
            let edge = egui::Stroke::new(1.0, Color32::from_black_alpha(200));
            painter.rect_stroke(cell_rect, 2.0, edge, egui::StrokeKind::Inside);
            let ring = match cell.mark {
                CellMark::None => None,
                CellMark::Turn => Some(LAST_TURN_RING),
                CellMark::Extra => Some(EXTRA_RING),
            };
            if let Some(ring) = ring {
                painter.rect_stroke(
                    cell_rect,
                    2.0,
                    egui::Stroke::new(1.5, ring),
                    egui::StrokeKind::Outside,
                );
            }
        }
        // Infobulle de la case sous le pointeur : sa bande visible, ou toute la dernière (C6).
        let hovered = response.hover_pos().and_then(|pointer| {
            let index = ((pointer.x - left) / step).floor();
            (index >= 0.0)
                .then(|| (index as usize).min(pile.cells.len().saturating_sub(1)))
                .filter(|&index| cell_rect(index).contains(pointer))
        });
        let response = match hovered.and_then(|index| pile.cells.get(index)) {
            Some(cell) => response.on_hover_text(rich_text(ui.style(), &cell.tooltip, catalog)),
            None => response,
        };
        if pile.command.is_some() {
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                clicked = pile.command;
            }
        }
    }
    clicked
}

/// Spec #313 (C21) : la largeur de la fenêtre du tour précédent, celle d'une zone de jeu large.
const PREVIOUS_TURN_WIDTH: f32 = 420.0;

/// Une fenêtre du panneau latéral à afficher (issue #166).
enum GameWindow<'a> {
    Offers(&'a OffersWindow),
    /// Une fenêtre de choix de carte et son identifiant egui.
    CardChoice(&'a CardChoiceWindow, &'static str),
    LevelChoice(&'a LevelChoiceWindow),
    Altar(&'a AltarWindow),
    Attendance(&'a AttendanceWindow),
    Cooperative(&'a crate::ProposalWindow),
    Crystal(&'a CrystalChoice),
    Reclaim(&'a ReclaimWindow),
    Token(&'a TokenChoice),
    Repetition(&'a RepetitionWindow),
    Tactic(&'a TacticWindow),
    TacticDecision(&'a TacticDecision),
    Meditation(&'a MeditationWindow),
    Score(&'a ScoreWindow),
    PreviousTurn(&'a crate::PreviousTurnWindow),
    Rival(&'a crate::RivalWindow),
}

/// Les fenêtres du panneau latéral, dans l'ordre d'affichage (issue #166).
fn game_windows<'a>(
    screen: &'a GameScreen,
    offers: Option<&'a OffersWindow>,
    discard: Option<&'a CardChoiceWindow>,
    previous_turn: Option<&'a crate::PreviousTurnWindow>,
) -> [Option<GameWindow<'a>>; 22] {
    let card = |window: &'a Option<CardChoiceWindow>, id| {
        window
            .as_ref()
            .map(|window| GameWindow::CardChoice(window, id))
    };
    [
        // Spec 050 : la fenêtre Offres, ouverte d'office pendant le choix d'une action avancée.
        offers.map(GameWindow::Offers),
        // Spec 073, issue #153 : la défausse, une fenêtre de choix de carte sans « Valider ».
        discard.map(|window| GameWindow::CardChoice(window, "discard_window")),
        // Spec #313 (C21) : le tour précédent d'un autre joueur, une fenêtre de consultation.
        previous_turn.map(GameWindow::PreviousTurn),
        // Spec #194 (C36) : le choix de défense.
        screen.attendance.as_ref().map(GameWindow::Attendance),
        // Spec #197 (C32) : la proposition d'un assaut coopératif.
        screen
            .cooperative_proposal
            .as_ref()
            .map(GameWindow::Cooperative),
        // Spec #206 (C61, C62) : la réponse au sort d'un joueur contre les autres.
        screen.rival_window.as_ref().map(GameWindow::Rival),
        // Spec 045 : l'offrande à l'autel.
        screen.altar_window.as_ref().map(GameWindow::Altar),
        // Spec 044 : la couleur du cristal d'un dé or, avant l'artefact.
        screen.crystal_choice.as_ref().map(GameWindow::Crystal),
        // Spec 055 : les bannières à reprendre à la fin de la manche.
        screen.banner_reclaim.as_ref().map(GameWindow::Reclaim),
        // Spec 056 : le choix en attente de Rituel de sang renforcé.
        screen.blood_ritual.as_ref().map(GameWindow::Token),
        // Spec #6 : les répétitions de l'Effet maximum en cours.
        screen.repetition.as_ref().map(GameWindow::Repetition),
        // Spec 060 : le choix de la tactique, Préparation, Provisions et Longue Nuit.
        screen.tactic_choice.as_ref().map(GameWindow::Tactic),
        // Issue #114 : Préparation, une fenêtre de choix de carte comme les récompenses.
        card(&screen.preparation, "preparation_window"),
        screen
            .tactic_decision
            .as_ref()
            .map(GameWindow::TacticDecision),
        // Spec 057 : les cartes de Méditation qui attendent leur place.
        screen.meditation.as_ref().map(GameWindow::Meditation),
        // Spec 041 : le choix de l'artefact, à la fin du tour.
        card(&screen.artifact_choice, "card_choice_window"),
        // Spec 043 : le choix du sort, comme celui de l'artefact, qui passe avant.
        card(&screen.spell_choice, "spell_window").filter(|_| screen.artifact_choice.is_none()),
        // Spec #20 : les choix des récompenses et des effets « gagner », une à la fois.
        card(
            &screen.advanced_action_reward,
            "advanced_action_reward_window",
        ),
        card(&screen.unit_reward, "unit_reward_window"),
        card(&screen.gain_choice, "gain_choice_window"),
        // Spec #20 : le niveau pair, compétence et action avancée ensemble.
        screen.level_choice.as_ref().map(GameWindow::LevelChoice),
        // Spec 063 : la fenêtre de fin, centrée sur le plateau de jeu.
        screen.score_window.as_ref().map(GameWindow::Score),
    ]
}

impl IterArcanumApp {
    /// Le milieu du panneau de droite (spec 073) : bandeaux, joueur, zone de jeu et ce
    /// tour ; la section Ici est remplacée par les boutons du plateau (spec 075).
    fn right_panel_body(&mut self, ui: &mut egui::Ui, screen: &GameScreen) -> Option<Command> {
        let mut clicked = None;
        let button = |app: &Self, ui: &mut egui::Ui, button: &crate::Button| {
            shortcut_button(ui, &button.label, button.shortcut.as_deref(), &app.catalog)
                .clicked()
                .then_some(button.command)
        };
        if let Some(message) = &screen.message {
            ui.strong(message);
        }
        if let Some(reopen) = &screen.reopen_score {
            clicked = button(self, ui, reopen).or(clicked);
        }
        // Issue #468 : le ruban de l'ordre du tour, puis un encart par joueur, à place fixe.
        clicked = self.player_cards(ui, screen).or(clicked);
        // Spec #197 (C38) : l'assaut coopératif en cours, sous les encarts.
        if let Some(panel) = &screen.cooperative_panel {
            ui.add_space(4.0);
            ui.strong(&panel.title);
            for line in &panel.lines {
                ui.label(line);
            }
        }
        self.rival_notes(ui, screen);
        // Zone de jeu : jetons, cartes jouées (C26, C27).
        ui.separator();
        ui.heading(&screen.play_area_title);
        if let Some(tokens) = &screen.tokens {
            self.token_line(ui, tokens);
        }
        self.played_cards(ui, screen);
        if let Some(empty) = &screen.play_area_empty {
            ui.weak(empty);
        }
        // Spec 052, C4 : les effets en cours, sous les cartes jouées.
        if let Some(list) = &screen.modifiers {
            ui.strong(&list.title);
            for line in &list.lines {
                self.marked_label(ui, line, egui::RichText::new);
            }
        }
        // Ce tour : les faits, puis les récompenses en attente (C28, C29).
        ui.strong(&screen.this_turn_title);
        // Issue #106 : les couleurs de mana nommées (cristal gagné, dés lancés) en couleur.
        for line in &screen.turn_facts {
            ui.add(egui::Label::new(rich_text(ui.style(), line, &self.catalog)).wrap());
        }
        for line in [
            &screen.reward_pending,
            &screen.spell_reward_pending,
            &screen.ruin_reward_pending,
            &screen.reward_die,
            &screen.crystal_reward_pending,
            &screen.glade_token,
            &screen.revealed_ruins,
            &screen.withdrawal,
        ]
        .into_iter()
        .flatten()
        {
            ui.add(egui::Label::new(rich_text(ui.style(), line, &self.catalog)).wrap());
        }
        if let Some(nothing) = &screen.nothing_this_turn {
            ui.weak(nothing);
        }
        clicked
    }

    /// Spec #206 (C61 à C63) : ce que les autres vous ont fait depuis votre dernier tour, la victime
    /// attendue et les mains montrées à tous.
    fn rival_notes(&self, ui: &mut egui::Ui, screen: &GameScreen) {
        let wrapped = |ui: &mut egui::Ui, line: &str| {
            ui.add(egui::Label::new(rich_text(ui.style(), line, &self.catalog)).wrap());
        };
        if let Some(note) = &screen.suffered {
            ui.add_space(4.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(&note.title);
                for line in &note.lines {
                    wrapped(ui, line);
                }
            });
        }
        for line in screen.rival_waiting.iter().chain(&screen.shown_hands) {
            wrapped(ui, line);
        }
    }

    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui, screen: &GameScreen) {
        let Some(game) = self.client.game() else {
            return;
        };
        let offers = game.offers_window(&self.catalog);
        let discard = game.discard_window(&self.catalog);
        let previous_turn = game.previous_turn_window(&self.catalog);
        let mut clicked = None;
        // Spec 073 : les boutons du bas restent visibles, le milieu défile.
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for button in &screen.bottom_buttons {
                    // Spec #27, C21 : un bouton et son infobulle, sans repère d'icône.
                    let hint = crate::plain_text(
                        &bottom_hint(
                            button.tooltip.as_deref(),
                            button.shortcut.as_deref(),
                            &self.catalog,
                        ),
                        &self.catalog,
                    );
                    let label = rich_text(ui.style(), &button.label, &self.catalog);
                    // Spec #252 (C39), issue #258 : le fond du bouton principal, comme le combat.
                    let widget = if button.primary {
                        super::widgets::primary_button(egui::RichText::new(&button.label))
                    } else {
                        egui::Button::new(label)
                    };
                    let response = ui
                        .add_enabled(button.command.is_some(), widget)
                        .on_hover_text(&hint)
                        .on_disabled_hover_text(&hint);
                    super::tutorial::mark_command(ui, button.command, response.rect);
                    if response.clicked() {
                        clicked = button.command;
                    }
                }
            });
            ui.separator();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    clicked = self.right_panel_body(ui, screen).or(clicked);
                });
            });
        });
        // Issue #166 : les fenêtres, dans l'ordre d'affichage ; la dernière cliquée l'emporte.
        for window in game_windows(
            screen,
            offers.as_ref(),
            discard.as_ref(),
            previous_turn.as_ref(),
        )
        .into_iter()
        .flatten()
        {
            // Le panneau du bas commence sous celui-ci.
            let panel_top = ui.max_rect().bottom();
            if let Some(command) = self.show_window(ui.ctx(), window, panel_top) {
                clicked = Some(command);
            }
        }
        if let Some(command) = clicked {
            self.client.command(command);
            ui.ctx().request_repaint();
        }
    }

    /// Affiche une fenêtre du panneau latéral et rend la commande cliquée (issue #166).
    /// `panel_top` : le haut du panneau du bas.
    fn show_window(
        &mut self,
        ctx: &egui::Context,
        window: GameWindow,
        panel_top: f32,
    ) -> Option<Command> {
        let catalog = &self.catalog;
        match window {
            GameWindow::Offers(window) => {
                let illustrations = window.columns.iter().flat_map(|column| &column.cards);
                let thumbnails = self.thumbnails(ctx, illustrations.map(|card| card.illustration));
                offers_window(ctx, window, &thumbnails, &self.catalog)
            }
            GameWindow::CardChoice(window, id) => {
                let thumbnails = self.choice_thumbnails(ctx, window);
                card_choice_window(ctx, window, id, panel_top, &thumbnails, &self.catalog)
            }
            GameWindow::LevelChoice(window) => {
                let illustrations = window.advanced_actions.iter();
                let thumbnails =
                    self.thumbnails(ctx, illustrations.map(|shown| shown.card.illustration));
                level_choice_window(ctx, window, &thumbnails, &self.catalog)
            }
            GameWindow::Altar(window) => altar_window(ctx, window, catalog),
            GameWindow::Attendance(window) => attendance_window(ctx, window, catalog),
            GameWindow::Cooperative(window) => {
                super::windows::cooperative_window(ctx, window, catalog)
            }
            GameWindow::Crystal(window) => crystal_window(ctx, window, catalog),
            GameWindow::Reclaim(window) => reclaim_window(ctx, window),
            GameWindow::Token(window) => token_window(ctx, window, catalog),
            GameWindow::Repetition(window) => repetition_window(ctx, window, catalog),
            GameWindow::Tactic(window) => tactic_window(ctx, window, catalog),
            GameWindow::TacticDecision(window) => tactic_decision_window(ctx, window),
            GameWindow::Meditation(window) => meditation_window(ctx, window, catalog),
            GameWindow::Score(window) => score_window(ctx, window, catalog),
            GameWindow::Rival(window) => {
                let hands = window.hands.iter().flat_map(|hand| &hand.cards);
                let cards = window.cards.iter().chain(hands);
                let thumbnails = self.thumbnails(ctx, cards.map(|card| card.illustration));
                super::windows::rival_window(ctx, window, &thumbnails, &self.catalog)
            }
            GameWindow::PreviousTurn(window) => self.previous_turn_window(ctx, window),
        }
    }

    /// Spec #313 (C21) : « Tour précédent de Ordinateur 2 » : ses cartes jouées en miniatures,
    /// comme la zone de jeu, puis ses faits ; « Fermer » (Échap).
    fn previous_turn_window(
        &mut self,
        ctx: &egui::Context,
        window: &crate::PreviousTurnWindow,
    ) -> Option<Command> {
        let (max_width, max_height) = super::window_cards::window_limits(ctx);
        egui::Window::new(&window.title)
            .id(egui::Id::unique("previous_turn_window"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .max_width(max_width.min(PREVIOUS_TURN_WIDTH))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .show(ui, |ui| {
                        self.played_lines(ui, &window.play_area);
                        if let Some(empty) = &window.play_area_empty {
                            ui.weak(empty);
                        }
                        ui.separator();
                        for line in &window.turn_facts {
                            ui.add(
                                egui::Label::new(rich_text(ui.style(), line, &self.catalog)).wrap(),
                            );
                        }
                        if let Some(nothing) = &window.nothing_this_turn {
                            ui.weak(nothing);
                        }
                        ui.add_space(6.0);
                        let close = &window.close;
                        shortcut_button(ui, &close.label, close.shortcut.as_deref(), &self.catalog)
                            .clicked()
                            .then_some(close.command)
                    })
                    .inner
            })
            .and_then(|response| response.inner)
            .flatten()
    }

    /// Les vignettes d'une fenêtre de choix de l'artefact ou du sort (spec 072, C6).
    fn choice_thumbnails(&mut self, ctx: &egui::Context, window: &CardChoiceWindow) -> Thumbnails {
        self.thumbnails(
            ctx,
            window.cards.iter().map(|shown| shown.card.illustration),
        )
    }

    /// Issue #468 : le ruban, l'encart du joueur de l'écran, celui du fantôme, puis les autres
    /// joueurs dans l'ordre des sièges ; celui de l'ordinateur qui joue se déplie à sa place.
    fn player_cards(&mut self, ui: &mut egui::Ui, screen: &GameScreen) -> Option<Command> {
        let mut clicked = None;
        let shown = HeroSide::of(screen);
        let section = screen.turn_order.as_ref();
        if let Some(section) = section {
            ribbon(ui, section);
            // Spec #194 : le tour passé d'un joueur, puis l'annonce de fin de manche.
            for line in section.skipped.iter().chain(&section.announced) {
                announcement(ui, line);
            }
        }
        let own = section.and_then(|section| section.cards.iter().find(|card| card.own));
        // Sans ruban (solo sans fantôme), le joueur est toujours l'actif.
        let active = own.is_none_or(|card| card.current);
        let side = screen.own_side.as_ref().unwrap_or(&shown);
        let rect = card_frame(ui, active, |ui| {
            clicked = self
                .hero_card(ui, side, own, screen.own_side.is_none())
                .or(clicked);
            if let Some(line) = &screen.fame_pending {
                ui.add(egui::Label::new(line).wrap());
            }
        });
        super::tutorial::mark(ui, crate::TutorialTarget::HeroCard, rect);
        // Spec 061, C37 : le joueur fantôme, sous le joueur.
        if let Some(dummy) = &screen.dummy {
            let rect = card_frame(ui, false, |ui| {
                clicked = self.dummy_section(ui, dummy).or(clicked);
            });
            super::tutorial::mark(ui, crate::TutorialTarget::DummyCard, rect);
        }
        for card in section.map(TurnOrderSection::others).unwrap_or_default() {
            let playing = screen.own_side.is_some() && card.player == Some(screen.shown_player);
            card_frame(ui, card.current, |ui| {
                clicked = if playing {
                    self.hero_card(ui, &shown, Some(card), true)
                } else {
                    self.other_card(ui, card)
                }
                .or(clicked);
            });
        }
        clicked
    }

    /// L'encart complet d'un joueur (issue #468) : figurine, nom, niveau, Gloire et sa barre,
    /// tactique ; armure, points et réputation ; cristaux, deck et défausse. `target` : c'est
    /// lui que montre l'écran, où volent les gains de l'ordinateur (spec #200, C18).
    fn hero_card(
        &mut self,
        ui: &mut egui::Ui,
        side: &HeroSide,
        card: Option<&TurnOrderCard>,
        target: bool,
    ) -> Option<Command> {
        let mut clicked = None;
        ui.horizontal(|ui| {
            if let Some(portrait) = &side.portrait {
                self.figure(ui, portrait.image, portrait.fallback, PORTRAIT_SIZE);
            }
            ui.vertical(|ui| {
                spread(ui, |ui| {
                    self.icon_value(ui, &side.fame, true);
                    ui.label(&side.level);
                    if let Some(portrait) = &side.portrait {
                        name_label(ui, &portrait.name, card);
                    }
                });
                let top = ui.cursor().min;
                fame_bar(ui, &side.fame_bar);
                let end = egui::pos2(ui.max_rect().right(), ui.cursor().min.y);
                super::tutorial::mark(
                    ui,
                    crate::TutorialTarget::FameBar,
                    Rect::from_min_max(top - egui::vec2(0.0, 20.0), end),
                );
                clicked = self.tactic_row(ui, side, card);
            });
        });
        if let Some(tactic) = &side.tactic {
            for note in &tactic.notes {
                ui.add(egui::Label::new(rich_text(ui.style(), note, &self.catalog)).wrap());
            }
            for button in &tactic.buttons {
                if shortcut_button(ui, &button.label, button.shortcut.as_deref(), &self.catalog)
                    .clicked()
                {
                    clicked = Some(button.command);
                }
            }
        }
        self.points_line(ui, side);
        // Spec 062, C40 : le bonus des Boucliers d'une cité ; spec 058, C18 : l'Influence
        // d'interaction de Fortune clinquante.
        for line in side.city_shields.iter().chain(&side.interaction_influence) {
            ui.label(line);
        }
        let row = ui.horizontal(|ui| {
            ui.scope(|ui| {
                // Serrés, pour tenir sur la ligne avec le deck et la défausse à deux chiffres.
                ui.spacing_mut().item_spacing.x = 1.0;
                self.inventory_groups(ui, &side.inventory);
                super::tutorial::mark(ui, crate::TutorialTarget::Crystals, ui.min_rect());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let discard = &side.discard;
                let mut response = ui.add_enabled(
                    discard.command.is_some(),
                    egui::Button::new(egui::RichText::new(&discard.label).size(SMALL_BUTTON_TEXT)),
                );
                if discard.shortcut.is_some() {
                    let hint = bottom_hint(None, discard.shortcut.as_deref(), &self.catalog);
                    response = response.on_hover_text(&hint).on_disabled_hover_text(&hint);
                }
                if response.clicked() {
                    clicked = discard.command;
                }
                let deck = ui.label(&side.deck).rect;
                super::tutorial::mark(ui, crate::TutorialTarget::Deck, deck);
                deck
            })
            .inner
        });
        if target {
            self.ai_targets.inventory = Some(row.response.rect);
            self.ai_targets.deck = Some(row.inner);
        }
        if let Some(set_aside) = &side.set_aside {
            ui.add(egui::Label::new(set_aside).wrap());
        }
        if let Some(card) = card {
            card_notes(ui, card);
        }
        clicked
    }

    /// La tactique d'un encart complet, son texte en infobulle ; pour l'ordinateur qui joue, celle
    /// de sa case du ruban et son bouton « Tour préc. ».
    fn tactic_row(
        &mut self,
        ui: &mut egui::Ui,
        side: &HeroSide,
        card: Option<&TurnOrderCard>,
    ) -> Option<Command> {
        if let Some(tactic) = &side.tactic {
            ui.horizontal_wrapped(|ui| {
                ui.label(&tactic.name).on_hover_text(rich_text(
                    ui.style(),
                    &tactic.text,
                    &self.catalog,
                ));
                for state in tactic.stored.iter().chain(&tactic.flipped) {
                    ui.weak(state);
                }
            });
            return None;
        }
        let card = card.filter(|card| !card.own)?;
        spread(ui, |ui| {
            let clicked = card
                .previous_turn
                .as_ref()
                .and_then(|button| small_button(ui, button));
            if let Some(tactic) = &card.tactic_name {
                left(ui, |ui| ui.add(egui::Label::new(tactic).truncate()));
            }
            clicked
        })
    }

    /// L'encart court d'un autre joueur (spec #192, C12 ; issue #468), sur deux lignes.
    fn other_card(&mut self, ui: &mut egui::Ui, card: &TurnOrderCard) -> Option<Command> {
        let mut clicked = None;
        ui.horizontal(|ui| {
            self.figure(
                ui,
                card.portrait.image,
                card.portrait.fallback,
                DUMMY_PORTRAIT_SIZE,
            );
            ui.vertical(|ui| {
                spread(ui, |ui| {
                    if let Some(reputation) = &card.reputation {
                        ui.label(reputation);
                    }
                    if let Some(fame) = &card.fame {
                        ui.add_space(4.0);
                        self.icon_value(ui, fame, false);
                        ui.add_space(4.0);
                    }
                    if let Some(level) = &card.level {
                        ui.label(level);
                    }
                    name_label(ui, &card.title, Some(card));
                });
                // Spec #313 (C18) : « Défausse » et « Tour préc. ».
                spread(ui, |ui| {
                    for button in card.previous_turn.iter().chain(&card.discard) {
                        clicked = small_button(ui, button).or(clicked);
                    }
                    if let Some(cards) = &card.cards {
                        left(ui, |ui| ui.label(cards));
                    }
                });
            });
        });
        card_notes(ui, card);
        clicked
    }

    /// L'encart du joueur fantôme (spec 061, C37) : petit portrait, nom, tactique et cristaux,
    /// puis son tempo.
    fn dummy_section(&mut self, ui: &mut egui::Ui, dummy: &DummySection) -> Option<Command> {
        ui.horizontal(|ui| {
            self.figure(
                ui,
                dummy.portrait.image,
                dummy.portrait.fallback,
                DUMMY_PORTRAIT_SIZE,
            );
            ui.vertical(|ui| {
                spread(ui, |ui| {
                    self.dummy_crystals(ui, &dummy.crystals);
                    name_label(ui, &dummy.title, None);
                });
                spread(ui, |ui| {
                    if let Some(tactic) = &dummy.tactic {
                        let rect = left(ui, |ui| ui.add(egui::Label::new(tactic).truncate())).rect;
                        super::tutorial::mark(ui, crate::TutorialTarget::DummyTactic, rect);
                    }
                });
            });
        });
        let start = ui.cursor().min;
        let clicked = dummy_piles(ui, &dummy.deck, &dummy.discard, &self.catalog);
        let end = egui::pos2(ui.max_rect().right(), ui.cursor().min.y);
        super::tutorial::mark(
            ui,
            crate::TutorialTarget::DummyPiles,
            Rect::from_min_max(start, end),
        );
        if let Some(announced) = &dummy.announced {
            announcement(ui, announced);
        }
        clicked
    }

    /// Une figurine debout dans un carré de `size` points, ou un disque de sa couleur (spec 075).
    pub(super) fn figure(
        &mut self,
        ui: &mut egui::Ui,
        image: ImageId,
        fallback: Color32,
        size: f32,
    ) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let pixels_per_point = ui.ctx().pixels_per_point();
        match self.paint_of(ui, image, fallback, rect, pixels_per_point) {
            ImagePaint::Texture(texture) => {
                let size = ui
                    .ctx()
                    .tex_manager()
                    .read()
                    .meta(texture)
                    .map(|meta| meta.resolution);
                let figure = standing_image_rect(rect, size);
                ui.painter()
                    .image(texture, figure, full_uv(), Color32::WHITE);
            }
            ImagePaint::Fallback(color) | ImagePaint::Pending(color) => {
                ui.painter()
                    .circle_filled(rect.center(), rect.width() / 2.0, color);
            }
        }
    }
}

/// Un encart du panneau : liseré doré autour du joueur actif, gris fin sinon, sans changer sa
/// taille (issue #468).
fn card_frame(ui: &mut egui::Ui, active: bool, add: impl FnOnce(&mut egui::Ui)) -> Rect {
    let response = egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response;
    outline(ui, response.rect, active);
    response.rect
}

fn outline(ui: &egui::Ui, rect: Rect, active: bool) {
    let stroke = if active {
        egui::Stroke::new(TURN_ORDER_RING, TURN_ORDER_ACCENT)
    } else {
        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
    };
    ui.painter()
        .rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
}

/// Une ligne remplie depuis la droite ; `left` y pose ensuite ce qui part de la gauche.
fn spread<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
            .inner
    })
    .inner
}

fn left<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), add)
        .inner
}

/// Le nom d'un encart, tronqué s'il est long ; « Ordinateur, niveau Normal » en infobulle (spec
/// #200, C25).
fn name_label(ui: &mut egui::Ui, name: &str, card: Option<&TurnOrderCard>) {
    let response = left(ui, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate())
    });
    if let Some(seat) = card.and_then(|card| card.seat.as_ref()) {
        response.on_hover_text(seat);
    }
}

fn small_button(ui: &mut egui::Ui, button: &PurchaseButton) -> Option<Command> {
    let widget = egui::Button::new(egui::RichText::new(&button.label).size(SMALL_BUTTON_TEXT));
    let mut response = ui.add_enabled(button.command.is_some(), widget);
    if let Some(tooltip) = &button.tooltip {
        response = response
            .on_hover_text(tooltip)
            .on_disabled_hover_text(tooltip);
    }
    button.command.filter(|_| response.clicked())
}

fn announcement(ui: &mut egui::Ui, line: &str) {
    ui.add(egui::Label::new(egui::RichText::new(line).strong().color(ANNOUNCEMENT)).wrap());
}

/// « Dernier tour joué » et le jeton retourné (spec #192, C12 ; spec #194, C42).
fn card_notes(ui: &mut egui::Ui, card: &TurnOrderCard) {
    for note in card
        .eliminated
        .iter()
        .chain(&card.last_turn_played)
        .chain(&card.flipped)
    {
        ui.add(egui::Label::new(egui::RichText::new(note).color(ANNOUNCEMENT)).wrap());
    }
}

/// Issue #468 : le ruban de l'ordre du tour, une case par joueur : le numéro de sa tactique et son
/// nom court ; son nom complet et sa tactique en infobulle.
fn ribbon(ui: &mut egui::Ui, section: &TurnOrderSection) {
    let gap = 4.0;
    let cards = section.ribbon();
    let count = cards.len().max(1) as f32;
    let (row, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), RIBBON_HEIGHT),
        Sense::hover(),
    );
    let width = (row.width() - gap * (count - 1.0)) / count;
    let font = egui::TextStyle::Body.resolve(ui.style());
    for (index, card) in cards.into_iter().enumerate() {
        let left = row.left() + index as f32 * (width + gap);
        let rect =
            Rect::from_min_size(egui::pos2(left, row.top()), Vec2::new(width, RIBBON_HEIGHT));
        outline(ui, rect, card.current);
        let color = if card.current {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let badge = card
            .number
            .as_ref()
            .map_or(0.0, |_| 2.0 * RIBBON_BADGE + 3.0);
        let galley = egui::WidgetText::from(egui::RichText::new(&card.chip).color(color))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                width - badge - 6.0,
                font.clone(),
            );
        let start = rect.center().x - (badge + galley.size().x) / 2.0;
        if let Some(number) = &card.number {
            let center = egui::pos2(start + RIBBON_BADGE, rect.center().y);
            let (fill, ink) = if card.current {
                (TURN_ORDER_ACCENT, Color32::BLACK)
            } else {
                (ui.visuals().widgets.inactive.bg_fill, Color32::WHITE)
            };
            ui.painter().circle_filled(center, RIBBON_BADGE, fill);
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                number,
                font.clone(),
                ink,
            );
        }
        let text = egui::pos2(start + badge, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text, galley, color);
        ui.interact(rect, ui.scope_id().with(("ribbon", index)), Sense::hover())
            .on_hover_ui(|ui| {
                ui.weak(&section.title);
                ui.strong(&card.title);
                if let Some(tactic) = &card.tactic {
                    ui.label(tactic);
                }
            });
    }
}

/// La barre de Gloire, la table des niveaux en infobulle (spec #102).
fn fame_bar(ui: &mut egui::Ui, bar: &FameBar) {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, FAME_BAR_HEIGHT), Sense::hover());
    let painter = ui.painter();
    let radius = FAME_BAR_HEIGHT / 2.0;
    painter.rect_filled(rect, radius, FAME_BAR_TRACK);
    let filled = |fraction: f32| {
        egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height()))
    };
    if bar.pending {
        // Le niveau de la fin du tour est acquis : barre pleine, puis le chemin vers le suivant.
        painter.rect_filled(rect, radius, FAME_BAR_FILL);
        if bar.fraction() > 0.0 {
            painter.rect_filled(filled(bar.fraction()), radius, FAME_BAR_PENDING);
        }
    } else if bar.fraction() > 0.0 {
        painter.rect_filled(filled(bar.fraction()), radius, FAME_BAR_FILL);
    }
    response.on_hover_ui(|ui| {
        ui.strong(&bar.title);
        for row in &bar.table {
            if row.current {
                ui.strong(format!("{} {}", row.text, bar.current_note));
            } else {
                ui.label(&row.text);
            }
        }
    });
}
