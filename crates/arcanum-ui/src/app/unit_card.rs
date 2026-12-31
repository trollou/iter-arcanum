//! Le dessin d'une fiche d'unité (issue #417) : armure, résistances et lieux sur une ligne, puis
//! les capacités en icônes.

use eframe::egui::{
    self, Color32, Frame, Margin, Sense, Stroke, TextureId, Vec2, load::SizedTexture,
};

use arcanum_core::ManaColor;
use arcanum_i18n::Catalog;

use super::SWATCH_STROKE;
use super::bottom_panel::mana_swatch;
use super::icons::{CardIcons, icon_size, icon_tooltip, marked_label};
use super::widgets::rich_text;
use crate::{
    EffectFace, IconValue, ImageId, TOKEN_EMPTY_IMAGE, UnitChip, UnitFace, UnitRow, crystal_image,
    token_image,
};

/// Le nom d'une unité d'élite.
pub(super) const ELITE_TEXT: Color32 = Color32::from_rgb(0xE5, 0xB8, 0x2F);
const WOUND_TEXT: Color32 = Color32::from_rgb(0xE8, 0x83, 0x7A);
const WOUND_DROP: Color32 = Color32::from_rgb(0xD0, 0x45, 0x3A);

/// Le nom : doré pour une unité d'élite, blanc sinon.
pub(super) fn unit_name(ui: &egui::Ui, name: &str, elite: bool) -> egui::RichText {
    let color = if elite {
        ELITE_TEXT
    } else {
        ui.visuals().strong_text_color()
    };
    egui::RichText::new(name).strong().color(color)
}

fn image(ui: &mut egui::Ui, texture: TextureId) -> egui::Response {
    let size = Vec2::splat(icon_size(ui));
    ui.add(egui::Image::from_texture(SizedTexture::new(texture, size)).sense(Sense::hover()))
}

/// Une icône et sa valeur ; sans fichier d'icône, le nom puis la valeur.
pub(super) fn value_in_card(ui: &mut egui::Ui, icons: &CardIcons, value: &IconValue) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        match icons.get(value.icon.image()) {
            Some(texture) => {
                // L'icône avant sa valeur, aussi dans l'en-tête, rempli de droite à gauche.
                let reversed = ui.layout().prefer_right_to_left();
                if reversed && !value.value.is_empty() {
                    ui.label(&value.value);
                }
                icon_tooltip(image(ui, texture), value);
                if !reversed && !value.value.is_empty() {
                    ui.label(&value.value);
                }
            }
            None => {
                ui.label(value.fallback_text());
            }
        }
    });
}

/// Une image nommée, ou son nom sans fichier.
fn named_image(ui: &mut egui::Ui, icons: &CardIcons, art: ImageId, name: &str) {
    match icons.get(art) {
        Some(texture) => {
            // Les images de sites sont fines : un peu plus grandes que les icônes.
            let size = Vec2::splat(icon_size(ui) * 1.4);
            ui.add(
                egui::Image::from_texture(SizedTexture::new(texture, size)).sense(Sense::hover()),
            )
            .on_hover_text(name);
        }
        None => {
            ui.small(name);
        }
    }
}

fn chip_frame(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(4, 1))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add(ui);
            });
        });
}

/// Sous la bande d'illustration : la ligne des caractéristiques, puis les capacités.
pub(super) fn unit_body(ui: &mut egui::Ui, face: &UnitFace, catalog: &Catalog) {
    let icons = CardIcons::read(ui.ctx());
    ui.horizontal(|ui| {
        chip_frame(ui, |ui| value_in_card(ui, &icons, &face.armor));
        for resistance in &face.resistances {
            value_in_card(ui, &icons, resistance);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (art, name) in face.sites.iter().rev() {
                named_image(ui, &icons, *art, name);
            }
        });
    });
    ui.separator();
    for row in &face.rows {
        ability_row(ui, row, &icons, catalog);
    }
}

fn ability_row(ui: &mut egui::Ui, row: &UnitRow, icons: &CardIcons, catalog: &Catalog) {
    let shown = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (at, payment) in row.mana.iter().enumerate() {
            if at > 0 {
                ui.weak(catalog.text("units.or"));
            }
            for &color in payment {
                mana_swatch(ui, color);
            }
        }
        for (at, chip) in row.chips.iter().enumerate() {
            if at > 0 {
                ui.weak("/");
            }
            chip_frame(ui, |ui| chip_face(ui, chip, icons, catalog));
        }
        if row.wounding {
            drop_mark(ui);
            ui.colored_label(WOUND_TEXT, catalog.text("units.wounds_short"));
        }
        if let Some(text) = &row.text {
            marked_label(ui, text, egui::RichText::new, catalog);
        }
    });
    // Le texte écrit de la capacité, au survol de sa ligne.
    let tooltip = rich_text(ui.style(), &row.tooltip, catalog);
    shown.response.on_hover_text(tooltip);
}

fn chip_face(ui: &mut egui::Ui, chip: &UnitChip, icons: &CardIcons, catalog: &Catalog) {
    match chip {
        UnitChip::Effect { face, condition } => {
            match face {
                EffectFace::Icon(value) => value_in_card(ui, icons, value),
                EffectFace::Crystal { color, label } => {
                    gain_image(ui, icons.get(crystal_image(*color)), label);
                }
                EffectFace::Token { color, label } => {
                    let texture = icons.get(token_image(ManaColor::Basic(*color)));
                    gain_image(ui, texture, label);
                }
                EffectFace::Text(text) => marked_label(ui, text, egui::RichText::new, catalog),
            }
            if let Some(condition) = condition {
                ui.label(&condition.text);
                value_in_card(ui, icons, &condition.icon);
            }
        }
        UnitChip::AnyTokens(count) => {
            for _ in 0..*count {
                match icons.get(TOKEN_EMPTY_IMAGE) {
                    Some(texture) => {
                        image(ui, texture);
                    }
                    None => {
                        let size = icon_size(ui);
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                        let stroke = Stroke::new(1.0, SWATCH_STROKE);
                        ui.painter()
                            .circle_stroke(rect.center(), size * 0.4, stroke);
                    }
                }
            }
        }
    }
}

/// Le cristal ou le jeton gagné, son texte en infobulle ; sans image, le texte.
fn gain_image(ui: &mut egui::Ui, texture: Option<egui::TextureId>, label: &str) {
    match texture {
        Some(texture) => {
            image(ui, texture).on_hover_text(label);
        }
        None => {
            ui.label(label);
        }
    }
}

/// La goutte de la Blessure.
fn drop_mark(ui: &mut egui::Ui) {
    let size = icon_size(ui) * 0.7;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = size * 0.32;
    let center = rect.center_bottom() - Vec2::new(0.0, radius);
    let tip = rect.center_top();
    let side = Vec2::new(radius * 0.93, -radius * 0.37);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![tip, center + side, center - Vec2::new(side.x, -side.y)],
        WOUND_DROP,
        Stroke::NONE,
    ));
    ui.painter()
        .circle(center, radius, WOUND_DROP, Stroke::new(0.0, SWATCH_STROKE));
}
