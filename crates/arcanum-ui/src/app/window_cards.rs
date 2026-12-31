//! Cartes des fenêtres Offres et des choix de l'artefact et du sort (spec #32) : dessinées comme
//! une carte de la main, posées en rangées de cartes de même hauteur.

use eframe::egui::{self, Align, Layout, vec2};

use arcanum_core::{DeedCard, ManaColor};
use arcanum_i18n::Catalog;

use super::Thumbnails;
use super::bottom_panel::{art_band, card_content_size, card_frame, card_name, strong_separator};
use super::icons::{CardIcons, marked_label};
use super::unit_card::{unit_body, unit_name, value_in_card};
use super::widgets::shortcut_button;
use crate::{Button, CARD_GAP, ChoiceCard, Command, OfferCardView, cards_per_row, row_width};

/// Place gardée autour d'une fenêtre : elle ne dépasse jamais l'écran (L1, L2).
const SCREEN_MARGIN: f32 = 32.0;
/// Hauteur gardée hors des cartes : barre de titre, boutons du bas et marges (L2).
const WINDOW_CHROME: f32 = 110.0;
/// Une carte refusée, quand une autre peut se prendre (spec #369, C16).
const REFUSED_OPACITY: f32 = 0.45;

/// La largeur et la hauteur maximales d'une fenêtre de cartes, et celle de sa zone qui défile.
pub(super) fn window_limits(ctx: &egui::Context) -> (f32, f32) {
    let screen = ctx.content_rect();
    (
        (screen.width() - 2.0 * SCREEN_MARGIN).max(row_width(1)),
        (screen.height() - 2.0 * SCREEN_MARGIN - WINDOW_CHROME).max(100.0),
    )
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
    rows(ui, id, peer, cards, width, |ui, card, height| {
        window_card(ui, card, card.take.as_ref(), height, thumbnails, catalog)
    })
}

/// Les cartes d'une fenêtre de choix (spec #369) : comme `card_rows`, mais la carte entière se
/// clique et s'encadre. Une carte refusée se grise quand une autre peut se prendre, et dit
/// pourquoi au survol ; sinon elle reste lisible.
pub(super) fn choice_card_rows(
    ui: &mut egui::Ui,
    id: egui::Id,
    cards: &[ChoiceCard],
    width: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> Option<Command> {
    let choosable = cards.iter().any(|shown| shown.select.is_some());
    rows(ui, id, None, cards, width, |ui, shown, height| {
        choice_card(ui, shown, choosable, height, thumbnails, catalog)
    })
}

/// Une carte à encadrer ; rend sa hauteur naturelle et la commande cliquée.
fn choice_card(
    ui: &mut egui::Ui,
    shown: &ChoiceCard,
    choosable: bool,
    height: f32,
    thumbnails: &Thumbnails,
    catalog: &Catalog,
) -> (f32, Option<Command>) {
    let drawn = ui.scope(|ui| {
        if choosable {
            // La carte entière se clique : pas de curseur de sélection de texte dessus.
            ui.style_mut().interaction.selectable_labels = false;
            if shown.select.is_none() {
                ui.set_opacity(REFUSED_OPACITY);
            }
        }
        window_card(ui, &shown.card, None, height, thumbnails, catalog).0
    });
    let natural = drawn.inner;
    let rect = drawn.response.rect;
    if shown.selected {
        ui.painter().rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(3.0, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Inside,
        );
    }
    let id = drawn.response.id.with("choice");
    if let Some(select) = shown.select {
        let response = ui
            .interact(rect, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        return (natural, response.clicked().then_some(select));
    }
    if let Some(tooltip) = &shown.tooltip {
        ui.interact(rect, id, egui::Sense::hover())
            .on_hover_text(tooltip);
    }
    (natural, None)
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

/// Des éléments en rangées ; `draw` en dessine un à la hauteur de sa rangée, et rend sa hauteur
/// naturelle et la commande cliquée.
fn rows<T>(
    ui: &mut egui::Ui,
    id: egui::Id,
    peer: Option<egui::Id>,
    cards: &[T],
    width: f32,
    draw: impl Fn(&mut egui::Ui, &T, f32) -> (f32, Option<Command>),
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
                let (natural, command) = draw(ui, item, height);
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

/// Une carte : en-tête (nom dans sa couleur, marque, et à droite le bouton, L4), bande, texte de base,
/// séparation de la main et texte renforcé, boutons « Utiliser ». Rend la hauteur naturelle de son
/// contenu ; la carte est allongée jusqu'à `height`.
fn window_card(
    ui: &mut egui::Ui,
    card: &OfferCardView,
    take: Option<&Button>,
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
                    if let Some(take) = take
                        && shortcut_button(ui, &take.label, take.shortcut.as_deref(), catalog)
                            .clicked()
                    {
                        clicked = Some(take.command);
                    }
                    if let Some(unit) = &card.unit {
                        value_in_card(ui, &CardIcons::read(ui.ctx()), &unit.cost);
                    }
                    // Spec 041 : « monastère », une action avancée de l'offre d'unités.
                    if let Some(mark) = &card.mark {
                        ui.small(mark);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        // Tronqué, le nom entier s'affiche au survol (L4).
                        match &card.unit {
                            Some(unit) => {
                                ui.scope(|ui| {
                                    let level =
                                        ui.spacing().item_spacing.x + 2.5 * ui.spacing().icon_width;
                                    ui.set_max_width((ui.available_width() - level).max(0.0));
                                    let name = unit_name(ui, &card.name, unit.elite);
                                    ui.add(egui::Label::new(name).truncate())
                                        .on_hover_text(&unit.rank);
                                });
                                ui.weak(&unit.level);
                            }
                            None => {
                                let wound =
                                    card.illustration == crate::card_illustration(DeedCard::Wound);
                                let name = card_name(&card.name, card.color, wound).strong();
                                ui.add(egui::Label::new(name).truncate());
                            }
                        }
                    });
                });
                // Spec 077, C2 : la bande sous le nom, rien de réservé sans image (L3).
                if let Some(&texture) = thumbnails.get(&card.illustration) {
                    art_band(ui, texture);
                }
                if let Some(unit) = &card.unit {
                    unit_body(ui, unit, catalog);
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
                if let Some(picker) = &card.tokens {
                    clicked = super::bottom_panel::token_picker(ui, picker, catalog).or(clicked);
                }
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
