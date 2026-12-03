//! Maquette #98 (branche maquette/98-zone-de-jeu, jamais fusionnée) : la zone de jeu en vignettes,
//! le mana posé sur la carte, la carte au survol et le vol de la carte depuis la main.
//! `ARCANUM_MAQUETTE_98=a` (liste de vignettes, par défaut) ou `b` (grille de petites cartes).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::widgets::{card_color, mana_color, rich_text};
use super::window_cards::lone_card;
use super::{IterArcanumApp, Thumbnails};
use crate::PlayedLine;
use crate::screen::PaidMana;

const FLIGHT_SECONDS: f64 = 0.35;
const STRONG_RING: Color32 = Color32::from_rgb(0xE8, 0xC0, 0x4A);
const PIP_STROKE: Color32 = Color32::from_rgb(0x15, 0x15, 0x18);

fn variant_b() -> bool {
    std::env::var("ARCANUM_MAQUETTE_98").is_ok_and(|v| v == "b")
}

impl IterArcanumApp {
    pub(super) fn played_cards(&mut self, ui: &mut egui::Ui, lines: &[PlayedLine]) {
        let thumbnails = self.thumbnails(ui.ctx(), lines.iter().map(|line| line.illustration));
        let now = ui.ctx().input(|input| input.time);
        // Une carte de plus dans la zone : elle part de sa place dans la main.
        if lines.len() < self.played_seen {
            self.played_seen = 0;
        }
        if lines.len() > self.played_seen {
            if let Some(last) = lines.last()
                && let Some(&(_, from)) = self
                    .hand_rects_before
                    .iter()
                    .find(|(card, _)| *card == last.card)
                && self.client.preferences().animations
            {
                self.flight = Some((last.card, from, now));
            }
            self.played_seen = lines.len();
        }
        let mut target = None;
        if variant_b() {
            let width = ui.available_width();
            let gap = 6.0;
            let card_w = ((width - 2.0 * gap) / 3.0).floor();
            for row in lines.chunks(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for line in row {
                        let rect = self.mini_card(ui, line, card_w, &thumbnails);
                        if self.flight.is_some_and(|(card, ..)| card == line.card) {
                            target = Some(rect);
                        }
                    }
                });
            }
        } else {
            for line in lines {
                let rect = self.played_row(ui, line, &thumbnails);
                if self.flight.is_some_and(|(card, ..)| card == line.card) {
                    target = Some(rect);
                }
            }
        }
        self.draw_flight(ui, lines, target, now, &thumbnails);
    }

    /// Variante A : vignette, mana posé dessus, puis le texte de la ligne.
    fn played_row(
        &mut self,
        ui: &mut egui::Ui,
        line: &PlayedLine,
        thumbnails: &Thumbnails,
    ) -> Rect {
        let mut art = Rect::NOTHING;
        let response = ui
            .horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(64.0, 42.0), Sense::hover());
                art = rect;
                if !self.flying(line) {
                    paint_thumbnail(ui, rect, line, thumbnails);
                }
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    let text = rich_text(ui.style(), &line.text, &self.catalog);
                    ui.add(egui::Label::new(text).wrap());
                });
            })
            .response;
        let response = ui.interact(
            response.rect,
            ui.scope_id().with(("played", line.card)),
            Sense::hover(),
        );
        let catalog = &self.catalog;
        response.on_hover_ui(|ui| lone_card(ui, &line.card_view, thumbnails, catalog));
        art
    }

    /// Variante B : petite carte (nom, image, mana posé), l'effet au survol.
    fn mini_card(
        &mut self,
        ui: &mut egui::Ui,
        line: &PlayedLine,
        width: f32,
        thumbnails: &Thumbnails,
    ) -> Rect {
        let art_h = (width * 0.62).round();
        let (rect, response) = ui.allocate_exact_size(vec2(width, art_h + 20.0), Sense::hover());
        let art = Rect::from_min_size(rect.min + vec2(0.0, 18.0), vec2(width, art_h));
        let painter = ui.painter();
        let name = painter.layout_no_wrap(
            line.card_view.name.clone(),
            egui::FontId::proportional(12.0),
            ui.visuals().strong_text_color(),
        );
        painter
            .with_clip_rect(rect)
            .galley(rect.min + vec2(2.0, 1.0), name, Color32::PLACEHOLDER);
        if !self.flying(line) {
            paint_thumbnail(ui, art, line, thumbnails);
        }
        let catalog = &self.catalog;
        response.on_hover_ui(|ui| {
            ui.add(egui::Label::new(rich_text(ui.style(), &line.text, catalog)).wrap());
            lone_card(ui, &line.card_view, thumbnails, catalog);
        });
        art
    }

    fn flying(&self, line: &PlayedLine) -> bool {
        self.flight.is_some_and(|(card, ..)| card == line.card)
    }

    /// La carte en vol de la main vers sa place dans la zone de jeu, au premier plan.
    fn draw_flight(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[PlayedLine],
        target: Option<Rect>,
        now: f64,
        thumbnails: &Thumbnails,
    ) {
        let Some((card, from, start)) = self.flight else {
            return;
        };
        let duration = FLIGHT_SECONDS * self.animation_scale;
        let t = ((now - start) / duration) as f32;
        let (Some(to), Some(line)) = (target, lines.iter().find(|line| line.card == card)) else {
            self.flight = None;
            return;
        };
        if t >= 1.0 {
            self.flight = None;
            ui.ctx().request_repaint();
            return;
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let lerp = |a: Pos2, b: Pos2| a + (b - a) * ease;
        let rect = Rect::from_min_max(lerp(from.min, to.min), lerp(from.max, to.max));
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("flight"),
        ));
        painter.rect_filled(rect.expand(3.0), 6.0, Color32::from_black_alpha(90));
        paint_on(&painter, rect, line, thumbnails);
        ui.ctx().request_repaint();
    }
}

fn paint_thumbnail(ui: &egui::Ui, rect: Rect, line: &PlayedLine, thumbnails: &Thumbnails) {
    paint_on(ui.painter(), rect, line, thumbnails);
}

fn paint_on(painter: &egui::Painter, rect: Rect, line: &PlayedLine, thumbnails: &Thumbnails) {
    let tint = if line.sideways {
        Color32::from_gray(110)
    } else {
        Color32::WHITE
    };
    match thumbnails.get(&line.illustration) {
        Some(texture) => {
            let uv = crate::band_uv(rect.width(), rect.height(), texture.size.x, texture.size.y);
            painter.image(
                texture.id,
                rect,
                Rect::from_min_max(pos2(uv.left, uv.top), pos2(uv.right, uv.bottom)),
                tint,
            );
        }
        None => {
            painter.rect_filled(rect, 4.0, Color32::from_gray(60));
        }
    }
    // Liseré de la couleur de la carte ; un second, doré, pour le renforcé.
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
    if line.sideways {
        // Carte « de côté » : un bandeau en travers.
        let band = Rect::from_center_size(rect.center(), vec2(rect.width(), 10.0));
        painter.rect_filled(band, 0.0, Color32::from_black_alpha(160));
        // Deux cartes en travers, signe de la carte jouée de côté.
        let _ = band;
    }
    if let Some((kind, color)) = line.mana {
        let size = (rect.height() * 0.36).clamp(12.0, 20.0);
        let center = rect.right_bottom() - Vec2::splat(size * 0.5 + 3.0);
        let fill = mana_color(color);
        let stroke = Stroke::new(1.5, PIP_STROKE);
        match kind {
            PaidMana::Die => {
                let die = Rect::from_center_size(center, Vec2::splat(size));
                painter.rect(die, 3.0, fill, stroke, StrokeKind::Middle);
                painter.circle_filled(center, size * 0.12, PIP_STROKE);
            }
            PaidMana::Crystal => {
                let h = size * 0.6;
                let w = size * 0.4;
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
            PaidMana::Token => {
                painter.circle(center, size * 0.5, fill, stroke);
            }
        }
    }
}
