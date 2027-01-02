//! Dessin du détail d'une partie du tableau des scores (spec #307, D4) : les joueurs en colonnes sous
//! leur médaillon, le vainqueur sur fond doré, le total en bas ; à droite, le bloc « Conquête » du
//! solo et de la coopération. Tout le texte vient de `ScoreDetail`.

use arcanum_core::Hero;
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2,
};

use crate::{DetailCell, DetailColumn, DetailConquest, DetailRow, ImagePaint, ScoreDetail};

/// Médaillon d'un héros en tête de sa colonne.
pub(super) const MEDALLION: f32 = 36.0;
/// Les médaillons déjà convertis, un par héros.
pub(super) type Portraits = [(Hero, ImagePaint); 4];

const PADDING: f32 = 14.0;
/// Une ligne au-dessus du tableau : le fantôme, les options des cités.
const TOP_LINE: f32 = 22.0;
const HEAD: f32 = 54.0;
const LINE: f32 = 22.0;
/// Ce qu'ajoute une note écrite sous les points.
const NOTE_LINE: f32 = 14.0;
const TOTAL_LINE: f32 = 36.0;
const LABEL_WIDTH: f32 = 150.0;
/// Une colonne prend la place disponible entre ces bornes ; au-dessous, le détail défile.
const COLUMN_WIDTH: std::ops::RangeInclusive<f32> = 206.0..=236.0;
/// Le blanc à droite d'une colonne.
const COLUMN_GAP: f32 = 16.0;
const CONQUEST_WIDTH: f32 = 306.0;
const CONQUEST_GAP: f32 = 24.0;
const CONQUEST_HEAD: f32 = 34.0;
/// Le bord droit des points dans leur colonne : ils s'alignent sous le médaillon.
const POINTS_RIGHT: f32 = 40.0;

const PANEL: Color32 = Color32::from_rgb(0x20, 0x21, 0x24);
const BLOCK: Color32 = Color32::from_rgb(0x2A, 0x2B, 0x2F);
const RULE: Color32 = Color32::from_rgb(0x3A, 0x3B, 0x40);
const GOLD: Color32 = Color32::from_rgb(0xE0, 0xB6, 0x4A);
const STRONG: Color32 = Color32::from_rgb(0xF2, 0xEE, 0xE4);
const BODY: Color32 = Color32::from_rgb(0xD0, 0xCC, 0xC2);
const MUTED: Color32 = Color32::from_rgb(0x97, 0x95, 0x90);

/// Hauteur du détail, marges comprises : elle ne dépend que du nombre de lignes.
pub(super) fn height(detail: &ScoreDetail) -> f32 {
    let table = if detail.columns.is_empty() {
        0.0
    } else {
        HEAD + rows_height(detail) + TOTAL_LINE
    };
    8.0 + 2.0 * PADDING + top_height(detail) + table
}

/// Le joueur fantôme (spec #307), puis les options des cités (spec #438) ; ou, sans tableau, où chaque
/// joueur a fini (spec #439).
fn top_lines(detail: &ScoreDetail) -> impl Iterator<Item = &String> {
    detail
        .places
        .iter()
        .chain(&detail.dummy)
        .chain(&detail.cities)
}

fn top_height(detail: &ScoreDetail) -> f32 {
    top_lines(detail).count() as f32 * TOP_LINE
}

fn rows_height(detail: &ScoreDetail) -> f32 {
    detail.rows.iter().map(row_height).sum()
}

/// Une ligne à titre et à note (les cités) met ses notes dessous : à côté, elles déborderaient.
fn note_below(row: &DetailRow) -> bool {
    row.cells
        .iter()
        .any(|cell| cell.title.is_some() && cell.note.is_some())
}

fn row_height(row: &DetailRow) -> f32 {
    LINE + if note_below(row) { NOTE_LINE } else { 0.0 }
}

/// Le détail dans `rect`, visible dans `clip` ; trop large, il défile horizontalement.
pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    clip: Rect,
    detail: &ScoreDetail,
    portraits: &Portraits,
) {
    // Hors du flux : le tableau a déjà réservé la place.
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(PADDING)));
    ui.set_clip_rect(clip);
    ui.painter().rect_filled(rect, 6.0, PANEL);
    ui.painter()
        .rect_stroke(rect, 6.0, Stroke::new(1.0, RULE), StrokeKind::Inside);
    egui::ScrollArea::horizontal()
        .id_salt("detail-des-scores")
        .show(&mut ui, |ui| {
            let count = detail.columns.len().max(1) as f32;
            let conquest = detail
                .conquest
                .as_ref()
                .map_or(0.0, |_| CONQUEST_WIDTH + CONQUEST_GAP);
            let free = ui.available_width() - LABEL_WIDTH - conquest;
            let column_width = (free / count).clamp(*COLUMN_WIDTH.start(), *COLUMN_WIDTH.end());
            let size = vec2(
                LABEL_WIDTH + count * column_width + conquest,
                rect.height() - 2.0 * PADDING,
            );
            let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let head_top = area.top() + top_height(detail);
            Sheet {
                painter: ui.painter(),
                detail,
                area,
                column_width,
                head_top,
                rows_top: head_top + HEAD,
                total_top: head_top + HEAD + rows_height(detail),
            }
            .paint(portraits);
        });
}

/// Le détail et la place de ses parties.
struct Sheet<'a> {
    painter: &'a Painter,
    detail: &'a ScoreDetail,
    area: Rect,
    column_width: f32,
    head_top: f32,
    rows_top: f32,
    total_top: f32,
}

impl Sheet<'_> {
    fn paint(&self, portraits: &Portraits) {
        for (index, line) in top_lines(self.detail).enumerate() {
            let at = self.area.left_top() + vec2(0.0, index as f32 * TOP_LINE);
            let (size, ink) = if index < self.detail.places.len() {
                (13.5, BODY)
            } else {
                (12.5, MUTED)
            };
            self.text(at, Align2::LEFT_TOP, line, size, ink);
        }
        if self.detail.columns.is_empty() {
            return;
        }
        for (index, column) in self.detail.columns.iter().enumerate() {
            if column.winner {
                self.winner_band(index);
            }
            self.head(self.left(index), column, portraits);
        }
        self.rows();
        self.totals();
        if let Some(conquest) = &self.detail.conquest {
            self.conquest(conquest);
        }
    }

    fn text(&self, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
        self.painter
            .text(pos, align, text, FontId::proportional(size), color);
    }

    /// Le bord gauche de la colonne `index` ; celle d'après la dernière : la fin du tableau.
    fn left(&self, index: usize) -> f32 {
        self.area.left() + LABEL_WIDTH + index as f32 * self.column_width
    }

    fn right(&self) -> f32 {
        self.left(self.detail.columns.len())
    }

    fn rule(&self, y: f32, stroke: Stroke) {
        self.painter
            .hline(self.area.left()..=self.right() - COLUMN_GAP, y, stroke);
    }

    fn winner_band(&self, index: usize) {
        let left = self.left(index);
        let band = Rect::from_min_max(
            pos2(left - 8.0, self.head_top - 4.0),
            pos2(
                left + self.column_width - COLUMN_GAP,
                self.total_top + TOTAL_LINE,
            ),
        );
        self.painter
            .rect_filled(band, 6.0, GOLD.gamma_multiply(0.10));
        let stroke = Stroke::new(1.0, GOLD.gamma_multiply(0.45));
        self.painter
            .rect_stroke(band, 6.0, stroke, StrokeKind::Inside);
    }

    /// Le médaillon, la place en pastille, le nom, et dessous le héros et le niveau.
    fn head(&self, left: f32, column: &DetailColumn, portraits: &Portraits) {
        let medallion =
            Rect::from_min_size(pos2(left, self.head_top + 2.0), Vec2::splat(MEDALLION));
        self.medallion(medallion, column, portraits);
        if let Some(rank) = column.rank {
            let center = medallion.right_bottom() - vec2(3.0, 3.0);
            let (fill, ink) = if column.winner {
                (GOLD, PANEL)
            } else {
                (BLOCK, BODY)
            };
            self.painter
                .circle(center, 8.5, fill, Stroke::new(1.5, PANEL));
            self.text(center, Align2::CENTER_CENTER, &rank.to_string(), 11.5, ink);
        }
        let x = medallion.right() + 10.0;
        let ink = if column.winner { GOLD } else { STRONG };
        if column.subtitle.is_empty() {
            let at = pos2(x, medallion.center().y);
            self.text(at, Align2::LEFT_CENTER, &column.name, 15.0, ink);
        } else {
            let name = pos2(x, self.head_top + 2.0);
            self.text(name, Align2::LEFT_TOP, &column.name, 15.0, ink);
            let subtitle = pos2(x, self.head_top + 22.0);
            self.text(subtitle, Align2::LEFT_TOP, &column.subtitle, 12.0, MUTED);
        }
    }

    /// Le portrait du héros ; l'équipe a son initiale cerclée d'or.
    fn medallion(&self, rect: Rect, column: &DetailColumn, portraits: &Portraits) {
        let portrait = portraits
            .iter()
            .find(|(hero, _)| column.hero == Some(*hero))
            .map(|(_, paint)| paint);
        let radius = MEDALLION / 2.0;
        match portrait {
            Some(ImagePaint::Texture(texture)) => {
                self.painter
                    .image(*texture, rect, super::full_uv(), Color32::WHITE);
            }
            Some(ImagePaint::Fallback(color) | ImagePaint::Pending(color)) => {
                self.painter.circle_filled(rect.center(), radius, *color);
            }
            None => {
                self.painter.circle_filled(rect.center(), radius, BLOCK);
                self.painter
                    .circle_stroke(rect.center(), radius - 1.0, Stroke::new(2.0, GOLD));
                let initial: String = column.name.chars().take(1).collect();
                self.text(rect.center(), Align2::CENTER_CENTER, &initial, 17.0, GOLD);
            }
        }
    }

    fn rows(&self) {
        let mut top = self.rows_top;
        for (index, row) in self.detail.rows.iter().enumerate() {
            if index > 0 {
                self.rule(top, Stroke::new(1.0, RULE.gamma_multiply(0.6)));
            }
            let y = top + LINE / 2.0;
            let label = pos2(self.area.left(), y);
            self.text(label, Align2::LEFT_CENTER, &row.label, 13.5, BODY);
            for (column, cell) in row.cells.iter().enumerate() {
                self.cell(
                    pos2(self.left(column) + POINTS_RIGHT, y),
                    cell,
                    note_below(row),
                );
            }
            top += row_height(row);
        }
    }

    /// Les points finissent en `at` ; à droite, le titre en pastille dorée et la note.
    fn cell(&self, at: Pos2, cell: &DetailCell, note_below: bool) {
        let ink = points_ink(&cell.points);
        self.text(at, Align2::RIGHT_CENTER, &cell.points, 13.5, ink);
        let mut next = at + vec2(10.0, 0.0);
        if let Some(title) = &cell.title {
            let font = FontId::proportional(11.0);
            let galley = self.painter.layout_no_wrap(title.clone(), font, GOLD);
            let size = vec2(galley.size().x + 12.0, 16.0);
            let chip = Rect::from_min_size(next - vec2(0.0, 8.0), size);
            self.painter
                .rect_filled(chip, 8.0, GOLD.gamma_multiply(0.18));
            self.painter
                .galley(chip.center() - galley.size() / 2.0, galley, GOLD);
            next.x = chip.right() + 8.0;
        }
        if let Some(note) = &cell.note {
            let pos = if note_below {
                at + vec2(10.0, 16.0)
            } else {
                next
            };
            self.text(pos, Align2::LEFT_CENTER, note, 11.5, MUTED);
        }
    }

    fn totals(&self) {
        self.rule(self.total_top, Stroke::new(1.5, GOLD.gamma_multiply(0.6)));
        let y = self.total_top + TOTAL_LINE / 2.0;
        let label = pos2(self.area.left(), y);
        self.text(
            label,
            Align2::LEFT_CENTER,
            &self.detail.total_label,
            15.0,
            STRONG,
        );
        for (index, (column, total)) in self
            .detail
            .columns
            .iter()
            .zip(&self.detail.totals)
            .enumerate()
        {
            let ink = if column.winner { GOLD } else { STRONG };
            let at = pos2(self.left(index) + POINTS_RIGHT, y);
            self.text(at, Align2::RIGHT_CENTER, total, 19.0, ink);
        }
    }

    fn conquest(&self, conquest: &DetailConquest) {
        let block = Rect::from_min_size(
            pos2(self.right() + 8.0, self.rows_top - CONQUEST_HEAD),
            vec2(
                CONQUEST_WIDTH,
                CONQUEST_HEAD + conquest.lines.len() as f32 * LINE + 8.0,
            ),
        );
        self.painter.rect_filled(block, 6.0, BLOCK);
        let title = block.min + vec2(12.0, 9.0);
        self.text(title, Align2::LEFT_TOP, &conquest.title, 14.0, GOLD);
        for (index, (label, points)) in conquest.lines.iter().enumerate() {
            let y = block.top() + CONQUEST_HEAD + (index as f32 + 0.5) * LINE;
            let left = pos2(block.left() + 12.0, y);
            self.text(left, Align2::LEFT_CENTER, label, 13.0, BODY);
            let right = pos2(block.right() - 12.0, y);
            self.text(
                right,
                Align2::RIGHT_CENTER,
                points,
                13.5,
                points_ink(points),
            );
        }
    }
}

/// Les zéros sont atténués.
fn points_ink(points: &str) -> Color32 {
    if points == "0" { MUTED } else { STRONG }
}
