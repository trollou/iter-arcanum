//! Bulle et surlignage du tutoriel (spec #156, Interface). Les éléments de l'écran relèvent leur
//! rectangle pendant le dessin (`mark`) quand l'étape les vise ; la bulle se dessine en dernier,
//! par-dessus tout, avec le voile et le contour doré.

use eframe::egui::{
    self, Color32, CornerRadius, Frame, Id, LayerId, Margin, Order, Pos2, Rect, RichText, Shape,
    Stroke, StrokeKind, Vec2, pos2, vec2,
};

use arcanum_i18n::Catalog;

use crate::{Command, TutorialBubble, TutorialTarget};

const GOLD: Color32 = Color32::from_rgb(0xE8, 0xB8, 0x30);
const FILL: Color32 = Color32::from_rgb(0xFB, 0xF6, 0xE6);
const TEXT: Color32 = Color32::from_rgb(0x2A, 0x24, 0x1A);
const MUTED: Color32 = Color32::from_rgb(0x6A, 0x5A, 0x3A);
/// Spec #156 : environ 360 points de large.
const WIDTH: f32 = 360.0;
/// Écart entre la bulle et sa cible, où se loge la pointe.
const GAP: f32 = 18.0;
/// Marge du voile et du contour autour de la cible.
const HALO: f32 = 4.0;

fn wanted_id() -> Id {
    Id::unique("tutorial_wanted")
}

fn found_id() -> Id {
    Id::unique("tutorial_found")
}

fn size_id() -> Id {
    Id::unique("tutorial_bubble_size")
}

/// Au début de l'image : les cibles de l'étape, aucune encore relevée.
pub(super) fn begin(ctx: &egui::Context, targets: Vec<TutorialTarget>) {
    ctx.data_mut(|data| {
        data.insert_temp(wanted_id(), targets);
        data.insert_temp(found_id(), Vec::<(usize, Rect)>::new());
    });
}

fn bubble_layer() -> LayerId {
    LayerId::new(Order::Tooltip, Id::unique("tutorial_bubble"))
}

/// La couche du dessus en `pos`, sans compter la bulle : elle se déplacera, et ne doit ni cacher sa
/// cible ni masquer la fenêtre qui la cache (issue #490 ; `layer_id_at` rendrait la bulle).
/// Les infobulles, du même ordre qu'elle, ne comptent pas non plus.
fn layer_under_bubble(ctx: &egui::Context, pos: Pos2) -> Option<LayerId> {
    ctx.memory(|memory| {
        memory
            .layer_ids()
            .filter(|layer| {
                layer.order < bubble_layer().order
                    && memory.areas().is_visible(layer)
                    && memory
                        .area_rect(layer.id)
                        .is_some_and(|area| area.contains(pos))
            })
            .last()
    })
}

/// Relève `rect` si l'étape vise `target`.
pub(super) fn mark(ui: &egui::Ui, target: TutorialTarget, rect: Rect) {
    let ctx = ui.ctx();
    // Une cible recouverte par une autre couche (fenêtre ouverte) ne se surligne pas : le clic irait à la fenêtre.
    if layer_under_bubble(ctx, rect.center()).is_some_and(|layer| layer != ui.layer_id()) {
        return;
    }
    ctx.data_mut(|data| {
        let wanted: Vec<TutorialTarget> = data.get_temp(wanted_id()).unwrap_or_default();
        if let Some(rank) = wanted.iter().position(|wanted| *wanted == target) {
            data.get_temp_mut_or_default::<Vec<(usize, Rect)>>(found_id())
                .push((rank, rect));
        }
    });
}

/// Relève le rectangle d'un bouton par sa commande.
pub(super) fn mark_command(ui: &egui::Ui, command: Option<Command>, rect: Rect) {
    if let Some(command) = command {
        mark(ui, TutorialTarget::Button(command), rect);
    }
}

/// La partie visible, dans la zone `board` du plateau, d'un élément qui y est dessiné.
fn on_board(board: Rect, rect: Rect) -> Option<Rect> {
    let visible = rect.intersect(board);
    visible.is_positive().then_some(visible)
}

/// Relève un élément du plateau, s'il est dans sa zone (spec #472, L3).
pub(super) fn mark_on_board(ui: &egui::Ui, board: Rect, target: TutorialTarget, rect: Rect) {
    if let Some(visible) = on_board(board, rect) {
        mark(ui, target, visible);
    }
}

/// Le voile, le contour des cibles relevées et la bulle ; rend la commande cliquée.
pub(super) fn paint(
    ctx: &egui::Context,
    bubble: &TutorialBubble,
    animations: bool,
    catalog: &Catalog,
) -> Option<Command> {
    let screen = ctx.content_rect();
    let found: Vec<(usize, Rect)> = ctx
        .data(|data| data.get_temp(found_id()))
        .unwrap_or_default();
    let pointed = pointed(&found).map(|rect| rect.expand(HALO).intersect(screen));
    let found: Vec<Rect> = found
        .into_iter()
        .map(|(_, rect)| rect.expand(HALO).intersect(screen))
        .collect();
    veil(ctx, screen, &found);
    outline(ctx, &found, animations);
    let size: Vec2 = ctx
        .data(|data| data.get_temp(size_id()))
        .unwrap_or(vec2(WIDTH, 160.0));
    let (rect, tip) = place(screen, size, pointed, &found);
    if let Some((point, base)) = tip {
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("tutorial_tip")));
        painter.add(Shape::convex_polygon(
            vec![base[0], point, base[1]],
            FILL,
            Stroke::new(2.0, GOLD),
        ));
    }
    let mut clicked = None;
    let response = egui::Area::new(bubble_layer().id)
        .order(bubble_layer().order)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(FILL)
                .stroke(Stroke::new(2.0, GOLD))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 24.0);
                    ui.label(RichText::new(&bubble.progress).size(12.0).color(MUTED));
                    ui.add_space(4.0);
                    // Bulle longue : elle défile au-delà de la moitié de l'écran.
                    egui::ScrollArea::vertical()
                        .max_height(screen.height() / 2.0)
                        .show(ui, |ui| {
                            for line in bubble.text.split('\n') {
                                rich_line(ui, line, catalog);
                            }
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let quit = egui::Button::new(
                            RichText::new(&bubble.quit.label).size(13.0).color(MUTED),
                        )
                        .frame(false);
                        if ui.add(quit).clicked() {
                            clicked = Some(bubble.quit.command);
                        }
                        if let Some(next) = &bubble.next {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let button = super::widgets::primary_button(
                                        RichText::new(&next.label).size(14.0),
                                    );
                                    let hint =
                                        crate::hover_text(None, next.shortcut.as_deref(), catalog);
                                    let response = ui.add(button);
                                    let response = match hint {
                                        Some(hint) => response.on_hover_text(hint),
                                        None => response,
                                    };
                                    if response.clicked() {
                                        clicked = Some(next.command);
                                    }
                                },
                            );
                        }
                    });
                });
        })
        .response;
    let measured = response.rect.size();
    if (measured - size).length() > 0.5 {
        ctx.data_mut(|data| data.insert_temp(size_id(), measured));
        ctx.request_repaint();
    }
    clicked
}

/// Spec #472 : la pointe vise la première cible de l'étape ; les autres ne sont que surlignées.
fn pointed(found: &[(usize, Rect)]) -> Option<Rect> {
    let first = found.iter().min_by_key(|(rank, _)| *rank);
    first.map(|(_, rect)| *rect)
}

/// Une ligne de la bulle, mot par mot : icônes, mots de couleur, et l'action à faire en gras.
fn rich_line(ui: &mut egui::Ui, line: &str, catalog: &Catalog) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 3.0);
        for word in crate::bubble_words(line, catalog) {
            super::icons::bubble_word(ui, &word, TEXT, 15.0);
        }
    });
}

/// Le voile : tout l'écran assombri, fenêtres comprises, sauf sur chaque cible.
fn veil(ctx: &egui::Context, screen: Rect, holes: &[Rect]) {
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("tutorial_veil")));
    let shade = Color32::from_black_alpha(130);
    for band in veil_bands(screen, holes) {
        painter.rect_filled(band, 0.0, shade);
    }
}

/// Les rectangles qui couvrent `screen` hors des trous, sans se chevaucher (un voile partiel
/// deux fois peint serait plus sombre) : l'écran coupé en bandes horizontales aux bords des trous,
/// chaque bande remplie entre les trous qui la traversent.
fn veil_bands(screen: Rect, holes: &[Rect]) -> Vec<Rect> {
    let mut edges: Vec<f32> = holes
        .iter()
        .flat_map(|hole| [hole.top(), hole.bottom()])
        .chain([screen.top(), screen.bottom()])
        .filter(|y| (screen.top()..=screen.bottom()).contains(y))
        .collect();
    edges.sort_by(f32::total_cmp);
    edges.dedup();
    let mut bands = Vec::new();
    for pair in edges.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        let mut crossing: Vec<(f32, f32)> = holes
            .iter()
            .filter(|hole| hole.top() < bottom && hole.bottom() > top)
            .map(|hole| (hole.left(), hole.right()))
            .collect();
        crossing.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut x = screen.left();
        for (left, right) in crossing
            .into_iter()
            .chain([(screen.right(), screen.right())])
        {
            if left > x {
                bands.push(Rect::from_min_max(pos2(x, top), pos2(left, bottom)));
            }
            x = x.max(right);
        }
    }
    bands
}

/// Le contour doré de 3 points, qui pulse doucement sauf si les animations sont coupées.
fn outline(ctx: &egui::Context, found: &[Rect], animations: bool) {
    if found.is_empty() {
        return;
    }
    let alpha = if animations {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let time = ctx.input(|input| input.time);
        0.65 + 0.35 * (time * 3.0).sin() as f32
    } else {
        1.0
    };
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("tutorial_outline")));
    for rect in found {
        painter.rect_stroke(
            *rect,
            4.0,
            Stroke::new(3.0, GOLD.gamma_multiply(alpha)),
            StrokeKind::Outside,
        );
    }
}

/// La place de la bulle : au centre sans cible ; sinon du côté qui a la place, sans couvrir une
/// cible (dessous, dessus, à droite, à gauche). Rend aussi la pointe (sommet, base) vers la cible.
fn place(
    screen: Rect,
    size: Vec2,
    target: Option<Rect>,
    found: &[Rect],
) -> (Rect, Option<(Pos2, [Pos2; 2])>) {
    let Some(target) = target else {
        return (Rect::from_center_size(screen.center(), size), None);
    };
    let inside = screen.shrink(8.0);
    // Un bouton dans une cible plus grande (l'effet d'une carte) : la bulle à côté de la grande,
    // la pointe allongée jusqu'au bouton.
    let outer = found
        .iter()
        .copied()
        .find(|rect| *rect != target && rect.expand(8.0).contains_rect(target));
    let clamp_x = |x: f32| x.clamp(inside.left(), (inside.right() - size.x).max(inside.left()));
    let clamp_y = |y: f32| y.clamp(inside.top(), (inside.bottom() - size.y).max(inside.top()));
    let candidates = [
        (
            Side::Below,
            pos2(
                clamp_x(target.center().x - size.x / 2.0),
                target.bottom() + GAP,
            ),
        ),
        (
            Side::Above,
            pos2(
                clamp_x(target.center().x - size.x / 2.0),
                target.top() - GAP - size.y,
            ),
        ),
        (
            Side::Right,
            pos2(
                target.right() + GAP,
                clamp_y(target.center().y - size.y / 2.0),
            ),
        ),
        (
            Side::Left,
            pos2(
                target.left() - GAP - size.x,
                clamp_y(target.center().y - size.y / 2.0),
            ),
        ),
    ];
    let fits = |rect: &Rect| {
        inside.contains_rect(*rect) && found.iter().all(|cible| !cible.intersects(*rect))
    };
    let candidates = match outer {
        // Un bouton rond du plateau : à côté, pour ne cacher ni la figurine ni l'ennemi.
        None if target.width() < 80.0 && (target.width() - target.height()).abs() < 4.0 => {
            let [below, above, right, left] = candidates;
            vec![right, left, below, above]
        }
        None => candidates.to_vec(),
        Some(outer) => {
            let y = clamp_y(target.center().y - size.y / 2.0);
            vec![
                (Side::Right, pos2(outer.right() + GAP, y)),
                (Side::Left, pos2(outer.left() - GAP - size.x, y)),
            ]
        }
    };
    // Puis les mêmes côtés, la bulle glissée le long de la cible pour éviter les autres.
    let mut slid: Vec<(Side, Pos2)> = candidates.clone();
    for step in 1..40 {
        for sign in [-1.0, 1.0] {
            let shift = sign * 20.0 * step as f32;
            for (side, min) in &candidates {
                let moved = match side {
                    Side::Below | Side::Above => pos2(clamp_x(min.x + shift), min.y),
                    _ => pos2(min.x, clamp_y(min.y + shift)),
                };
                let rect = Rect::from_min_size(moved, size);
                let aligned = match side {
                    Side::Below | Side::Above => {
                        rect.x_range().contains(target.center().x - 16.0)
                            && rect.x_range().contains(target.center().x + 16.0)
                    }
                    _ => {
                        rect.y_range().contains(target.center().y - 16.0)
                            && rect.y_range().contains(target.center().y + 16.0)
                    }
                };
                if aligned {
                    slid.push((*side, moved));
                }
            }
        }
    }
    let (side, rect) = slid
        .iter()
        .map(|(side, min)| (*side, Rect::from_min_size(*min, size)))
        .find(|(_, rect)| fits(rect))
        .unwrap_or_else(|| {
            // Rien ne tient : en bas à droite de l'écran, sans pointe.
            let min = inside.right_bottom() - size;
            (Side::None, Rect::from_min_size(min, size))
        });
    (rect, tip(side, rect, target))
}

#[derive(Clone, Copy)]
enum Side {
    Below,
    Above,
    Right,
    Left,
    None,
}

fn tip(side: Side, rect: Rect, target: Rect) -> Option<(Pos2, [Pos2; 2])> {
    let x = target
        .center()
        .x
        .clamp(rect.left() + 16.0, rect.right() - 16.0);
    let y = target
        .center()
        .y
        .clamp(rect.top() + 16.0, rect.bottom() - 16.0);
    Some(match side {
        Side::Below => (
            pos2(x, target.bottom() + 2.0),
            [
                pos2(x - 10.0, rect.top() + 1.0),
                pos2(x + 10.0, rect.top() + 1.0),
            ],
        ),
        Side::Above => (
            pos2(x, target.top() - 2.0),
            [
                pos2(x - 10.0, rect.bottom() - 1.0),
                pos2(x + 10.0, rect.bottom() - 1.0),
            ],
        ),
        Side::Right => (
            pos2(target.right() + 2.0, y),
            [
                pos2(rect.left() + 1.0, y - 10.0),
                pos2(rect.left() + 1.0, y + 10.0),
            ],
        ),
        Side::Left => (
            pos2(target.left() - 2.0, y),
            [
                pos2(rect.right() - 1.0, y - 10.0),
                pos2(rect.right() - 1.0, y + 10.0),
            ],
        ),
        Side::None => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(rects: &[Rect]) -> f32 {
        rects.iter().map(|rect| rect.area()).sum()
    }

    /// Spec #156 : deux cibles éloignées ne laissent pas découvert ce qui les sépare.
    #[test]
    fn veil_leaves_only_the_targets_uncovered() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let card = Rect::from_min_size(pos2(60.0, 80.0), vec2(20.0, 20.0));
        let tile = Rect::from_min_size(pos2(10.0, 0.0), vec2(30.0, 10.0));
        let bands = veil_bands(screen, &[card, tile]);
        assert_eq!(area(&bands), 10_000.0 - 400.0 - 300.0);
        for band in &bands {
            assert!(
                !band.intersect(card).is_positive() && !band.intersect(tile).is_positive(),
                "{band:?}"
            );
        }
    }

    /// Des cibles qui se chevauchent ne laissent ni trou ni double voile.
    #[test]
    fn veil_handles_overlapping_targets() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let a = Rect::from_min_size(pos2(10.0, 10.0), vec2(40.0, 40.0));
        let b = Rect::from_min_size(pos2(30.0, 30.0), vec2(40.0, 40.0));
        let bands = veil_bands(screen, &[a, b]);
        assert_eq!(area(&bands), 10_000.0 - 1600.0 - 1600.0 + 400.0);
    }

    const SCREEN: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(1200.0, 800.0),
    };
    const BUBBLE: Vec2 = vec2(300.0, 200.0);

    /// Spec #472, Interface : la bulle ne couvre aucune cible, même serrée entre deux, et sa
    /// pointe touche la première.
    #[test]
    fn bubble_points_at_the_target_without_covering_any() {
        let target = Rect::from_min_size(pos2(500.0, 300.0), vec2(200.0, 40.0));
        // Dessous et dessus pris au milieu : la bulle glisse le long de la cible.
        let others = [
            Rect::from_min_size(pos2(400.0, 360.0), vec2(180.0, 100.0)),
            Rect::from_min_size(pos2(400.0, 180.0), vec2(700.0, 100.0)),
        ];
        let found = [target, others[0], others[1]];
        let (rect, tip) = place(SCREEN, BUBBLE, Some(target), &found);
        assert!(
            found.iter().all(|cible| !cible.intersects(rect)),
            "{rect:?}"
        );
        let (point, _) = tip.expect("une pointe");
        assert!(target.expand(4.0).contains(point), "{point:?}");
    }

    /// Spec #472, Interface : une cible large ou un grand carré ont la bulle dessous.
    #[test]
    fn bubble_stands_below_a_lone_target() {
        for size in [vec2(200.0, 40.0), vec2(150.0, 150.0)] {
            let target = Rect::from_min_size(pos2(500.0, 300.0), size);
            let (rect, _) = place(SCREEN, BUBBLE, Some(target), &[target]);
            assert!(rect.top() > target.bottom(), "{rect:?}");
        }
    }

    /// Spec #472, Interface : pas de pointe à côté de la cible quand la bulle ne tient que loin.
    #[test]
    fn far_bubble_has_no_tip() {
        let target = Rect::from_min_size(pos2(500.0, 300.0), vec2(100.0, 40.0));
        let found = [
            target,
            Rect::from_min_max(pos2(200.0, 350.0), pos2(850.0, 790.0)),
            Rect::from_min_max(pos2(200.0, 10.0), pos2(850.0, 290.0)),
            Rect::from_min_max(pos2(10.0, 300.0), pos2(490.0, 340.0)),
            Rect::from_min_max(pos2(610.0, 300.0), pos2(1190.0, 340.0)),
        ];
        let (_, tip) = place(SCREEN, BUBBLE, Some(target), &found);
        assert!(tip.is_none(), "{tip:?}");
    }

    /// Spec #472, Modèle : la première cible de l'étape est pointée, pas la première dessinée.
    #[test]
    fn first_target_is_pointed_at() {
        let first = Rect::from_min_size(pos2(500.0, 300.0), vec2(10.0, 10.0));
        let second = Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0));
        let found = [(1, second), (0, first), (2, second)];
        assert_eq!(pointed(&found), Some(first));
    }

    /// Spec #472, Interface : pour un effet de carte, la bulle est à côté de la carte et la pointe
    /// va jusqu'à l'effet.
    #[test]
    fn bubble_stands_beside_the_card_and_points_at_its_effect() {
        let card = Rect::from_min_size(pos2(400.0, 300.0), vec2(180.0, 260.0));
        // L'effet au bas de la carte : sans elle, la bulle irait juste dessous.
        let effect = Rect::from_min_size(pos2(410.0, 515.0), vec2(160.0, 40.0));
        let (rect, tip) = place(SCREEN, BUBBLE, Some(effect), &[effect, card]);
        assert!(rect.left() > card.right(), "{rect:?}");
        assert!(rect.y_range().contains(effect.center().y), "{rect:?}");
        let (point, _) = tip.expect("une pointe");
        assert!(effect.expand(4.0).contains(point), "{point:?}");
    }

    /// Spec #472, L3 : une case sortie du plateau par le joueur n'est pas relevée sur le panneau ;
    /// à cheval, seule sa partie visible l'est.
    #[test]
    fn board_target_stays_inside_the_board() {
        let board = Rect::from_min_size(Pos2::ZERO, vec2(500.0, 400.0));
        let outside = Rect::from_min_size(pos2(520.0, 100.0), vec2(50.0, 50.0));
        assert_eq!(on_board(board, outside), None);
        let across = Rect::from_min_size(pos2(480.0, 100.0), vec2(50.0, 50.0));
        let visible = Rect::from_min_max(pos2(480.0, 100.0), pos2(500.0, 150.0));
        assert_eq!(on_board(board, across), Some(visible));
    }

    /// Spec #472, Interface : pour un bouton rond du plateau, la bulle est à droite ou à gauche.
    #[test]
    fn bubble_stands_beside_a_round_button() {
        let button = Rect::from_center_size(pos2(600.0, 400.0), vec2(40.0, 40.0));
        let (rect, _) = place(SCREEN, BUBBLE, Some(button), &[button]);
        assert!(rect.left() > button.right(), "{rect:?}");
        let button = Rect::from_center_size(pos2(1100.0, 400.0), vec2(40.0, 40.0));
        let (rect, _) = place(SCREEN, BUBBLE, Some(button), &[button]);
        assert!(rect.right() < button.left(), "{rect:?}");
    }

    /// Les cibles relevées quand les couches de `images`, une liste par image, recouvrent la cible.
    fn found_under(images: &[Vec<LayerId>]) -> Vec<(usize, Rect)> {
        found_near(images, pos2(50.0, 50.0))
    }

    fn found_near(images: &[Vec<LayerId>], corner: Pos2) -> Vec<(usize, Rect)> {
        let ctx = egui::Context::default();
        let target = Rect::from_min_size(pos2(100.0, 100.0), vec2(50.0, 20.0));
        for layers in images {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                begin(ui.ctx(), vec![TutorialTarget::Hand, TutorialTarget::Menu]);
                mark(ui, TutorialTarget::Menu, target);
                mark(ui, TutorialTarget::Source, target);
                for layer in layers {
                    egui::Area::new(layer.id)
                        .order(layer.order)
                        .fixed_pos(corner)
                        .show(ui.ctx(), |ui| ui.allocate_space(vec2(200.0, 200.0)));
                }
            });
            output.textures_delta.clear();
        }
        ctx.data(|data| data.get_temp(found_id()))
            .unwrap_or_default()
    }

    fn window_layer() -> LayerId {
        LayerId::new(Order::Middle, Id::unique("window"))
    }

    fn ranks(found: &[(usize, Rect)]) -> Vec<usize> {
        found.iter().map(|(rank, _)| *rank).collect()
    }

    /// Spec #472, L2 : la bulle posée sur sa cible ne la cache pas ; une fenêtre, si.
    #[test]
    fn bubble_never_hides_its_target() {
        // Trois images : egui mesure les zones, puis les place d'après l'image d'avant.
        assert_eq!(ranks(&found_under(&vec![vec![bubble_layer()]; 3])), [1]);
        assert_eq!(found_under(&vec![vec![window_layer()]; 3]), []);
    }

    /// Issue #490 : une infobulle, de passage sous le pointeur, ne cache pas la cible.
    #[test]
    fn tooltip_never_hides_a_target() {
        let tooltip = LayerId::new(Order::Tooltip, Id::unique("tooltip"));
        assert_eq!(ranks(&found_under(&vec![vec![tooltip]; 3])), [1]);
    }

    /// Issue #490 : la bulle posée sur une fenêtre qui cache la cible ne la découvre pas ; sinon
    /// elle va et vient d'une image à l'autre.
    #[test]
    fn bubble_over_a_window_does_not_uncover_the_target() {
        assert_eq!(
            found_under(&vec![vec![window_layer(), bubble_layer()]; 3]),
            []
        );
    }

    /// Issue #490 : une fenêtre fermée ou posée ailleurs ne cache pas la cible sous la bulle.
    #[test]
    fn closed_or_distant_window_hides_nothing() {
        let mut images = vec![vec![window_layer(), bubble_layer()]; 3];
        images.extend(vec![vec![bubble_layer()]; 2]);
        let closed = found_under(&images);
        assert_eq!(ranks(&closed), [1]);
        let distant = found_near(&vec![vec![window_layer()]; 3], pos2(300.0, 300.0));
        assert_eq!(ranks(&distant), [1]);
    }

    /// Issue #493 : la fenêtre des tactiques est une seule cible, des tactiques à « Valider », et la bulle
    /// tient dessous.
    #[test]
    fn bubble_stands_below_the_tactic_window() {
        let catalog =
            Catalog::from_json_str(arcanum_i18n::Language("fr".into()), "{}").expect("catalogue");
        let height = |take: Option<crate::PurchaseButton>| {
            let window = crate::TacticWindow {
                title: "Choisir une tactique".into(),
                slots: vec![None; 6],
                take,
            };
            let ctx = egui::Context::default();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(SCREEN),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    begin(ui.ctx(), vec![TutorialTarget::Tactics]);
                    super::super::windows::tactic_window(ui.ctx(), &window, &catalog);
                });
                output.textures_delta.clear();
            }
            let found: Vec<(usize, Rect)> = ctx
                .data(|data| data.get_temp(found_id()))
                .unwrap_or_default();
            assert_eq!(ranks(&found), [0]);
            let (rect, _) = place(SCREEN, BUBBLE, pointed(&found), &[found[0].1]);
            assert!(rect.top() > found[0].1.bottom(), "{rect:?}");
            found[0].1.height()
        };
        let take = crate::PurchaseButton {
            label: "Valider".into(),
            command: None,
            tooltip: None,
            card: None,
            shortcut: None,
            primary: false,
        };
        assert!(height(Some(take)) > height(None) + 10.0);
    }
}
