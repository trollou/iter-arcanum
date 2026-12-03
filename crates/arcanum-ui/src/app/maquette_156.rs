//! MAQUETTE de l'issue #156 (branche maquette/156-tutoriel-guide, jamais fusionnée) : la bulle
//! du tutoriel et le surlignage de sa cible, choisis par `ARCANUM_MAQUETTE_156` (`b1`, `1_3`
//! ou `1_5`). Textes en dur : maquette seulement. Le formulaire de nouvelle partie est
//! préréglé sur la partie du tutoriel (Tovak, graine 4, sans joueur fantôme).

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, Shape, Stroke, StrokeKind, vec2,
};

const GOLD: Color32 = Color32::from_rgb(0xE8, 0xB8, 0x30);
const FILL: Color32 = Color32::from_rgb(0xFB, 0xF6, 0xE6);
const TEXT: Color32 = Color32::from_rgb(0x2A, 0x24, 0x1A);
const WIDTH: f32 = 360.0;

pub(crate) fn mode() -> String {
    std::env::var("ARCANUM_MAQUETTE_156").unwrap_or_default()
}

fn target_id() -> Id {
    Id::unique("maquette_156_target")
}

/// La cible de l'étape, relevée pendant le dessin : un polygone à l'écran.
pub(super) fn record(ctx: &egui::Context, outline: Vec<Pos2>) {
    ctx.data_mut(|data| data.insert_temp(target_id(), outline));
}

fn rect_outline(rect: Rect) -> Vec<Pos2> {
    vec![
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

pub(super) fn record_rect(ctx: &egui::Context, rect: Rect) {
    record(ctx, rect_outline(rect));
}

struct Step {
    progress: &'static str,
    text: &'static str,
    next: bool,
}

fn step(mode: &str) -> Option<Step> {
    Some(match mode {
        "b1" => Step {
            progress: "Tutoriel : 1/35",
            text: "Vous êtes un Mage Knight envoyé en reconnaissance. Explorez la région jusqu'à trouver une cité, et gagnez de la gloire en chemin. La partie se joue en manches de Jour et de Nuit, faites de plusieurs tours.",
            next: true,
        },
        "1_3" => Step {
            progress: "Tutoriel : 5/35",
            text: "Chaque tour, vous pouvez prendre un dé de la Source comme mana de sa couleur. Jouez Endurance renforcée avec le dé bleu : Mouvement 4.",
            next: false,
        },
        "1_5" => Step {
            progress: "Tutoriel : 7/35",
            text: "Jouez l'autre Endurance (Mouvement 2), puis allez au village. Chaque case coûte le prix de son terrain : 2 pour une plaine. Ce chemin évite les Chevaucheurs de loups.",
            next: false,
        },
        "2_5" => Step {
            progress: "Tutoriel : 17/35",
            text: "Parez leur attaque, sinon vous prendrez des Blessures. Ils sont vifs : il faut une parade double, 6 au lieu de 3.",
            next: false,
        },
        _ => return None,
    })
}

/// Dessine le surlignage puis la bulle, par-dessus tout l'écran.
pub(super) fn paint(ctx: &egui::Context) {
    let Some(step) = step(&mode()) else {
        return;
    };
    let screen = ctx.content_rect();
    let target: Option<Vec<Pos2>> = ctx.data(|data| data.get_temp(target_id()));
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("m156")));
    let time = ctx.input(|input| input.time);
    let pulse = 0.5 + 0.5 * (time * 3.0).sin() as f32;
    ctx.request_repaint();
    let anchor = target.as_ref().map(|outline| {
        let rect = Rect::from_points(outline);
        painter.add(Shape::closed_line(
            outline.clone(),
            Stroke::new(3.0 + 2.0 * pulse, GOLD.gamma_multiply(0.6 + 0.4 * pulse)),
        ));
        rect
    });
    // La bulle : au-dessus de la cible si elle est en bas de l'écran, sinon à droite ; au
    // centre sans cible.
    let galley = painter.layout(
        step.text.to_owned(),
        FontId::proportional(15.0),
        TEXT,
        WIDTH - 24.0,
    );
    let height = galley.size().y + 24.0 + 22.0 + 34.0;
    let size = vec2(WIDTH, height);
    if anchor.is_none() {
        // Sans cible : un voile sur l'écran, la bulle au centre.
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(140));
    }
    let (rect, tip) = match anchor {
        None => (Rect::from_center_size(screen.center(), size), None),
        Some(target) if target.top() > screen.center().y => {
            let min = Pos2::new(
                (target.center().x - WIDTH / 2.0)
                    .clamp(screen.left() + 8.0, screen.right() - WIDTH - 8.0),
                target.top() - height - 18.0,
            );
            (
                Rect::from_min_size(min, size),
                Some((Pos2::new(target.center().x, target.top() - 4.0), true)),
            )
        }
        Some(target) => {
            let min = Pos2::new(target.right() + 24.0, target.center().y - height / 2.0);
            (
                Rect::from_min_size(min, size),
                Some((Pos2::new(target.right() + 4.0, target.center().y), false)),
            )
        }
    };
    if let Some((point, below)) = tip {
        let base = if below {
            let x = point.x.clamp(rect.left() + 16.0, rect.right() - 16.0);
            [
                Pos2::new(x - 10.0, rect.bottom() - 1.0),
                Pos2::new(x + 10.0, rect.bottom() - 1.0),
            ]
        } else {
            let y = point.y.clamp(rect.top() + 16.0, rect.bottom() - 16.0);
            [
                Pos2::new(rect.left() + 1.0, y - 10.0),
                Pos2::new(rect.left() + 1.0, y + 10.0),
            ]
        };
        painter.add(Shape::convex_polygon(
            vec![base[0], point, base[1]],
            FILL,
            Stroke::new(2.0, GOLD),
        ));
    }
    painter.rect(rect, 8.0, FILL, Stroke::new(2.0, GOLD), StrokeKind::Inside);
    painter.text(
        rect.left_top() + vec2(12.0, 10.0),
        Align2::LEFT_TOP,
        step.progress,
        FontId::proportional(12.0),
        TEXT.gamma_multiply(0.6),
    );
    painter.galley(rect.left_top() + vec2(12.0, 30.0), galley, TEXT);
    let bottom = rect.bottom() - 20.0;
    painter.text(
        Pos2::new(rect.left() + 12.0, bottom),
        Align2::LEFT_CENTER,
        "Quitter le tutoriel",
        FontId::proportional(13.0),
        Color32::from_rgb(0x6A, 0x5A, 0x3A),
    );
    if step.next {
        let button =
            Rect::from_center_size(Pos2::new(rect.right() - 52.0, bottom), vec2(80.0, 26.0));
        painter.rect(button, 5.0, GOLD, Stroke::NONE, StrokeKind::Inside);
        painter.text(
            button.center(),
            Align2::CENTER_CENTER,
            "Suivant",
            FontId::proportional(14.0),
            TEXT,
        );
    }
}
