//! La zone de jeu en miniatures (spec #98) : la carte jouée, le mana posé dessus, la carte
//! entière au survol, et son vol depuis la main.

use eframe::egui::{
    self, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureId, Vec2, pos2, vec2,
};

use arcanum_core::ManaColor;

use super::icons::CardIcons;
use super::widgets::{card_color, mana_color, rich_text};
use super::window_cards::lone_card;
use super::{IterArcanumApp, Thumbnails};
use crate::{
    CardFlight, GameScreen, Icon, PaidMana, PlayedLine, card_flight, crystal_image,
    flight_progress, token_image,
};

/// La miniature, recadrée au centre comme la bande des cartes (spec #9).
const THUMBNAIL: Vec2 = vec2(64.0, 42.0);
/// Le second liseré d'une carte renforcée.
const STRONG_RING: Color32 = Color32::from_rgb(0xE8, 0xC0, 0x4A);
const PIP_STROKE: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);
/// Le repère que remplace l'icône du mana posé (`play_area.line_strong`).
const MANA_MARK: &str = "[[mana]]";
/// L'icône « jouée de côté », au centre de la miniature (Q1).
const SIDEWAYS_ICON: f32 = 22.0;

impl IterArcanumApp {
    /// Les cartes de la zone de jeu, une ligne chacune : miniature puis texte replié.
    pub(super) fn played_cards(&mut self, ui: &mut egui::Ui, screen: &GameScreen) {
        let lines = &screen.play_area;
        let thumbnails = self.thumbnails(ui.ctx(), lines.iter().map(|line| line.illustration));
        let now = ui.ctx().input(|input| input.time);
        let played: Vec<_> = lines.iter().map(|line| line.card).collect();
        if played != self.played_seen {
            let animations = self.client.preferences().animations;
            let mut started = card_flight(
                &self.played_seen,
                &played,
                &self.hand_rects_before,
                animations,
                now,
            );
            if started.is_some() {
                self.flight_scale = self.animation_scale;
            }
            // Spec #200 (C15, C19) : la carte jouée par l'ordinateur vole de sa main masquée, à
            // son tour dans son coup et à sa vitesse.
            if started.is_none()
                && animations
                && played.len() > self.played_seen.len()
                && let Some(&card) = played.last()
                && let Some((from, start, scale)) = self.ai_card_flight(screen, card, now)
            {
                started = Some(CardFlight { card, from, start });
                self.flight_scale = scale;
            }
            // Une carte reprise (spec 024) arrête le vol en cours.
            self.flight = started.or(self.flight.filter(|flight| played.contains(&flight.card)));
            self.played_seen = played;
        }
        let progress = self
            .flight
            .and_then(|flight| flight_progress(&flight, now, self.flight_scale));
        if progress.is_none() {
            self.flight = None;
        }
        let flying = self.flight.map(|flight| flight.card);
        let icons: Vec<Option<TextureId>> = lines
            .iter()
            .map(|line| {
                line.sideways?;
                // L'icône « jouée de côté » de la main (spec 071), pas celle de l'effet (Mathieu).
                self.icon_texture(ui, Icon::Sideways.image(), SIDEWAYS_ICON)
            })
            .collect();
        let mut target = None;
        for (line, icon) in lines.iter().zip(&icons) {
            let hidden = flying == Some(line.card);
            let rect = self.played_row(ui, line, *icon, hidden, &thumbnails);
            if hidden {
                target = Some(rect);
            }
        }
        if let (Some(flight), Some(t), Some(to)) = (self.flight, progress, target)
            && let Some((line, icon)) = lines
                .iter()
                .zip(&icons)
                .find(|(line, _)| line.card == flight.card)
        {
            let lerp = |a: Pos2, b: Pos2| a + (b - a) * t;
            let rect =
                Rect::from_min_max(lerp(flight.from.min, to.min), lerp(flight.from.max, to.max));
            // Au premier plan, par-dessus la main et les panneaux.
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("card_flight"),
            ));
            painter.rect_filled(rect.expand(3.0), 6.0, Color32::from_black_alpha(90));
            paint_thumbnail(&painter, rect, line, *icon, &thumbnails);
            ui.ctx().request_repaint();
        }
    }

    /// Spec #313 (C21) : des cartes jouées en miniatures, sans vol : la fenêtre du tour précédent.
    pub(super) fn played_lines(&mut self, ui: &mut egui::Ui, lines: &[PlayedLine]) {
        let thumbnails = self.thumbnails(ui.ctx(), lines.iter().map(|line| line.illustration));
        for line in lines {
            let icon = line
                .sideways
                .and_then(|_| self.icon_texture(ui, Icon::Sideways.image(), SIDEWAYS_ICON));
            self.played_row(ui, line, icon, false, &thumbnails);
        }
    }

    /// Une ligne : la miniature (cachée pendant son vol), puis le texte ; la carte entière au
    /// survol de l'une ou de l'autre (C9, Q4). Rend la place de la miniature.
    fn played_row(
        &mut self,
        ui: &mut egui::Ui,
        line: &PlayedLine,
        icon: Option<TextureId>,
        hidden: bool,
        thumbnails: &Thumbnails,
    ) -> Rect {
        let mut art = Rect::NOTHING;
        // Ligne repliée : une ligne longue ne doit pas élargir le panneau (L5).
        let row = ui
            .horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(THUMBNAIL, Sense::hover());
                art = rect;
                if !hidden {
                    paint_thumbnail(ui.painter(), rect, line, icon, thumbnails);
                }
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    line_text(ui, line, &self.catalog);
                });
            })
            .response;
        let hover = ui.interact(
            row.rect,
            ui.scope_id().with(("played_card", line.card)),
            Sense::hover(),
        );
        let catalog = &self.catalog;
        hover.on_hover_ui(|ui| lone_card(ui, &line.card_view, thumbnails, catalog));
        art
    }
}

/// Le texte de la ligne ; à la place du repère `[[mana]]`, l'icône du mana posé (spec #473).
fn line_text(ui: &mut egui::Ui, line: &PlayedLine, catalog: &arcanum_i18n::Catalog) {
    let Some((before, after)) = line.text.split_once(MANA_MARK) else {
        let text = rich_text(ui.style(), &line.text, catalog);
        ui.add(egui::Label::new(text).wrap());
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let text = rich_text(ui.style(), before, catalog);
        ui.add(egui::Label::new(text).wrap());
        let size = ui.text_style_height(&egui::TextStyle::Body);
        for &(kind, color) in &line.mana {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            paint_mana(ui.painter(), rect.center(), size * 0.8, kind, color, false);
        }
        let text = rich_text(ui.style(), after, catalog);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// La miniature : l'illustration, le liseré de la couleur de la carte, le liseré doré du
/// renforcé, l'icône « jouée de côté », et le mana posé en bas à droite.
fn paint_thumbnail(
    painter: &egui::Painter,
    rect: Rect,
    line: &PlayedLine,
    icon: Option<TextureId>,
    thumbnails: &Thumbnails,
) {
    match thumbnails.get(&line.illustration) {
        Some(texture) => {
            let uv = crate::band_uv(rect.width(), rect.height(), texture.size.x, texture.size.y);
            painter.image(
                texture.id,
                rect,
                Rect::from_min_max(pos2(uv.left, uv.top), pos2(uv.right, uv.bottom)),
                Color32::WHITE,
            );
        }
        None => {
            painter.rect_filled(rect, 4.0, Color32::from_gray(60));
        }
    }
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(2.0, card_color(line.color)),
        StrokeKind::Inside,
    );
    if line.strong {
        painter.rect_stroke(
            rect.expand(1.5),
            5.0,
            Stroke::new(1.5, STRONG_RING),
            StrokeKind::Outside,
        );
    }
    if let Some(icon) = icon {
        painter.circle_filled(
            rect.center(),
            SIDEWAYS_ICON * 0.5 + 3.0,
            Color32::from_black_alpha(170),
        );
        let place = Rect::from_center_size(rect.center(), Vec2::splat(SIDEWAYS_ICON));
        painter.image(
            icon,
            place,
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let size = (rect.height() * 0.36).clamp(10.0, 18.0);
    for (index, &(kind, color)) in line.mana.iter().rev().enumerate() {
        let offset = index as f32 * (size + 2.0);
        let center = rect.right_bottom() - vec2(size * 0.5 + 3.0 + offset, size * 0.5 + 3.0);
        paint_mana(painter, center, size, kind, color, true);
    }
}

/// Un mana posé : carré pour un dé, l'image du cristal ou du jeton (spec #473) ; sans fichier, un
/// losange ou un rond cerclé.
fn paint_mana(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    kind: PaidMana,
    color: ManaColor,
    backed: bool,
) {
    let fill = mana_color(color);
    let stroke = Stroke::new(1.5, PIP_STROKE);
    // Spec #473 : le cristal et le jeton, dessinés comme dans l'inventaire et la zone de jeu.
    let image = match (kind, color) {
        (PaidMana::Token, _) => Some(token_image(color)),
        (PaidMana::Crystal, ManaColor::Basic(color)) => Some(crystal_image(color)),
        _ => None,
    };
    if let Some(texture) = image.and_then(|image| CardIcons::read(painter.ctx()).get(image)) {
        let place = Rect::from_center_size(center, Vec2::splat(size * 1.25));
        if backed {
            painter.circle_filled(center, size * 0.66, Color32::from_black_alpha(170));
        }
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        painter.image(texture, place, uv, Color32::WHITE);
        return;
    }
    match kind {
        PaidMana::Die => {
            let die = Rect::from_center_size(center, Vec2::splat(size));
            painter.rect(die, 3.0, fill, stroke, StrokeKind::Middle);
            painter.circle_filled(center, size * 0.12, PIP_STROKE);
        }
        PaidMana::Token => {
            painter.circle(center, size * 0.5, fill, stroke);
            painter.circle_stroke(center, size * 0.3, Stroke::new(1.0, PIP_STROKE));
        }
        PaidMana::Crystal => {
            let (h, w) = (size * 0.6, size * 0.4);
            painter.add(Shape::convex_polygon(
                vec![
                    center + vec2(0.0, -h),
                    center + vec2(w, 0.0),
                    center + vec2(0.0, h),
                    center + vec2(-w, 0.0),
                ],
                fill,
                stroke,
            ));
        }
    }
}
