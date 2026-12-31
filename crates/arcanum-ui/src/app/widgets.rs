//! Petits widgets du panneau latéral et de l'écran de combat : cartes, dés, cristaux, jetons.

use eframe::egui::{self, Color32, Sense, Stroke, Vec2};

use super::CHOICE_STROKE;
use crate::{Command, DiscardToggle, ReclaimMenu, SourceDie, SourceLine, StrongButton, hover_text};
use arcanum_core::{BasicColor, ManaColor};
use arcanum_i18n::Catalog;

/// Fond du bouton principal d'un écran (issue #258) : le même or partout (combat entre joueurs,
/// « Nouvelle partie », tutoriel), pour que le bouton à presser se reconnaisse d'un écran à l'autre.
pub(super) const PRIMARY_FILL: Color32 = Color32::from_rgb(0xE0, 0xB6, 0x4A);
/// Couleur du texte sur `PRIMARY_FILL`.
pub(super) const ON_PRIMARY: Color32 = Color32::from_rgb(0x1B, 0x1C, 0x1F);

/// Le bouton principal : texte gras sur fond `PRIMARY_FILL`.
pub(super) fn primary_button(text: egui::RichText) -> egui::Button<'static> {
    egui::Button::new(text.strong().color(ON_PRIMARY)).fill(PRIMARY_FILL)
}

/// Ligne « Source » : les dés utilisables, puis les épuisés grisés (spec 020) ; renvoie le dé
/// cliqué en mode « mettre un dé sur une couleur » (spec 025). Dessinée à la suite dans la barre
/// de menu, sans passer à la ligne (spec #10, L1).
pub(super) fn source_line(
    ui: &mut egui::Ui,
    source: &SourceLine,
    catalog: &Catalog,
) -> Option<Command> {
    let mut clicked = None;
    ui.label(&source.title);
    for die in &source.dice {
        // Spec 058, C6 : plus de dé ce tour, les dés grisés comme épuisés.
        clicked = source_die(ui, die, die.forbidden, catalog).or(clicked);
    }
    for die in &source.taken {
        taken_die(ui, die, catalog);
    }
    // Spec 058, C39 : le dé d'Embrasure de la Source, gardé tel quel à la fin du tour.
    if let Some(keep) = &source.keep
        && ui.button(&keep.label).clicked()
    {
        clicked = Some(keep.command);
    }
    if let Some(title) = &source.depleted_title {
        ui.weak(title);
        for die in &source.depleted {
            clicked = source_die(ui, die, true, catalog).or(clicked);
        }
    }
    clicked
}

/// Largeur de la ligne de la Source, que la barre réserve avant de tronquer le nom du scénario
/// (spec #10, L1).
pub(super) fn source_width(ui: &egui::Ui, source: &SourceLine, catalog: &Catalog) -> f32 {
    let spacing = ui.spacing().item_spacing.x;
    let dice = source
        .dice
        .iter()
        .chain(&source.taken)
        .chain(&source.depleted)
        .map(|die| die_width(ui, die, catalog) + spacing);
    let titles = source
        .depleted_title
        .iter()
        .map(|title| text_width(ui, title, egui::TextStyle::Body) + spacing);
    let keep = source.keep.as_ref().map_or(0.0, |keep| {
        text_width(ui, &keep.label, egui::TextStyle::Button)
            + 2.0 * ui.spacing().button_padding.x
            + spacing
    });
    text_width(ui, &source.title, egui::TextStyle::Body)
        + spacing
        + dice.sum::<f32>()
        + titles.sum::<f32>()
        + keep
}

/// Largeur de l'icône d'un dé et de l'écart qui la sépare de son nom.
const DIE_SWATCH: f32 = DIE_SIZE + 3.0;
/// Côté de l'icône d'un dé.
const DIE_SIZE: f32 = 17.0;

/// Largeur d'un texte sur une ligne.
fn text_width(ui: &egui::Ui, text: &str, style: egui::TextStyle) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            style.resolve(ui.style()),
            Color32::PLACEHOLDER,
        )
        .size()
        .x
}

/// Largeur d'un dé de la Source : icône et nom, dans un bouton s'il est cliquable.
fn die_width(ui: &egui::Ui, die: &SourceDie, catalog: &Catalog) -> f32 {
    let name = crate::plain_text(&die.name, catalog);
    match die.pick {
        Some(_) => {
            DIE_SWATCH
                + text_width(ui, &name, egui::TextStyle::Button)
                + 2.0 * ui.spacing().button_padding.x
        }
        None => DIE_SWATCH + text_width(ui, &name, egui::TextStyle::Body),
    }
}

/// Un dé : son icône et son nom, avec son info-bulle ; un bouton quand on peut le
/// choisir (spec 025).
///
/// Le nom reste sans couleur, l'icône la porte ; l'infobulle colore ses mots de couleur
/// (issue #106).
fn source_die(
    ui: &mut egui::Ui,
    die: &SourceDie,
    depleted: bool,
    catalog: &Catalog,
) -> Option<Command> {
    let name = crate::plain_text(&die.name, catalog);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        die_face(ui, die.color, depleted);
        match die.pick {
            Some(command) => {
                // Spec 060 : un dé coché pour Appel du mana.
                if ui
                    .add(egui::Button::new(&name).selected(die.checked))
                    .clicked()
                {
                    clicked = Some(command);
                }
            }
            None if depleted => {
                ui.weak(&name);
            }
            None => {
                ui.label(&name);
            }
        }
    })
    .response
    .on_hover_text(rich_text(ui.style(), &die.tooltip, catalog));
    clicked
}

/// L'icône d'un dé de mana, pâlie s'il est épuisé (spec #473).
fn die_face(ui: &mut egui::Ui, color: ManaColor, depleted: bool) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(DIE_SIZE), Sense::hover());
    let opacity = if depleted { 90 } else { 255 };
    super::icons::paint_mana(ui.painter(), rect, crate::PaidMana::Die, color, opacity);
    rect
}

/// Un dé pris ce tour : la même icône pâlie et cochée, son nom barré (spec 022 ; spec #473, D6).
fn taken_die(ui: &mut egui::Ui, die: &SourceDie, catalog: &Catalog) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let rect = die_face(ui, die.color, true);
        // Une coche tracée, pas un caractère : les polices d'egui ne l'ont pas toutes.
        let at = |x: f32, y: f32| rect.min + rect.size() * Vec2::new(x, y);
        for stroke in [
            Stroke::new(4.0, Color32::from_black_alpha(200)),
            Stroke::new(2.0, CHOICE_STROKE),
        ] {
            ui.painter()
                .line(vec![at(0.2, 0.5), at(0.42, 0.75), at(0.9, 0.1)], stroke);
        }
        let name = egui::RichText::new(crate::plain_text(&die.name, catalog));
        ui.label(name.weak().strikethrough());
    })
    .response
    .on_hover_text(rich_text(ui.style(), &die.tooltip, catalog));
}

/// Bouton « Renforcer » : jeton de la couleur à payer, grisé avec sa raison (spec 022).
/// Le libellé et la raison en infobulle colorent leurs mots de couleur (spec #68 ; issue #106).
pub(super) fn strong_button(
    ui: &mut egui::Ui,
    button: &StrongButton,
    catalog: &Catalog,
) -> Option<Command> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        super::bottom_panel::mana_swatch(ui, ManaColor::Basic(button.color));
        // Repliable : « Renforcer : Mettre 2 dé(s) sur une couleur… » élargirait le panneau.
        let label = rich_text(ui.style(), &button.label, catalog);
        let mut response = ui.add_enabled(button.enabled, egui::Button::new(label).wrap());
        if let Some(tooltip) = &button.tooltip {
            let text = rich_text(ui.style(), tooltip, catalog);
            response = disabled_tooltip(ui, response, text);
        }
        if response.clicked() {
            chosen = Some(button.command);
        }
    });
    chosen
}

/// « Reprendre Euphorie cristalline en défaussant : » et sa liste déroulante (spec 025).
pub(super) fn reclaim_menu(ui: &mut egui::Ui, menu: &ReclaimMenu) -> Option<Command> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(&menu.label);
        egui::ComboBox::from_id_salt("reclaim")
            .selected_text(&menu.selected)
            .show_ui(ui, |ui| {
                for option in &menu.options {
                    if ui.button(&option.label).clicked() {
                        chosen = Some(option.command);
                    }
                }
            });
    });
    chosen
}

/// Couleurs provisoires des dés : celles des cartes, plus l'or et le noir.
pub(super) fn mana_color(color: ManaColor) -> Color32 {
    match color {
        ManaColor::Basic(basic) => card_color(basic),
        ManaColor::Gold => Color32::from_rgb(0xD4, 0xA0, 0x17),
        ManaColor::Black => Color32::from_rgb(0x22, 0x22, 0x26),
    }
}

/// La couleur d'un mot de couleur de mana dans un texte (spec #68, règle 8) : une variante
/// claire de la pastille, lisible sur le fond sombre ; le noir devient un gris violacé clair.
pub(super) fn mana_text_color(color: ManaColor) -> Color32 {
    match color {
        ManaColor::Basic(BasicColor::Red) => Color32::from_rgb(0xF0, 0x6E, 0x5E),
        ManaColor::Basic(BasicColor::Blue) => Color32::from_rgb(0x6F, 0xA8, 0xEC),
        ManaColor::Basic(BasicColor::White) => Color32::WHITE,
        ManaColor::Basic(BasicColor::Green) => Color32::from_rgb(0x6C, 0xC4, 0x70),
        ManaColor::Gold => Color32::from_rgb(0xEC, 0xC2, 0x4A),
        ManaColor::Black => Color32::from_rgb(0xB0, 0xA2, 0xCC),
    }
}

/// Un texte de bouton, d'infobulle ou de ligne, sans repère d'icône et ses mots de couleur de
/// mana colorés (spec #68, Q5) ; un texte sans balise reste un texte simple.
pub(super) fn rich_text(style: &egui::Style, text: &str, catalog: &Catalog) -> egui::WidgetText {
    let pieces = crate::colored_text(text, catalog);
    if pieces.iter().all(|(_, color)| color.is_none()) {
        return pieces
            .into_iter()
            .map(|(text, _)| text)
            .collect::<String>()
            .into();
    }
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in pieces {
        let piece = egui::RichText::new(text);
        let piece = match color {
            Some(color) => piece.color(mana_text_color(color)),
            None => piece,
        };
        piece.append_to(
            &mut job,
            style,
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    }
    job.into()
}

/// Comme `rich_text`, mais tout le texte à la taille `size` et, hors mots de couleur, dans la
/// couleur `color` : pour un texte mis en forme hors du thème (fiche du héros, issue #151).
pub(super) fn styled_rich_text(
    style: &egui::Style,
    text: &str,
    catalog: &Catalog,
    size: f32,
    color: Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (text, mana) in crate::colored_text(text, catalog) {
        let piece = egui::RichText::new(text)
            .size(size)
            .color(mana.map_or(color, mana_text_color));
        piece.append_to(
            &mut job,
            style,
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    }
    job
}

/// Couleurs provisoires des cartes (spec 013).
pub(super) fn card_color(color: BasicColor) -> Color32 {
    match color {
        BasicColor::Red => Color32::from_rgb(0xC0, 0x39, 0x2B),
        BasicColor::Blue => Color32::from_rgb(0x2F, 0x6D, 0xB5),
        BasicColor::White => Color32::from_rgb(0xEC, 0xE9, 0xE1),
        BasicColor::Green => Color32::from_rgb(0x3E, 0x8E, 0x41),
    }
}

/// Une sélection (défausser une carte, cibler une unité ou un ennemi) : un bouton encadré avec sa
/// case dedans, sur fond de sélection une fois cochée (issue #22 : la case seule se voyait mal).
/// Rend la commande de bascule au clic.
pub(super) fn toggle_button(ui: &mut egui::Ui, toggle: &DiscardToggle) -> Option<Command> {
    let mark = if toggle.checked { "☑" } else { "☐" };
    ui.add(egui::Button::new(format!("{mark} {}", toggle.label)).selected(toggle.checked))
        .clicked()
        .then_some(toggle.command)
}

/// L'étiquette du contenu d'une carte posée qui n'est pas sous le pointeur.
const COVERED_CARD: &str = "covered_card";

/// Le contenu d'une carte posée en rangée ; `covered` : le pointeur n'est pas sur elle, ou il est
/// sur une carte qui la couvre.
pub(super) fn card_content(builder: egui::UiBuilder, covered: bool) -> egui::UiBuilder {
    if covered {
        builder.ui_stack_info(egui::UiStackInfo::default().with_tag(COVERED_CARD))
    } else {
        builder
    }
}

/// L'infobulle d'un widget grisé. egui l'ouvre d'après son seul rectangle, même sous une autre
/// carte de la même couche : une carte couverte n'en montre pas (spec 073, L2).
pub(super) fn disabled_tooltip(
    ui: &egui::Ui,
    response: egui::Response,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    if ui
        .stack()
        .iter()
        .any(|level| level.tags().contains(COVERED_CARD))
    {
        return response;
    }
    response.on_disabled_hover_text(text)
}

/// Un bouton de l'écran, sa touche en infobulle (« Raccourci : Entrée », spec 071).
pub(super) fn shortcut_button(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: Option<&str>,
    catalog: &Catalog,
) -> egui::Response {
    enabled_shortcut_button(ui, true, label, shortcut, catalog)
}

/// Comme `shortcut_button`, grisé si `enabled` est faux ; la touche reste dite en infobulle.
pub(super) fn enabled_shortcut_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    shortcut: Option<&str>,
    catalog: &Catalog,
) -> egui::Response {
    // Spec #27, C21 : un bouton n'écrit que du texte, sans repère d'icône ; spec #68 : en
    // couleur.
    let text = rich_text(ui.style(), label, catalog);
    let response = ui.add_enabled(enabled, egui::Button::new(text));
    match hover_text(None, shortcut, catalog) {
        Some(text) => response
            .on_hover_text(text.clone())
            .on_disabled_hover_text(text),
        None => response,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, UiBuilder, pos2, vec2};

    /// L'infobulle montrée quand le pointeur est sur le bouton grisé de deux cartes, la seconde
    /// posée sur la première.
    fn tooltip_over(covered: [bool; 2]) -> Vec<String> {
        let ctx = egui::Context::default();
        let card = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 100.0));
        let mut texts = Vec::new();
        // Le pointeur doit être resté immobile le temps du délai des infobulles.
        for image in 0..4 {
            let moved = (image == 0).then_some(egui::Event::PointerMoved(pos2(20.0, 20.0)));
            let input = egui::RawInput {
                time: Some(f64::from(image)),
                events: moved.into_iter().collect(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                for (index, covered) in covered.into_iter().enumerate() {
                    let builder = UiBuilder::new().id_salt(index).max_rect(card);
                    let mut content = ui.new_child(card_content(builder, covered));
                    let button = content.add_enabled(false, egui::Button::new("Bouton"));
                    disabled_tooltip(&content, button, format!("infobulle {index}"));
                }
            });
            out.textures_delta.clear();
            texts = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .filter(|text| text.starts_with("infobulle"))
                .collect();
        }
        texts
    }

    // Spec 073, L2 : le bouton grisé de la carte couverte ne prend pas la place de celui du dessus.
    #[test]
    fn disabled_button_of_covered_card_has_no_tooltip() {
        assert_eq!(tooltip_over([true, false]), ["infobulle 1"]);
    }

    // La carte sous le pointeur garde les siennes, quel que soit l'ordre de dessin.
    #[test]
    fn disabled_button_of_card_under_pointer_keeps_its_tooltip() {
        assert_eq!(tooltip_over([false, true]), ["infobulle 0"]);
    }
}
