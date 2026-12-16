//! Cartes des fenêtres Offres et des choix de l'artefact et du sort (spec #32) : dessinées comme
//! une carte de la main, posées en rangées de cartes de même hauteur.

use eframe::egui::{self, Align, Layout, vec2};

use arcanum_core::ManaColor;
use arcanum_i18n::Catalog;

use super::Thumbnails;
use super::bottom_panel::{art_band, card_content_size, card_frame, mana_swatch, strong_separator};
use super::icons::marked_label;
use super::widgets::enabled_shortcut_button;
use crate::{CARD_GAP, Command, LevelCard, OfferCardView, cards_per_row, row_width};

/// Place gardée autour d'une fenêtre : elle ne dépasse jamais l'écran (L1, L2).
const SCREEN_MARGIN: f32 = 32.0;
/// Hauteur gardée hors des cartes : barre de titre, boutons du bas et marges (L2).
const WINDOW_CHROME: f32 = 110.0;

/// La largeur et la hauteur maximales d'une fenêtre de cartes, et celle de sa zone qui défile.
pub(super) fn window_limits(ctx: &egui::Context) -> (f32, f32) {
    let screen = ctx.content_rect();
    (
        (screen.width() - 2.0 * SCREEN_MARGIN).max(row_width(1)),
        (screen.height() - 2.0 * SCREEN_MARGIN - WINDOW_CHROME).max(100.0),
    )
}

/// Sous cette hauteur d'écran, les cartes des fenêtres perdent leur illustration.
const SHORT_SCREEN_HEIGHT: f32 = 850.0;

fn short_screen(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() < SHORT_SCREEN_HEIGHT
}

/// La largeur naturelle de cette offre, posée sur une rangée.
pub(super) fn natural_width(cards: &[OfferCardView]) -> f32 {
    row_width(cards.len())
}

/// Ces cartes en rangées dans la largeur `width` (C8), passage à la ligne au besoin (L1) ; les
/// cartes d'une rangée à la hauteur de la plus haute (L3), mesurée à l'image précédente sous `id`.
/// La première rangée de l'offre posée à côté (`peer`, Q1) compte aussi : actions avancées et
/// sorts forment une seule rangée.
pub(super) fn card_rows(
    ui: &mut egui::Ui,
    id: egui::Id,
    peer: Option<egui::Id>,
    cards: &[OfferCardView],
    width: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    rows(ui, id, peer, cards, offer_parts, width, thumbnails, catalog)
}

/// L'offre d'actions avancées de la fenêtre du niveau pair (spec #20) : comme `card_rows`, mais
/// « Prendre » peut être grisé, avec son infobulle (C3, C4).
pub(super) fn level_card_rows(
    ui: &mut egui::Ui,
    id: egui::Id,
    cards: &[LevelCard],
    width: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    rows(ui, id, None, cards, level_parts, width, thumbnails, catalog)
}

fn offer_parts(card: &OfferCardView) -> (&OfferCardView, Option<Take<'_>>) {
    (card, card.take.as_ref().map(Take::from))
}

fn level_parts(shown: &LevelCard) -> (&OfferCardView, Option<Take<'_>>) {
    let take = Take {
        label: &shown.take.label,
        shortcut: shown.take.shortcut.as_deref(),
        command: shown.take.command,
        tooltip: shown.take.tooltip.as_deref(),
    };
    (&shown.card, Some(take))
}

/// Une carte seule, sans bouton : l'infobulle d'un achat de carte (spec #20, C21 à C23, L4).
pub(super) fn lone_card(
    ui: &mut egui::Ui,
    card: &OfferCardView,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) {
    window_card(ui, card, None, 0.0, thumbnails, catalog);
}

/// Le bouton de choix d'une carte : actif avec sa commande, grisé sans elle.
struct Take<'a> {
    label: &'a str,
    shortcut: Option<&'a str>,
    command: Option<Command>,
    /// Dite au survol, bouton grisé compris (C3).
    tooltip: Option<&'a str>,
}

impl<'a> From<&'a crate::Button> for Take<'a> {
    fn from(button: &'a crate::Button) -> Self {
        Self {
            label: &button.label,
            shortcut: button.shortcut.as_deref(),
            command: Some(button.command),
            tooltip: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rows<'a, T>(
    ui: &mut egui::Ui,
    id: egui::Id,
    peer: Option<egui::Id>,
    cards: &'a [T],
    parts: impl Fn(&'a T) -> (&'a OfferCardView, Option<Take<'a>>),
    width: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    let per_row = cards_per_row(width);
    let ctx = ui.ctx().clone();
    let remembered = |id: egui::Id| ctx.data(|data| data.get_temp::<f32>(id));
    for (index, row) in cards.chunks(per_row).enumerate() {
        let id = id.with(index);
        let height = remembered(id).unwrap_or(0.0).max(
            peer.filter(|_| index == 0)
                .and_then(|peer| remembered(peer.with(0)))
                .unwrap_or(0.0),
        );
        let mut tallest: f32 = 0.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            for item in row {
                let (card, take) = parts(item);
                let (natural, command) = window_card(ui, card, take, height, thumbnails, catalog);
                tallest = tallest.max(natural);
                clicked = command.or(clicked);
            }
        });
        if remembered(id) != Some(tallest) {
            ctx.data_mut(|data| data.insert_temp(id, tallest));
            ctx.request_repaint();
        }
    }
    clicked
}

/// Une carte : en-tête (pastille, nom, marque, et à droite le bouton, L4), bande, texte de base,
/// séparation de la main et texte renforcé, boutons « Utiliser ». Rend la hauteur naturelle de son
/// contenu ; la carte est allongée jusqu'à `height`.
fn window_card(
    ui: &mut egui::Ui,
    card: &OfferCardView,
    take: Option<Take<'_>>,
    height: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> (f32, Option<Command>) {
    let mut clicked = None;
    let natural = card_frame()
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(card_content_size().x);
                ui.spacing_mut().item_spacing.y = 3.0;
                let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    if let Some(take) = &take {
                        let enabled = take.command.is_some();
                        let response = enabled_shortcut_button(
                            ui,
                            enabled,
                            take.label,
                            take.shortcut,
                            catalog,
                        );
                        let response = match take.tooltip {
                            Some(tooltip) => response
                                .on_hover_text(tooltip)
                                .on_disabled_hover_text(tooltip),
                            None => response,
                        };
                        if response.clicked() {
                            clicked = take.command;
                        }
                    }
                    // Spec 041 : « monastère », une action avancée de l'offre d'unités.
                    if let Some(mark) = &card.mark {
                        ui.small(mark);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if let Some(color) = card.color {
                            mana_swatch(ui, ManaColor::Basic(color));
                        }
                        // Tronqué, le nom entier s'affiche au survol (L4).
                        ui.add(
                            egui::Label::new(egui::RichText::new(&card.name).strong()).truncate(),
                        );
                    });
                });
                // Spec 077, C2 : la bande sous le nom, rien de réservé sans image (L3).
                // Écran bas (1366x768) : sans l'illustration, plus de cartes tiennent sans défiler.
                if !short_screen(ui.ctx())
                    && let Some(&texture) = thumbnails.get(&card.illustration)
                {
                    art_band(ui, texture);
                }
                match card.lines.as_slice() {
                    [basic, strong] if !card.strong_heading.is_empty() => {
                        marked_label(ui, basic, egui::RichText::new, catalog);
                        // Un sort a pour pastilles sa couleur puis le noir (spec #11, C7).
                        let spell = card.strong_colors.last() == Some(&ManaColor::Black);
                        strong_separator(ui, spell, &card.strong_heading, &card.strong_colors);
                        marked_label(ui, strong, super::icons::weak_text, catalog);
                    }
                    lines => {
                        for line in lines {
                            marked_label(ui, line, egui::RichText::new, catalog);
                        }
                    }
                }
                // Spec 057 : les capacités d'une unité de l'offre (Appel aux armes).
                for button in &card.uses {
                    if ui
                        .add(
                            egui::Button::new(super::widgets::rich_text(
                                ui.style(),
                                &button.label,
                                catalog,
                            ))
                            .wrap(),
                        )
                        .clicked()
                    {
                        clicked = Some(button.command);
                    }
                }
                let natural = ui.min_rect().height();
                // `set_min_height` compterait cette hauteur depuis le curseur, sous le contenu :
                // on allonge depuis le haut de la carte.
                let top = ui.min_rect().top();
                ui.expand_to_include_y(top + height - 2.0 * frame_padding());
                natural + 2.0 * frame_padding()
            })
            .inner
        })
        .inner;
    (natural, clicked)
}

/// Marge intérieure et bordure du cadre d'une carte, d'un côté.
fn frame_padding() -> f32 {
    (crate::CARD_WIDTH - card_content_size().x) / 2.0
}
