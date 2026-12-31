//! Icônes de l'interface (spec 071) : valeurs à icône, lignes du panneau, cristaux et jetons.
//! Sans fichier d'icône, le nom puis la valeur s'écrivent à la place (L1).

use eframe::egui::{
    self, Color32, Rect, Response, Sense, Stroke, TextureId, Vec2, load::SizedTexture,
};

use super::widgets::{card_color, mana_color};
use super::{IterArcanumApp, SWATCH_STROKE, full_uv};

use crate::{
    CRYSTAL_EMPTY_IMAGE, Command, CrystalGroup, DummyCrystals, HeroSide, Icon, IconButton,
    IconValue, ImageId, ImagePaint, InventoryLine, PaidMana, TOKEN_EMPTY_IMAGE, TokenLine,
    ValuePiece, crystal_image, die_image, token_image,
};
use arcanum_core::{BasicColor, ManaColor};

/// Une icône occupe la hauteur du texte, un peu plus (spec 071, « Interface »).
pub(super) fn icon_size(ui: &egui::Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Body) + 4.0
}

impl IterArcanumApp {
    /// La texture de l'image à cette taille, ou rien si elle n'est pas chargée.
    pub(super) fn icon_texture(
        &mut self,
        ui: &egui::Ui,
        image: ImageId,
        size: f32,
    ) -> Option<TextureId> {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(size));
        let pixels_per_point = ui.ctx().pixels_per_point();
        match self.paint_of(ui, image, Color32::TRANSPARENT, rect, pixels_per_point) {
            ImagePaint::Texture(texture) => Some(texture),
            ImagePaint::Fallback(_) | ImagePaint::Pending(_) => None,
        }
    }

    /// L'icône seule, carrée, avec l'infobulle ; `None` sans fichier.
    pub(super) fn icon_image(
        &mut self,
        ui: &mut egui::Ui,
        image: ImageId,
        size: f32,
    ) -> Option<Response> {
        let texture = self.icon_texture(ui, image, size)?;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        ui.painter().image(texture, rect, full_uv(), Color32::WHITE);
        Some(response)
    }

    /// Icône puis valeur en gras, à la taille de texte `size` : ce qu'il faut générer en combat
    /// (spec #369), le nom en infobulle.
    pub(super) fn icon_goal(&mut self, ui: &mut egui::Ui, value: &IconValue, size: f32) {
        ui.scope(|ui| {
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(size));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let shown = match self.icon_image(ui, value.icon.image(), size * 1.15) {
                    Some(_) => value.value.clone(),
                    None => value.fallback_text(),
                };
                self.marked_label(ui, &shown, |text| egui::RichText::new(text).strong());
            });
        })
        .response
        .on_hover_text(&value.tooltip);
    }

    /// Icône puis valeur, le nom en infobulle ; sans fichier, « Mouvement 3 » (L1).
    pub(super) fn icon_value(&mut self, ui: &mut egui::Ui, value: &IconValue, strong: bool) {
        let size = icon_size(ui);
        let text = |text: String| {
            if strong {
                egui::RichText::new(text).strong()
            } else {
                egui::RichText::new(text)
            }
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            match self.icon_image(ui, value.icon.image(), size) {
                Some(response) => {
                    icon_tooltip(response, value);
                    if !value.value.is_empty() {
                        icon_tooltip(ui.label(text(value.value.clone())), value);
                    }
                }
                None => {
                    ui.label(text(value.fallback_text()));
                }
            }
        });
    }

    /// L'encart de côté d'une carte (spec 071, C14, variante B) : la carte couchée, non cliquable,
    /// puis un bouton-icône par effet ; dessiné de droite à gauche. Sans fichier d'icône, des
    /// boutons texte « Mouvement 1 » (L1).
    pub(super) fn sideways_buttons(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        buttons: &[IconButton],
    ) -> Option<Command> {
        const BUTTON_ICON: f32 = 16.0;
        let mut clicked = None;
        egui::Frame::new()
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(3, 1))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding = Vec2::new(3.0, 1.0);
                for button in buttons.iter().rev() {
                    let widget = match self.icon_texture(ui, button.icon.image(), BUTTON_ICON) {
                        Some(texture) => {
                            let image = egui::Image::from_texture(SizedTexture::new(
                                texture,
                                Vec2::splat(BUTTON_ICON),
                            ));
                            // Issue #150 : la valeur d'une compétence, puis « ÷2 ».
                            let text = [Some(button.value.as_str()), button.mark.as_deref()]
                                .into_iter()
                                .flatten()
                                .filter(|text| !text.is_empty())
                                .collect::<Vec<_>>()
                                .join(" ");
                            if text.is_empty() {
                                egui::Button::image(image)
                            } else {
                                egui::Button::image_and_text(image, text)
                            }
                        }
                        None => egui::Button::new(button.label.as_str()),
                    };
                    let response = ui.add(widget).on_hover_text(&button.tooltip);
                    super::tutorial::mark_command(ui, Some(button.command), response.rect);
                    if response.clicked() {
                        clicked = Some(button.command);
                    }
                }
                match self.icon_image(ui, Icon::Sideways.image(), BUTTON_ICON) {
                    Some(response) => {
                        response.on_hover_text(title);
                    }
                    None => {
                        ui.weak(title);
                    }
                }
            });
        clicked
    }

    /// Une ligne de valeurs : icônes et mots sans icône (spec 071, C8 et C9), puis les
    /// résistances au bout (C10).
    pub(super) fn value_pieces(
        &mut self,
        ui: &mut egui::Ui,
        pieces: &[ValuePiece],
        resistances: &[IconValue],
    ) {
        self.value_pieces_struck(ui, pieces, resistances, None);
    }

    /// Spec #277 (C34) : les valeurs, celle de rang `struck` barrée (l'attaque d'un ennemi paré).
    pub(super) fn value_pieces_struck(
        &mut self,
        ui: &mut egui::Ui,
        pieces: &[ValuePiece],
        resistances: &[IconValue],
        struck: Option<usize>,
    ) {
        ui.horizontal_wrapped(|ui| {
            for (index, piece) in pieces.iter().enumerate() {
                let start = ui.cursor().min.x;
                match piece {
                    ValuePiece::Icon(value) => self.icon_value(ui, value, false),
                    ValuePiece::Text(text) => {
                        ui.label(text);
                    }
                    ValuePiece::Colored { text, color } => {
                        ui.colored_label(super::widgets::mana_text_color(*color), text);
                    }
                }
                if struck == Some(index) {
                    let rect = ui.min_rect();
                    let y = rect.center().y;
                    ui.painter().line_segment(
                        [
                            egui::pos2(start - 2.0, y),
                            egui::pos2(ui.cursor().min.x + 2.0, y),
                        ],
                        egui::Stroke::new(2.5, super::CHOICE_STROKE),
                    );
                }
                ui.add_space(4.0);
            }
            if !resistances.is_empty() {
                ui.separator();
            }
            for value in resistances {
                self.icon_value(ui, value, false);
            }
        });
    }

    /// Un texte à repères d'icône (spec #27), voir `marked_label`.
    pub(super) fn marked_label(
        &mut self,
        ui: &mut egui::Ui,
        text: &str,
        style: impl Fn(String) -> egui::RichText,
    ) {
        marked_label(ui, text, style, &self.catalog);
    }

    /// Les textures des icônes des repères à la hauteur du texte, gardées pour l'image dans le
    /// contexte egui : les dessins sans accès à l'application (fenêtres de cartes) les y lisent.
    pub(super) fn store_marker_icons(&mut self, ui: &egui::Ui) {
        let size = ui.text_style_height(&egui::TextStyle::Body);
        let textures: MarkerIcons = MarkerIcons(
            crate::ICON_MARKERS
                .iter()
                .filter_map(|&(_, icon)| {
                    self.icon_texture(ui, icon.image(), size)
                        .map(|texture| (icon, texture))
                })
                .collect(),
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::unique(MARKER_ICONS), textures));
        // Les images des fiches d'unité (issue #417), dessinées elles aussi sans l'application.
        let size = icon_size(ui);
        let images = Icon::all()
            .into_iter()
            .map(Icon::image)
            .chain(BasicColor::ALL.map(crystal_image))
            .chain([TOKEN_EMPTY_IMAGE])
            .chain(ManaColor::ALL.map(token_image))
            .chain(ManaColor::ALL.map(die_image))
            .chain(
                ["village", "monastery", "keep", "mage_tower", "city_blue"]
                    .map(|stem| ImageId::new("site", stem)),
            );
        let textures = CardIcons(
            images
                .filter_map(|image| {
                    self.icon_texture(ui, image, size)
                        .map(|texture| (image, texture))
                })
                .collect(),
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::unique(CARD_ICONS), textures));
    }

    /// Une rangée d'icônes sans valeur (capacités d'un ennemi, spec #27) ; rien si elle est vide.
    pub(super) fn icon_row(&mut self, ui: &mut egui::Ui, values: &[IconValue]) {
        if values.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for value in values {
                self.icon_value(ui, value, false);
            }
        });
    }

    /// L'armure, puis les points du tour : après l'Influence, le bonus d'interaction et la
    /// réputation (issue #421), puis le Soin.
    pub(super) fn points_line(&mut self, ui: &mut egui::Ui, side: &HeroSide) {
        ui.horizontal_wrapped(|ui| {
            for value in side.level_stats.icons.iter().chain(&side.points.icons) {
                let start = ui.cursor().min;
                self.icon_value(ui, value, true);
                let target = match value.icon {
                    Icon::Move => Some(crate::TutorialTarget::Move),
                    Icon::Influence => Some(crate::TutorialTarget::Influence),
                    _ => None,
                };
                if let Some(target) = target {
                    let end = egui::pos2(ui.cursor().min.x, start.y + icon_size(ui));
                    super::tutorial::mark(ui, target, Rect::from_min_max(start, end));
                }
                ui.add_space(4.0);
            }
            let note = &side.reputation;
            let response = ui.label(&note.text);
            super::tutorial::mark(ui, crate::TutorialTarget::Reputation, response.rect);
            if let Some(tooltip) = &note.tooltip {
                response.on_hover_text(tooltip);
            }
            if !side.points.text.is_empty() {
                ui.add_space(4.0);
                ui.add(egui::Label::new(egui::RichText::new(&side.points.text).strong()).wrap());
            }
        });
    }

    /// L'inventaire : par couleur, un cristal plein par cristal possédé, un emplacement vide
    /// jusqu'à la limite (spec 021 ; spec 071, C6).
    pub(super) fn inventory_groups(&mut self, ui: &mut egui::Ui, inventory: &InventoryLine) {
        for group in &inventory.groups {
            self.crystal_group(ui, group);
        }
    }

    /// Les cristaux du fantôme (spec 061, retour de Mathieu) : l'icône colorée une fois par
    /// cristal, à la suite, sans emplacement vide ; de droite à gauche, au bout de son titre.
    pub(super) fn dummy_crystals(&mut self, ui: &mut egui::Ui, crystals: &DummyCrystals) {
        let size = icon_size(ui);
        ui.spacing_mut().item_spacing.x = 2.0;
        for &color in crystals.crystals.iter().rev() {
            let (cell, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            match self.icon_texture(ui, crystal_image(color), size) {
                Some(texture) => {
                    ui.painter().image(texture, cell, full_uv(), Color32::WHITE);
                }
                None => paint_diamond(ui, cell, card_color(color), true),
            }
            response.on_hover_text(super::widgets::rich_text(
                ui.style(),
                &crystals.tooltip,
                &self.catalog,
            ));
        }
    }

    fn crystal_group(&mut self, ui: &mut egui::Ui, group: &CrystalGroup) {
        let size = icon_size(ui);
        // Un cristal est plus haut que large : les emplacements se chevauchent un peu.
        let step = size * 0.62;
        let width = step * f32::from(group.limit.saturating_sub(1)) + size;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, size), Sense::hover());
        let full = crystal_image(group.color);
        let textures = (
            self.icon_texture(ui, full, size),
            self.icon_texture(ui, CRYSTAL_EMPTY_IMAGE, size),
        );
        for slot in 0..group.limit {
            let filled = slot < group.count;
            let cell = Rect::from_min_size(
                rect.min + Vec2::new(step * f32::from(slot), 0.0),
                Vec2::splat(size),
            );
            match (filled, textures) {
                (true, (Some(texture), _)) | (false, (_, Some(texture))) => {
                    ui.painter().image(texture, cell, full_uv(), Color32::WHITE);
                }
                _ => paint_diamond(ui, cell, card_color(group.color), filled),
            }
        }
        response.on_hover_text(&group.tooltip);
    }

    /// Ligne « Jetons : » : le jeton rond de chaque couleur, or et noir compris (spec 025 ;
    /// spec #473), puis les jetons dépensés ce tour, grisés (spec 073, C26).
    pub(super) fn token_line(&self, ui: &mut egui::Ui, tokens: &TokenLine) {
        let size = icon_size(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label(&tokens.title);
            let available = tokens.tokens.iter().map(|token| (token, 255));
            let spent = tokens.spent.iter().map(|token| (token, 70));
            for (token, opacity) in available.chain(spent) {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                paint_mana(ui.painter(), rect, PaidMana::Token, token.color, opacity);
                response.on_hover_text(super::widgets::rich_text(
                    ui.style(),
                    &token.tooltip,
                    &self.catalog,
                ));
            }
        });
    }
}

/// Un dé, un cristal ou un jeton de mana, le même dessin partout (spec #473), plus ou moins
/// opaque ; sans fichier, un carré arrondi, un losange ou un rond cerclé (L1).
pub(super) fn paint_mana(
    painter: &egui::Painter,
    rect: Rect,
    kind: PaidMana,
    color: ManaColor,
    opacity: u8,
) {
    let image = match (kind, color) {
        (PaidMana::Die, _) => Some(die_image(color)),
        (PaidMana::Token, _) => Some(token_image(color)),
        (PaidMana::Crystal, ManaColor::Basic(color)) => Some(crystal_image(color)),
        (PaidMana::Crystal, _) => None,
    };
    if let Some(texture) = image.and_then(|image| CardIcons::read(painter.ctx()).get(image)) {
        painter.image(texture, rect, full_uv(), Color32::from_white_alpha(opacity));
        return;
    }
    let fill = mana_color(color).gamma_multiply_u8(opacity);
    let stroke = Stroke::new(1.0, SWATCH_STROKE);
    let center = rect.center();
    let size = rect.width();
    match kind {
        PaidMana::Die => {
            let square = rect.shrink(size * 0.1);
            painter.rect(square, 3.0, fill, stroke, egui::StrokeKind::Inside);
        }
        PaidMana::Token => {
            painter.circle(center, size * 0.4, fill, stroke);
            painter.circle_stroke(center, size * 0.25, stroke);
        }
        PaidMana::Crystal => {
            let half = Vec2::new(size * 0.3, size * 0.45);
            let diamond = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
                .map(|(x, y)| center + half * Vec2::new(x, y));
            painter.add(egui::Shape::convex_polygon(diamond.to_vec(), fill, stroke));
        }
    }
}

const MARKER_ICONS: &str = "marker_icons";
const CARD_ICONS: &str = "card_icons";

/// Les textures des fiches d'unité (`store_marker_icons`).
#[derive(Clone, Default)]
pub(super) struct CardIcons(std::collections::HashMap<ImageId, TextureId>);

impl CardIcons {
    pub(super) fn read(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp(egui::Id::unique(CARD_ICONS)))
            .unwrap_or_default()
    }

    pub(super) fn get(&self, image: ImageId) -> Option<TextureId> {
        self.0.get(&image).copied()
    }
}

/// Un morceau de texte estompé, pour `marked_label`.
pub(super) fn weak_text(text: String) -> egui::RichText {
    egui::RichText::new(text).weak()
}

/// Les textures des icônes des repères (`store_marker_icons`).
#[derive(Clone, Default)]
struct MarkerIcons(std::collections::HashMap<Icon, TextureId>);

/// Un texte à repères d'icône (spec #27) : chaque repère devient l'icône, à la hauteur du texte,
/// avec son nom et sa règle en infobulle ; sans fichier d'icône, son nom. Un texte sans repère
/// s'écrit tel quel. `style` met en forme chaque morceau de texte ; le tout est replié s'il est
/// long.
pub(super) fn marked_label(
    ui: &mut egui::Ui,
    text: &str,
    style: impl Fn(String) -> egui::RichText,
    catalog: &arcanum_i18n::Catalog,
) {
    if !text.contains("[[") && !text.contains('<') {
        ui.add(egui::Label::new(style(text.to_string())).wrap());
        return;
    }
    let icons: MarkerIcons = ui
        .ctx()
        .data(|data| data.get_temp(egui::Id::unique(MARKER_ICONS)))
        .unwrap_or_default();
    let size = ui.text_style_height(&egui::TextStyle::Body);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for piece in crate::icon_pieces(text, catalog) {
            match piece {
                ValuePiece::Text(words) => {
                    ui.add(egui::Label::new(style(words)).wrap());
                }
                ValuePiece::Colored { text, color } => {
                    let text = style(text).color(super::widgets::mana_text_color(color));
                    ui.add(egui::Label::new(text).wrap());
                }
                ValuePiece::Icon(value) => match icons.0.get(&value.icon) {
                    Some(&texture) => {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                        ui.painter().image(texture, rect, full_uv(), Color32::WHITE);
                        icon_tooltip(response, &value);
                    }
                    None => {
                        ui.label(style(value.tooltip.clone()));
                    }
                },
            }
        }
    });
}

/// Un mot d'une bulle du tutoriel, d'un seul bloc pour ne pas se couper en fin de ligne : textes,
/// icônes sur une pastille sombre (la bulle est claire), carré de la Source devant un mot de
/// couleur (spec #472).
pub(super) fn bubble_word(ui: &mut egui::Ui, word: &crate::BubbleWord, color: Color32, size: f32) {
    const HEIGHT: f32 = 20.0;
    const ICON_WIDTH: f32 = 22.0;
    const SQUARE_WIDTH: f32 = 16.0;
    const DARK: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
    let icons: MarkerIcons = ui
        .ctx()
        .data(|data| data.get_temp(egui::Id::unique(MARKER_ICONS)))
        .unwrap_or_default();
    let galley = |text: &str, bold: bool| {
        let family = if bold {
            egui::FontFamily::Name(super::BOLD.into())
        } else {
            egui::FontFamily::Proportional
        };
        ui.painter()
            .layout_no_wrap(text.to_string(), egui::FontId::new(size, family), color)
    };
    // Le texte de chaque morceau (le nom d'une icône sans image), et sa place devant le texte.
    let pieces: Vec<_> = word
        .iter()
        .map(|(piece, bold)| match piece {
            ValuePiece::Text(text) => (piece, 0.0, Some(galley(text, *bold))),
            ValuePiece::Colored { text, .. } => (piece, SQUARE_WIDTH, Some(galley(text, *bold))),
            ValuePiece::Icon(value) if icons.0.contains_key(&value.icon) => {
                (piece, ICON_WIDTH, None)
            }
            ValuePiece::Icon(value) => (piece, 0.0, Some(galley(&value.tooltip, *bold))),
        })
        .collect();
    let width = pieces
        .iter()
        .map(|(_, before, text)| before + text.as_ref().map_or(0.0, |text| text.size().x))
        .sum();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::hover());
    let mut x = rect.left();
    for (index, (piece, before, text)) in pieces.into_iter().enumerate() {
        let slot = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(before, HEIGHT));
        match piece {
            ValuePiece::Colored { color, .. } => {
                let square = Rect::from_center_size(slot.center(), Vec2::splat(12.0));
                ui.painter()
                    .rect_filled(square, 3.0, super::widgets::mana_color(*color));
                ui.painter().rect_stroke(
                    square,
                    3.0,
                    Stroke::new(1.0, DARK),
                    egui::StrokeKind::Inside,
                );
            }
            ValuePiece::Icon(value) => {
                if let Some(&texture) = icons.0.get(&value.icon) {
                    ui.painter()
                        .rect_filled(slot.shrink2(Vec2::new(1.0, 0.0)), 4.0, DARK);
                    let image = Rect::from_center_size(slot.center(), Vec2::splat(16.0));
                    ui.painter()
                        .image(texture, image, full_uv(), Color32::WHITE);
                    let id = ui.next_auto_id().with(index);
                    icon_tooltip(ui.interact(slot, id, Sense::hover()), value);
                }
            }
            ValuePiece::Text(_) => {}
        }
        x += before;
        if let Some(text) = text {
            let y = rect.center().y - text.size().y / 2.0;
            x += text.size().x;
            let at = egui::pos2(x - text.size().x, y);
            ui.painter().galley(at, text, color);
        }
    }
}

/// L'infobulle d'une icône : son nom, ou son nom en gras et sa règle dessous, repliée (spec #27,
/// « Infobulle à deux étages »).
pub(super) fn icon_tooltip(response: Response, value: &IconValue) -> Response {
    match &value.rule {
        None => response.on_hover_text(&value.tooltip),
        Some(rule) => response.on_hover_ui(|ui| {
            ui.set_max_width(320.0);
            ui.strong(&value.tooltip);
            ui.add(egui::Label::new(rule).wrap());
        }),
    }
}

/// Le losange de repli d'un cristal (spec 021), sans fichier d'icône.
fn paint_diamond(ui: &egui::Ui, cell: Rect, color: Color32, filled: bool) {
    let center = cell.center();
    let diamond = vec![
        center + Vec2::new(0.0, -6.0),
        center + Vec2::new(5.0, 0.0),
        center + Vec2::new(0.0, 6.0),
        center + Vec2::new(-5.0, 0.0),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        diamond,
        if filled { color } else { Color32::TRANSPARENT },
        Stroke::new(1.0, if filled { SWATCH_STROKE } else { color }),
    ));
}
