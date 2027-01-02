//! Spec #531 : les petites créatures des cases vides. Repère d'une scène : 200 unités pour un rayon de
//! case, le centre de la case en (0, 0), le sol déjà écrasé par la vue.

use std::f64::consts::{PI, TAU};

use arcanum_core::{Hex, Map, Terrain, TilePosition};
use eframe::egui::{Color32, Rect, pos2};

use super::hero_pose::Affine;
use super::scene::{HexScene, LIP, RING, ScenePart, Sprite, chance, disc, ease, hex_seed, spot};

/// Une paire de tuiles fait sortir une créature toutes les 5 s (D2).
pub const CRITTER_PERIOD: f64 = 5.0;

/// Le cadre du décor de relief, que la scène partage avec lui.
const CANVAS: Rect = Rect {
    min: pos2(-180.0, -300.0),
    max: pos2(180.0, 180.0),
};

const BIRD: Sprite = Sprite::new("critter/bird", "body", [-27.0, -17.0, 58.0, 28.0]);
const BIRD_WING: Sprite = Sprite::new("critter/bird", "wing", [-10.0, -25.0, 20.0, 28.0]);
const SCORPION_TAIL: Sprite = Sprite::new("critter/scorpion", "tail", [-4.0, -55.0, 42.0, 54.0]);
const SCORPION: Sprite = Sprite::new("critter/scorpion", "body", [-30.0, -21.0, 60.0, 40.0]);
const CLAW_UPPER: Sprite = Sprite::new("critter/scorpion", "claw-upper", [-6.0, -14.0, 22.0, 18.0]);
const CLAW_LOWER: Sprite = Sprite::new("critter/scorpion", "claw-lower", [-6.0, -4.0, 22.0, 13.0]);
const SCORPION_PUPILS: Sprite = Sprite::new("critter/scorpion", "pupils", [-9.0, -13.0, 15.0, 6.0]);
const STALK: Sprite = Sprite::new("critter/swamp-eye", "stalk", [-15.0, -38.0, 30.0, 52.0]);
const BALL: Sprite = Sprite::new("critter/swamp-eye", "ball", [-18.0, -57.0, 36.0, 38.0]);
const BALL_CLOSED: Sprite = Sprite::new(
    "critter/swamp-eye",
    "ball-closed",
    [-18.0, -57.0, 36.0, 38.0],
);
const IRIS: Sprite = Sprite::new("critter/swamp-eye", "iris", [-8.0, -47.0, 16.0, 20.0]);
const BUBBLE: Sprite = Sprite::new("critter/swamp-eye", "bubble", [-6.0, -6.0, 12.0, 12.0]);
const BUTTERFLY_WING: Sprite = Sprite::new("critter/butterfly", "wing", [-1.0, -17.0, 26.0, 30.0]);
const BUTTERFLY: Sprite = Sprite::new("critter/butterfly", "body", [-3.0, -11.0, 6.0, 22.0]);
const RABBIT: Sprite = Sprite::new("critter/rabbit", "body", [-25.0, -38.0, 50.0, 46.0]);
const EAGLE_WING_FAR: Sprite = Sprite::new("critter/eagle", "wing-far", [-32.0, -34.0, 30.0, 38.0]);
const EAGLE: Sprite = Sprite::new("critter/eagle", "body", [-26.0, -9.0, 45.0, 21.0]);
const EAGLE_WING_NEAR: Sprite = Sprite::new("critter/eagle", "wing-near", [0.0, -35.0, 36.0, 41.0]);
const EAGLE_HEAD: Sprite = Sprite::new("critter/eagle", "head", [10.0, -11.0, 24.0, 16.0]);
const FISH: Sprite = Sprite::new("critter/fish", "body", [-29.0, -17.0, 50.0, 30.0]);
const TUMBLEWEED: Sprite = Sprite::new("critter/tumbleweed", "ball", [-20.0, -20.0, 40.0, 40.0]);
const TRAIL: Sprite = Sprite::new("critter/tumbleweed", "trail", [-63.0, -3.0, 36.0, 20.0]);

pub(super) const CRITTER_SPRITES: &[Sprite] = &[
    BIRD,
    BIRD_WING,
    SCORPION_TAIL,
    SCORPION,
    CLAW_UPPER,
    CLAW_LOWER,
    SCORPION_PUPILS,
    STALK,
    BALL,
    BALL_CLOSED,
    IRIS,
    BUBBLE,
    BUTTERFLY_WING,
    BUTTERFLY,
    RABBIT,
    EAGLE_WING_FAR,
    EAGLE,
    EAGLE_WING_NEAR,
    EAGLE_HEAD,
    FISH,
    TUMBLEWEED,
    TRAIL,
];

/// Les créatures dehors à cette heure : leur case, le numéro de leur sortie, et depuis combien de
/// secondes. `is_empty` dit les cases vides.
pub(super) fn critters_out(
    map: &Map,
    time: f64,
    is_empty: impl Fn(Hex) -> bool,
) -> Vec<(Hex, u64, f64)> {
    let tiles: Vec<TilePosition> = map.tiles().map(|(position, _)| position).collect();
    let pairs = tiles.chunks(2).enumerate();
    pairs
        .filter_map(|(pair, tiles)| {
            // Les paires sont décalées entre elles, par pas du nombre d'or : jamais deux ensemble.
            let shift = (pair as f64 * 0.618_034).fract();
            let clock = time / CRITTER_PERIOD + shift;
            let outing = clock.floor();
            let spaces: Vec<Hex> = tiles
                .iter()
                .flat_map(|tile| tile.hexes())
                .filter(|hex| {
                    map.space(*hex)
                        .is_some_and(|space| space.terrain != Terrain::Sea)
                        && is_empty(*hex)
                })
                .collect();
            let hex = chosen_space(&spaces, outing as u64)?;
            Some((hex, outing as u64, (clock - outing) * CRITTER_PERIOD))
        })
        .collect()
}

/// La case de la sortie numéro `outing`, jamais celle de la précédente s'il y en a une autre (C11).
/// Chaque case tire son rang : une case de moins ou de plus ne change que les sorties où elle compte.
fn chosen_space(spaces: &[Hex], outing: u64) -> Option<Hex> {
    // À deux cases, chacune son tour : remonter aux sorties d'avant ne s'arrêterait qu'à la première.
    if spaces.len() <= 2 {
        return spaces.get(outing as usize % spaces.len().max(1)).copied();
    }
    let best = |outing: u64, except: Option<Hex>| {
        let rank = |hex: &Hex| chance(hex_seed(*hex), outing);
        let others = spaces.iter().copied().filter(|hex| Some(*hex) != except);
        others.max_by(|a, b| rank(a).total_cmp(&rank(b)))
    };
    let first = best(outing, None);
    let second = |outing| best(outing, best(outing, None));
    let Some(before) = outing.checked_sub(1) else {
        return first;
    };
    // Remonter ne sert que si la sortie précédente a pu prendre la même case.
    let maybe_taken = best(before, None) == first || second(before) == first;
    if maybe_taken && chosen_space(spaces, before) == first {
        second(outing)
    } else {
        first
    }
}

/// Les pièces d'une créature, tant de secondes après sa sortie.
type Gesture = fn(f64, Luck) -> Vec<ScenePart>;

/// La créature de ce terrain, `seconds` secondes après sa sortie numéro `outing`.
pub fn critter_scene(terrain: Terrain, hex: Hex, outing: u64, seconds: f64) -> Option<HexScene> {
    let luck = Luck {
        seed: hex_seed(hex).wrapping_add(outing << 16),
    };
    let (lasts, critter): (f64, Gesture) = match terrain {
        Terrain::Forest => (4.4, bird),
        Terrain::Desert => (4.2, scorpion),
        Terrain::Swamp => (4.8, swamp_eye),
        Terrain::Plains => (5.0, butterfly),
        Terrain::Hills => (4.2, rabbit),
        Terrain::Mountain => (5.0, eagle),
        Terrain::Lake => (2.8, fish),
        Terrain::Wasteland => (5.0, tumbleweed),
        Terrain::Sea => return None,
    };
    (seconds < lasts).then(|| HexScene::new(CANVAS, None, critter(seconds, luck)))
}

/// Les tirages d'une sortie : endroit, sens, couleur.
#[derive(Clone, Copy)]
struct Luck {
    seed: u64,
}

impl Luck {
    fn share(self, salt: u64) -> f64 {
        chance(self.seed, salt)
    }

    fn pick<T: Copy, const N: usize>(self, salt: u64, among: [T; N]) -> T {
        among[((self.share(salt) * N as f64) as usize).min(N - 1)]
    }

    fn side(self, salt: u64) -> f64 {
        self.pick(salt, [-1.0, 1.0])
    }

    /// Un endroit du sol, loin des bords.
    fn ground(self) -> (f64, f64) {
        let (angle, reach) = (self.share(1) * TAU, 0.2 + 0.75 * self.share(2));
        (
            95.0 * reach * angle.cos(),
            10.0 + 72.0 * reach * angle.sin(),
        )
    }
}

/// Une apparition puis une disparition douces, de 0 à 1 à 0, à cette vitesse.
fn fade(u: f64, lasts: f64, speed: f64) -> f64 {
    (u * speed).min((lasts - u) * speed).clamp(0.0, 1.0)
}

fn shadow(x: f64, y: f64, rx: f64, ry: f64, opacity: f64) -> ScenePart {
    disc(x, y, rx, ry, Color32::BLACK).faded(opacity)
}

fn bird(u: f64, luck: Luck) -> Vec<ScenePart> {
    // Les arbres du décor de forêt (`relief/forest.svg`).
    const TREES: [(f64, f64); 8] = [
        (0.0, -118.0),
        (96.0, -196.0),
        (-110.0, -66.0),
        (110.0, -50.0),
        (-60.0, -148.0),
        (56.0, -2.0),
        (-134.0, -106.0),
        (136.0, -114.0),
    ];
    let from = (luck.share(1) * 8.0) as usize % 8;
    let to = (from + 1 + (luck.share(2) * 7.0) as usize % 7) % 8;
    let ((x0, y0), (x1, y1)) = (TREES[from], TREES[to]);
    let way = ease((u - 0.5) / 2.1);
    let flies = u > 0.5 && u < 2.6;
    let (bob, wing) = if flies {
        (3.0 * (u * 9.0).sin(), (u * 26.0).sin())
    } else {
        (0.0, 0.15)
    };
    let size = 1.15 * fade(u, 4.4, 1.0 / 0.35);
    let side = if x1 < x0 { -1.0 } else { 1.0 };
    let body = spot(
        x0 + (x1 - x0) * way,
        y0 + (y1 - y0) * way - 44.0 * (way * PI).sin() + bob - 4.0,
        0.0,
        side * size,
        size,
    );
    vec![
        ScenePart::new(BIRD, body),
        ScenePart::new(BIRD_WING, body.then(flap(-3.0, wing))),
    ]
}

/// Un battement d'aile : l'image, étirée en hauteur autour de son attache `y`.
fn flap(y: f32, stretch: f64) -> Affine {
    Affine::shift(0.0, y)
        .then(Affine::turn(0.0, 1.0, stretch as f32))
        .then(Affine::shift(0.0, -y))
}

/// Ce qui sort du sol en (`x`, `y`) puis y replonge : un trou, le corps `body` coupé à la ligne de sol,
/// et un bourrelet devant. `depth` est la hauteur du corps, tout entier caché au début et à la fin.
fn emerge(
    (x, y): (f64, f64),
    out: f64,
    depth: f64,
    [hole, lip]: [Color32; 2],
    body: impl Fn(Affine) -> Vec<ScenePart>,
) -> Vec<ScenePart> {
    let open = (out * 3.0).min(1.0);
    let mut parts = vec![disc(x, y, 25.0 * open, 7.0 * open, hole)];
    let rise = spot(x, y + depth * (1.0 - out), 0.0, 1.0, 1.0);
    parts.extend(body(rise).into_iter().map(|part| part.above(y as f32)));
    parts.push(
        ScenePart::new(LIP, spot(x, y, 0.0, 1.0, open))
            .tinted(lip)
            .faded(open),
    );
    parts
}

/// Combien la créature est sortie, de 0 à 1.
fn up_and_down(u: f64, lasts: f64) -> f64 {
    ease(u / 0.6).min(ease((lasts - u) / 0.45))
}

fn scorpion(u: f64, luck: Luck) -> Vec<ScenePart> {
    const SAND: [Color32; 2] = [
        Color32::from_rgb(0xB8, 0x9A, 0x50),
        Color32::from_rgb(0xDC, 0xC2, 0x74),
    ];
    let sting = 5.0 * (u * 7.0).sin();
    let pinch = 10.0 + 9.0 * (u * 9.0).sin();
    emerge(luck.ground(), up_and_down(u, 4.2), 68.0, SAND, |rise| {
        let body = rise.then(Affine::shift(0.0, -9.0));
        // Le dard balance, l'attache de la queue reste en place.
        let tail = Affine::shift(0.0, -8.0)
            .then(Affine::shear((-sting / 38.0) as f32))
            .then(Affine::shift(0.0, 8.0));
        let mut parts = vec![
            ScenePart::new(SCORPION_TAIL, body.then(tail)),
            ScenePart::new(SCORPION, body),
        ];
        for side in [-1.0, 1.0] {
            let claw = body.then(spot(side * 28.0, -18.0, 0.0, side, 1.0));
            for (sprite, degrees) in [(CLAW_UPPER, -pinch), (CLAW_LOWER, pinch / 2.0)] {
                let turned = claw.then(Affine::turn(degrees as f32, 1.0, 1.0));
                parts.push(ScenePart::new(sprite, turned));
            }
        }
        let gaze = Affine::shift((u * 3.0).sin() as f32, 0.0);
        parts.push(ScenePart::new(SCORPION_PUPILS, body.then(gaze)));
        parts
    })
}

fn swamp_eye(u: f64, luck: Luck) -> Vec<ScenePart> {
    // Les mares du sol du marais (`terrain/swamp.svg`).
    const PONDS: [(f64, f64); 7] = [
        (76.0, 70.0),
        (-4.0, -52.0),
        (-129.0, 35.0),
        (-8.0, 56.0),
        (-59.0, 66.0),
        (59.0, -19.0),
        (-79.0, 12.0),
    ];
    const MUD: [Color32; 2] = [
        Color32::from_rgb(0x35, 0x50, 0x5F),
        Color32::from_rgb(0x6D, 0x93, 0xA3),
    ];
    let pond = luck.pick(1, PONDS);
    let sway = 6.0 * (u * 2.2).sin();
    let gaze = 6.0 * ((u - 1.0) * 2.4).sin();
    let closed = (u - 2.7).abs() < 0.14 || (u - 3.05).abs() < 0.1;
    let out = up_and_down(u, 4.8);
    let mut parts = emerge(pond, out, 58.0, MUD, |rise| {
        let stalk = Affine::shift(0.0, 6.0)
            .then(Affine::shear((-sway / 36.0) as f32))
            .then(Affine::shift(0.0, -6.0));
        let ball = rise.then(Affine::shift(sway as f32, 0.0));
        let mut parts = vec![ScenePart::new(STALK, rise.then(stalk))];
        if closed {
            parts.push(ScenePart::new(BALL_CLOSED, ball));
        } else {
            let iris = ball.then(Affine::shift(gaze as f32, 0.0));
            parts.extend([ScenePart::new(BALL, ball), ScenePart::new(IRIS, iris)]);
        }
        parts
    });
    parts.extend(
        [-27.0, 25.0, -17.0, 31.0]
            .into_iter()
            .zip(0u8..)
            .map(|(dx, i)| {
                let v = (u * 0.8 + f64::from(i) * 0.27).fract();
                let size = (1.5 + 4.0 * v) / 5.0;
                ScenePart::new(
                    BUBBLE,
                    spot(pond.0 + dx, pond.1 - 1.0 - v * 7.0, 0.0, size, size),
                )
                .faded((1.0 - v * v) * (out * 3.0).min(1.0))
            }),
    );
    parts
}

fn butterfly(u: f64, luck: Luck) -> Vec<ScenePart> {
    const COLORS: [Color32; 3] = [
        Color32::from_rgb(0xFF, 0x9A, 0x2A),
        Color32::from_rgb(0xF2, 0xF2, 0xF2),
        Color32::from_rgb(0x7F, 0xB8, 0xF0),
    ];
    let shown = fade(u, 5.0, 3.0);
    // La traversée de la maquette, un peu plus vive pour tenir en 5 s.
    let u = u * 1.1;
    let (sin, cos) = (luck.share(1) * TAU).sin_cos();
    let x = -70.0 * cos + u * 26.0 * cos + 16.0 * (u * 2.3).sin();
    let y = 10.0 - 34.0 * sin + u * 13.0 * sin + 12.0 * (u * 3.7).sin();
    let open = 0.15 + 0.85 * (u * 13.0).cos().abs();
    let size = 1.15 * shown;
    let body = spot(x, y, 18.0 * (u * 2.0).sin(), size, size);
    let mut parts = vec![shadow(x, y + 30.0, 8.0, 2.6, 0.2 * shown)];
    parts.extend([-open, open].map(|open| {
        let wing = body.then(Affine::turn(0.0, open as f32, 1.0));
        ScenePart::new(BUTTERFLY_WING, wing).tinted(luck.pick(3, COLORS))
    }));
    parts.push(ScenePart::new(BUTTERFLY, body));
    parts
}

fn rabbit(u: f64, luck: Luck) -> Vec<ScenePart> {
    // Entre les buttes (`relief/hills.svg`) : milieu du trajet, et son sens.
    let (cx, cy, side) = luck.pick(1, [(0.0, -36.0, 1.0), (-84.0, 2.0, -1.0), (84.0, 2.0, 1.0)]);
    let hop = (u / 0.9).min(4.0);
    let share = hop.fract() * 0.9 / 0.6;
    let (way, height) = if share < 1.0 {
        (hop.floor() + ease(share), 17.0 * (share * PI).sin())
    } else {
        (hop.floor() + 1.0, 0.0)
    };
    let x = cx + side * (way.min(4.0) * 24.0 - 46.0);
    let shown = fade(u, 4.2, 4.0);
    vec![
        shadow(x, cy + 80.0, 18.0, 5.0, 0.25 * shown),
        ScenePart::new(RABBIT, spot(x, cy + 74.0 - height, 0.0, side, 1.0)).faded(shown),
    ]
}

fn eagle(u: f64, luck: Luck) -> Vec<ScenePart> {
    let shown = fade(u, 5.0, 1.5 * 1.3);
    // Le vol de la maquette, un peu plus vif pour tenir en 5 s.
    let u = u * 1.3;
    let angle = u * 1.5 + luck.share(1) * TAU;
    let (x, y) = (78.0 * angle.cos(), -96.0 + 26.0 * angle.sin());
    let wing = if u % 2.6 < 0.9 {
        0.5 * (u * 14.0).sin()
    } else {
        0.12
    };
    // Plus petit derrière les sommets, et tourné dans le sens du vol.
    let size = 1.1 * (0.8 + 0.25 * angle.sin());
    let side = if angle.sin() > 0.0 { -1.0 } else { 1.0 };
    let body = spot(x, y, 0.0, side * size, size);
    let far = flap(-1.0, (25.0 + 36.0 * wing) / 29.3);
    let near = flap(0.0, (28.0 + 40.0 * wing) / 32.8);
    let mut parts = vec![shadow(x, y + 120.0, 18.0, 5.0, 0.22)];
    parts.extend([
        ScenePart::new(EAGLE_WING_FAR, body.then(far)),
        ScenePart::new(EAGLE, body),
        ScenePart::new(EAGLE_WING_NEAR, body.then(near)),
        ScenePart::new(EAGLE_HEAD, body),
    ]);
    parts.into_iter().map(|part| part.faded(shown)).collect()
}

fn fish(u: f64, luck: Luck) -> Vec<ScenePart> {
    const FOAM: Color32 = Color32::from_rgb(0xD8, 0xEC, 0xFF);
    let (x, y) = luck.ground();
    let side = luck.side(3);
    let ring = |dx: f64, start: f64| {
        let v = u - start;
        let wave = spot(
            x + side * dx,
            y,
            0.0,
            (8.0 + 26.0 * v) / 24.0,
            (3.0 + 9.0 * v) / 7.0,
        );
        ScenePart::new(RING, wave)
            .tinted(FOAM)
            .faded(if v > 0.0 { 1.0 - v } else { 0.0 })
    };
    let mut parts = vec![
        ring(-38.0, 0.2),
        ring(-38.0, 0.5),
        ring(38.0, 1.4),
        ring(38.0, 1.7),
    ];
    let leap = (u - 0.3) / 1.2;
    if (-0.05..1.05).contains(&leap) {
        let (sin, cos) = (leap * PI).sin_cos();
        let heading = (-70.0 * cos).atan2(side * 42.0 * sin).to_degrees();
        let body = spot(
            x - side * 42.0 * cos,
            y + 14.0 - 70.0 * sin,
            heading,
            1.0,
            side,
        );
        parts.push(ScenePart::new(FISH, body).above(y as f32));
    }
    parts
}

fn tumbleweed(u: f64, luck: Luck) -> Vec<ScenePart> {
    let side = luck.side(1);
    let (x, y) = (side * (50.0 * u - 125.0), -20.0 + 70.0 * luck.share(2));
    let bounce = 18.0 * (u * 3.4).sin().abs();
    let shown = fade(u, 5.0, 3.0);
    vec![
        shadow(x, y + 18.0, 17.0 - bounce * 0.3, 4.5, 0.3 * shown),
        ScenePart::new(TUMBLEWEED, spot(x, y - bounce, side * u * 190.0, 1.0, 1.0)).faded(shown),
        // La traînée reste dans la case : elle n'apparaît qu'une fois la boule loin du bord.
        ScenePart::new(TRAIL, spot(x, y, 0.0, side, 1.0))
            .faded(0.7 * ease((u - 0.5) / 0.5) * shown),
    ]
}
