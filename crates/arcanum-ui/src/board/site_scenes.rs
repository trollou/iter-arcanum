//! Spec #531 : les scènes des sites et du drapeau des héros, dans le repère de leur image.

use std::f64::consts::{PI, TAU};

use arcanum_core::{BasicColor, Hero, Hex, Site};
use eframe::egui::{Color32, Pos2, Rect, pos2, vec2};

use super::hero_pose::Affine;
use super::images::{ImageId, MegapolisSide, feature_image};
use super::scene::{
    HexScene, RING, ScenePart, Sprite, chance, disc, eyelid, halo, hex_seed, own_time, spot,
};

const SITE_CANVAS: f32 = 200.0;
const MEGAPOLIS_CANVAS: f32 = 240.0;
const FLAG_CANVAS: f32 = 100.0;
/// Une image entière de site, dans son propre repère.
const WHOLE: [f32; 4] = [0.0, 0.0, SITE_CANVAS, SITE_CANVAS];

const SPIRAL: Sprite = Sprite::new("site-anime/portal", "spiral", [59.0, 79.0, 80.0, 80.0]);
const DEN_EYES: Sprite = Sprite::new("site-anime/monster_den", "eyes", [80.0, 156.0, 40.0, 10.0]);
const ORB: Sprite = Sprite::new("site-anime/mage_tower", "orb", [84.0, -10.0, 32.0, 32.0]);
const SPARK: Sprite = Sprite::new("site-anime/mage_tower", "spark", [-5.0, -8.0, 10.0, 16.0]);
const FLAME: Sprite = Sprite::new("site-anime/dungeon", "flame", [-10.0, -29.0, 20.0, 31.0]);
const GEM: Sprite = Sprite::new("site-anime/tomb", "gem", [92.0, 98.0, 16.0, 16.0]);
const GEM_LIT: Sprite = Sprite::new("site-anime/tomb", "gem-lit", [92.0, 98.0, 16.0, 16.0]);
const WISP: Sprite = Sprite::new("site-anime/tomb", "wisp", [-4.0, -8.0, 8.0, 14.0]);
const BELL: Sprite = Sprite::new("site-anime/monastery", "bell", [31.0, 82.0, 20.0, 26.0]);
/// L'appui de la baie, devant la cloche.
const SILL: Sprite = Sprite::new("site-anime/monastery", "sill", [28.0, 103.0, 26.0, 6.0]);
/// Les murs, devant les braises.
const BURNED_FRONT: Sprite = Sprite::new("site-anime/monastery_burned", "devant", WHOLE);
/// Les plantes, devant l'onde de la source.
const GLADE_FRONT: Sprite = Sprite::new("site-anime/magical_glade", "devant", WHOLE);
const GLINT: Sprite = Sprite::new("site-anime/mine", "glint", [-12.0, -12.0, 24.0, 24.0]);
const CROW: Sprite = Sprite::new("site-anime/ruins", "crow", [-15.0, -17.0, 34.0, 23.0]);
const CROW_WING: Sprite = Sprite::new("site-anime/ruins", "wing", [-7.0, -21.0, 13.0, 20.0]);
const CROW_WING_FOLDED: Sprite =
    Sprite::new("site-anime/ruins", "wing-folded", [-7.0, -10.0, 13.0, 9.0]);
const PENNANT: [f32; 4] = [-2.0, -2.0, 28.0, 18.0];
const GREY_PENNANT: Sprite = Sprite::new("site-anime/flag", "grey", PENNANT);
const CLOTH: [f32; 4] = [24.0, 6.0, 70.0, 54.0];

const POLE_IMAGE: ImageId = ImageId::new("site-anime/hero-flag", "pole");

pub(super) const SITE_SPRITES: &[Sprite] = &[
    SPIRAL,
    DEN_EYES,
    ORB,
    SPARK,
    FLAME,
    GEM,
    GEM_LIT,
    WISP,
    BELL,
    SILL,
    BURNED_FRONT,
    GLADE_FRONT,
    GLINT,
    CROW,
    CROW_WING,
    CROW_WING_FOLDED,
    GREY_PENNANT,
    pennant(BasicColor::Red),
    pennant(BasicColor::Blue),
    pennant(BasicColor::White),
    pennant(BasicColor::Green),
    cloth(Hero::Arythea),
    cloth(Hero::Goldyx),
    cloth(Hero::Norowas),
    cloth(Hero::Tovak),
];

const fn pennant(color: BasicColor) -> Sprite {
    let stem = match color {
        BasicColor::Red => "red",
        BasicColor::Blue => "blue",
        BasicColor::White => "white",
        BasicColor::Green => "green",
    };
    Sprite::new("site-anime/flag", stem, PENNANT)
}

const fn cloth(hero: Hero) -> Sprite {
    let stem = match hero {
        Hero::Arythea => "arythea",
        Hero::Goldyx => "goldyx",
        Hero::Norowas => "norowas",
        Hero::Tovak => "tovak",
    };
    Sprite::new("site-anime/hero-flag", stem, CLOTH)
}

/// Le dessin d'un site, qui dit sa scène.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SiteLook {
    Printed(Site),
    BurnedMonastery,
    Megapolis(MegapolisSide, BasicColor),
}

/// L'image d'un site sans ses parties mobiles, sous ses pièces.
pub(super) fn site_ground(look: SiteLook) -> ImageId {
    use BasicColor::{Blue, Green, Red, White};
    let dir = match look {
        SiteLook::Printed(site) => match site {
            Site::Portal => "site-anime/portal",
            Site::Village => "site-anime/village",
            Site::Monastery => "site-anime/monastery",
            Site::MagicalGlade => "site-anime/magical_glade",
            Site::Keep => "site-anime/keep",
            Site::MageTower => "site-anime/mage_tower",
            Site::Dungeon => "site-anime/dungeon",
            Site::Tomb => "site-anime/tomb",
            Site::MonsterDen => "site-anime/monster_den",
            Site::SpawningGrounds => "site-anime/spawning_grounds",
            Site::Ruins => "site-anime/ruins",
            // Rien n'y bouge que l'éclat, posé par-dessus.
            Site::Mine(_) => return feature_image(arcanum_core::Feature::Site(site)),
            Site::City(Red) => "site-anime/city_red",
            Site::City(Blue) => "site-anime/city_blue",
            Site::City(White) => "site-anime/city_white",
            Site::City(Green) => "site-anime/city_green",
        },
        SiteLook::BurnedMonastery => "site-anime/monastery_burned",
        SiteLook::Megapolis(MegapolisSide::Left, color) => match color {
            Red => "site-anime/megapolis_left_red",
            Blue => "site-anime/megapolis_left_blue",
            White => "site-anime/megapolis_left_white",
            Green => "site-anime/megapolis_left_green",
        },
        SiteLook::Megapolis(MegapolisSide::Right, color) => match color {
            Red => "site-anime/megapolis_right_red",
            Blue => "site-anime/megapolis_right_blue",
            White => "site-anime/megapolis_right_white",
            Green => "site-anime/megapolis_right_green",
        },
    };
    ImageId::new(dir, "fond")
}

/// Les fonds de tous les sites, et la hampe du drapeau des héros.
pub(super) fn site_grounds() -> Vec<ImageId> {
    use BasicColor::{Blue, Green, Red, White};
    let printed = [
        Site::Portal,
        Site::Village,
        Site::Monastery,
        Site::MagicalGlade,
        Site::Keep,
        Site::MageTower,
        Site::Dungeon,
        Site::Tomb,
        Site::MonsterDen,
        Site::SpawningGrounds,
        Site::Ruins,
    ];
    let colored = [Red, Blue, White, Green].into_iter().flat_map(|color| {
        [
            SiteLook::Printed(Site::Mine(color)),
            SiteLook::Printed(Site::City(color)),
            SiteLook::Megapolis(MegapolisSide::Left, color),
            SiteLook::Megapolis(MegapolisSide::Right, color),
        ]
    });
    let looks = printed.into_iter().map(SiteLook::Printed).chain(colored);
    looks
        .chain([SiteLook::BurnedMonastery])
        .map(site_ground)
        .chain([POLE_IMAGE])
        .collect()
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const YELLOW_EYE: Color32 = rgb(0xFF_D9_4A);
const ORANGE_EYE: Color32 = rgb(0xFF_8A_3A);
const GREEN_EYE: Color32 = rgb(0xC8_FF_6A);
const SOOT: Color32 = rgb(0x3A_34_2E);
const EMBER: Color32 = rgb(0xFF_B3_47);

/// La scène d'un site, à cette heure (tableau des sites de la spec).
pub(super) fn site_scene(look: SiteLook, hex: Hex, time: f64) -> HexScene {
    let seed = hex_seed(hex);
    let t = own_time(time, seed);
    let mut canvas = SITE_CANVAS;
    let parts = match look {
        SiteLook::Printed(site) => match site {
            Site::Portal => portal(t),
            Site::Village => village(t),
            Site::Keep => vec![flag(GREY_PENNANT, 110.0, 33.0, t)],
            Site::MonsterDen => {
                let lid = spot(0.0, 161.0, 0.0, 1.0, eyelid(t, seed));
                vec![ScenePart::new(
                    DEN_EYES,
                    lid.then(Affine::shift(0.0, -161.0)),
                )]
            }
            Site::SpawningGrounds => spawning_grounds(t, seed),
            Site::MageTower => mage_tower(t),
            Site::Dungeon => {
                let open = 2.4 * eyelid(t, seed);
                vec![
                    disc(92.0, 152.0, 2.4, open, YELLOW_EYE),
                    disc(104.0, 150.0, 2.4, open, YELLOW_EYE),
                    flame(50.0, t, 0.0),
                    flame(150.0, t, 2.0),
                ]
            }
            Site::Tomb => tomb(t),
            Site::Monastery => monastery(t),
            Site::MagicalGlade => magical_glade(t),
            Site::Mine(_) => mine(t),
            Site::City(color) => vec![
                flag(pennant(color), 58.0, 12.0, t),
                flag(pennant(color), 146.0, 18.0, t + 0.3),
            ],
            Site::Ruins => ruins(t, seed),
        },
        SiteLook::BurnedMonastery => burned_monastery(t),
        SiteLook::Megapolis(side, color) => {
            canvas = MEGAPOLIS_CANVAS;
            let (palace, gate) = match side {
                MegapolisSide::Left => (62.0, 200.2),
                MegapolisSide::Right => (178.0, 39.8),
            };
            vec![
                flag(pennant(color), palace, 30.0, t),
                flag(pennant(color), gate, 86.0, t + 0.3),
            ]
        }
    };
    let canvas = Rect::from_min_size(Pos2::ZERO, vec2(canvas, canvas));
    HexScene::new(canvas, Some(site_ground(look)), parts)
}

/// Le drapeau d'un héros : sa hampe ne bouge pas, son étoffe ondule (C7).
pub(super) fn hero_flag_scene(hero: Hero, hex: Hex, time: f64) -> HexScene {
    const POLE_X: f32 = 25.0;
    const LENGTH: f32 = 67.0;
    let t = own_time(time, hex_seed(hex));
    let breath = 1.0 - 0.03 * (t * 3.0).sin() as f32;
    let waving = ScenePart::ribbon(cloth(hero), |x, y| {
        let along = (x - POLE_X) / LENGTH;
        let wave = (t * 5.0 - f64::from(along) * 5.0).sin() as f32;
        pos2(POLE_X + along * LENGTH * breath, y + 6.0 * along * wave)
    });
    let canvas = Rect::from_min_size(Pos2::ZERO, vec2(FLAG_CANVAS, FLAG_CANVAS));
    HexScene::new(canvas, Some(POLE_IMAGE), vec![waving])
}

/// Un fanion, accroché par son coin haut en (`x`, `y`).
fn flag(sprite: Sprite, x: f32, y: f32, t: f64) -> ScenePart {
    const LENGTH: f32 = 24.0;
    let breath = 1.0 - 0.05 * (t * 3.0).sin() as f32;
    ScenePart::ribbon(sprite, |dx, dy| {
        let along = dx / LENGTH;
        let wave = (t * 5.0 - f64::from(along) * 5.0).sin() as f32;
        pos2(x + dx * breath, y + dy + along * (3.4 * wave + 2.5))
    })
}

/// De 0 à 1, sans fin : la part d'un trajet de `seconds`, décalée de `shift`.
fn cycle(t: f64, seconds: f64, shift: f64) -> f64 {
    (t / seconds + shift).rem_euclid(1.0)
}

/// Une lueur qui enfle et retombe, de 0 à 1.
fn glow(phase: f64) -> f64 {
    0.5 + 0.5 * phase.sin()
}

fn portal(t: f64) -> Vec<ScenePart> {
    // C2 : un tour en 6 s, autour du centre de la spirale.
    let turn = spot(99.0, 119.0, -60.0 * (t % 6.0), 1.0, 1.0);
    let p = glow(t * 1.6);
    vec![
        ScenePart::new(SPIRAL, turn.then(Affine::shift(-99.0, -119.0))),
        halo(100.0, 119.0, 16.0 + 5.0 * p, Color32::WHITE, 0.35 + 0.3 * p),
    ]
}

fn village(t: f64) -> Vec<ScenePart> {
    let chimneys = [(78.5, 0.0), (154.5, 0.4)];
    let puffs = chimneys
        .into_iter()
        .enumerate()
        .flat_map(|(j, (x, shift))| {
            (0..5).map(move |i| {
                let u = cycle(t, 5.0, f64::from(i) / 5.0 + shift);
                let sway = 3.0 * (u * 7.0 + t * 0.6 + j as f64).sin();
                let radius = 2.6 + 6.4 * u;
                disc(
                    x + u * 12.0 + sway,
                    105.0 - u * 50.0,
                    radius,
                    radius,
                    Color32::WHITE,
                )
                .faded(0.6 * (u * 6.0).min(1.0) * (1.0 - u))
            })
        });
    puffs.collect()
}

fn spawning_grounds(t: f64, seed: u64) -> Vec<ScenePart> {
    // Une paire dans chaque galerie et une dans le tronc, chacune à son rythme.
    let pairs = [
        (100.0, 172.0, 7.0, 3.4, YELLOW_EYE),
        (44.0, 179.0, 4.0, 2.2, ORANGE_EYE),
        (157.0, 178.0, 4.5, 2.3, ORANGE_EYE),
        (101.0, 110.0, 3.6, 2.0, GREEN_EYE),
    ];
    let eyes = pairs.into_iter().enumerate();
    eyes.flat_map(|(index, (x, y, gap, radius, color))| {
        let open = radius * eyelid(t + 1.7 * index as f64, seed.wrapping_add(index as u64));
        [x - gap, x + gap].map(|x| disc(x, y, radius, open, color))
    })
    .collect()
}

fn mage_tower(t: f64) -> Vec<ScenePart> {
    const LIGHT: Color32 = rgb(0xFF_E3_7A);
    let p = glow(t * TAU / 3.0);
    let size = 0.85 + 0.35 * p;
    let orb = spot(100.0, 6.0, 0.0, size, size).then(Affine::shift(-100.0, -6.0));
    let mut parts = vec![
        halo(100.0, 6.0, 20.0 + 12.0 * p, LIGHT, 0.5 + 0.5 * p),
        ScenePart::new(ORB, orb),
    ];
    let sparks = [(73.0, 40.0), (131.0, 30.0), (88.0, 14.0), (118.0, -2.0)];
    parts.extend(sparks.into_iter().enumerate().map(|(i, (x, y))| {
        let shine = (t * 2.4 + i as f64 * 2.1).sin().max(0.15);
        ScenePart::new(SPARK, Affine::shift(x, y)).faded(shine)
    }));
    parts
}

fn flame(x: f32, t: f64, shift: f64) -> ScenePart {
    let height = 1.0 + 0.13 * (t * 9.0 + shift).sin() + 0.07 * (t * 17.0 + shift * 2.0).sin();
    let lean = (5.0 * (t * 6.0 + shift).sin()).to_radians().tan();
    let sway = Affine::shear(lean as f32).then(Affine::turn(0.0, 1.0, height as f32));
    ScenePart::new(FLAME, Affine::shift(x, 146.0).then(sway))
}

fn tomb(t: f64) -> Vec<ScenePart> {
    const GHOST: Color32 = rgb(0x8B_E8_A0);
    let p = glow(t * 1.3);
    let mut parts = vec![
        halo(100.0, 106.0, 12.0 + 7.0 * p, GHOST, 0.4 + 0.6 * p),
        ScenePart::new(GEM, Affine::IDENTITY),
        ScenePart::new(GEM_LIT, Affine::IDENTITY).faded(p),
    ];
    for (i, x) in [30.0, 166.0, 62.0].into_iter().enumerate() {
        let i = i as f64;
        let u = cycle(t, 6.0, i / 3.0);
        let (x, y) = (x + 7.0 * (t * 0.9 + i * 2.0).sin(), 166.0 - u * 56.0);
        let shown = (u * PI).sin();
        let lean = Affine::shear(-0.1 * (t * 6.0 + i).sin() as f32);
        parts.push(halo(x, y, 9.0, GHOST, shown));
        parts.push(ScenePart::new(WISP, spot(x, y, 0.0, 1.0, 1.0).then(lean)).faded(shown));
    }
    parts
}

fn monastery(t: f64) -> Vec<ScenePart> {
    // C5 : 4 s de balancement, qui s'amortit, toutes les 20 s.
    let since = t.rem_euclid(20.0);
    let angle = if since < 4.0 {
        24.0 * (since * TAU / 1.1).sin() * (1.0 - since / 4.0)
    } else {
        0.0
    };
    let swing = spot(41.0, 87.0, angle, 1.0, 1.0).then(Affine::shift(-41.0, -87.0));
    vec![
        ScenePart::new(BELL, swing),
        ScenePart::new(SILL, Affine::IDENTITY),
    ]
}

fn burned_monastery(t: f64) -> Vec<ScenePart> {
    const FIRE: Color32 = rgb(0xFF_6A_1A);
    const COAL: Color32 = rgb(0xFF_7A_2A);
    let hearths = [
        (108.0, 138.0),
        (124.0, 128.0),
        (142.0, 122.0),
        (156.0, 128.0),
    ];
    let mut parts: Vec<ScenePart> = hearths
        .into_iter()
        .zip(0u8..)
        .map(|((x, y), i)| {
            let i = f64::from(i);
            let p = glow(t * (1.7 + i * 0.3) + i * 2.0);
            halo(x, y, 11.0 + 3.0 * p, FIRE, 0.45 + 0.55 * p)
        })
        .collect();
    parts.push(ScenePart::new(BURNED_FRONT, Affine::IDENTITY));
    for ((x, y), j) in [(136.0, 112.0), (44.0, 70.0), (92.0, 104.0)]
        .into_iter()
        .zip(0u8..)
    {
        let j = f64::from(j);
        parts.extend((0..4).map(|i| {
            let u = cycle(t, 6.5, f64::from(i) / 4.0 + j * 0.37);
            let radius = 3.0 + 10.0 * u;
            let sway = 4.0 * (u * 6.0 + t * 0.5 + j).sin();
            disc(x + u * 18.0 + sway, y - u * 62.0, radius, radius, SOOT)
                .faded(0.5 * (u * 5.0).min(1.0) * (1.0 - u))
        }));
    }
    let coals = [
        (126.0, 183.0),
        (147.0, 184.0),
        (163.0, 181.0),
        (89.0, 172.0),
    ];
    for ((x, y), i) in coals.into_iter().zip(0u8..) {
        let i = f64::from(i);
        let p = glow(t * (2.0 + i * 0.37) + i * 1.7);
        parts.push(halo(x, y, 5.0, COAL, 0.3 + 0.7 * p));
        parts.push(disc(x, y, 1.6, 1.6, EMBER).faded(0.4 + 0.6 * p));
    }
    parts.extend((0..4).map(f64::from).map(|i| {
        let u = cycle(t, 3.4, i / 4.0);
        let x = 124.0 + i * 9.0 + 6.0 * (t * 2.0 + i * 2.0).sin();
        disc(x, 124.0 - u * 56.0, 1.3, 1.3, EMBER).faded((u * PI).sin())
    }));
    parts
}

fn magical_glade(t: f64) -> Vec<ScenePart> {
    const AURA: Color32 = rgb(0xF4_FF_D0);
    const FIREFLY: Color32 = rgb(0xFF_FB_D0);
    let u = cycle(t, 3.0, 0.0);
    let wave = spot(
        100.0,
        172.0,
        0.0,
        (6.0 + 32.0 * u) / 24.0,
        (2.0 + 9.0 * u) / 7.0,
    );
    let mut parts = vec![
        ScenePart::new(RING, wave).faded(0.9 * (1.0 - u)),
        ScenePart::new(GLADE_FRONT, Affine::IDENTITY),
    ];
    let fireflies = [
        (60.0, 104.0, 3.0),
        (140.0, 92.0, 3.4),
        (128.0, 128.0, 2.6),
        (70.0, 136.0, 2.4),
        (152.0, 120.0, 2.2),
        (48.0, 128.0, 2.0),
    ];
    for ((x, y, radius), i) in fireflies.into_iter().zip(0u8..) {
        let i = f64::from(i);
        let x = x + 11.0 * (t * 0.5 + i * 1.7).sin() + 4.0 * (t * 1.1 + i).sin();
        let y = y + 9.0 * (t * 0.43 + i * 2.3).cos();
        let p = 0.35 + 0.65 * glow(t * 1.7 + i * 1.3);
        parts.push(halo(x, y, radius * 3.0, AURA, p));
        parts.push(disc(x, y, radius, radius, FIREFLY).faded(p));
    }
    parts
}

fn mine(t: f64) -> Vec<ScenePart> {
    let since = t.rem_euclid(9.0);
    let crystals = [
        (104.0, 90.0),
        (88.0, 130.0),
        (131.0, 134.0),
        (118.0, 62.0),
        (157.0, 160.0),
    ];
    let glints = crystals.into_iter().zip(0u8..).map(|((x, y), i)| {
        let v = ((since - f64::from(i) * 0.28) / 0.7).clamp(0.0, 1.0);
        let size = (v * PI).sin();
        ScenePart::new(GLINT, spot(x, y, v * 60.0, size, size))
    });
    glints.collect()
}

fn ruins(t: f64, seed: u64) -> Vec<ScenePart> {
    const PERIOD: f64 = 11.0;
    let turn = (t / PERIOD).floor();
    let since = t - turn * PERIOD;
    let side = if chance(seed, turn as u64) > 0.5 {
        1.0
    } else {
        -1.0
    };
    let flaps = (1.0..1.9).contains(&since);
    let (wing, hop) = if flaps {
        let share = since - 1.0;
        ((share * 16.0).sin().abs(), 4.0 * (share / 0.9 * PI).sin())
    } else {
        (0.0, 0.0)
    };
    let perch = spot(57.0, 47.0 - hop, 0.0, side, 1.0);
    let wing = if flaps {
        let raised = spot(0.0, -5.5, 0.0, 1.0, (3.5 + 15.0 * wing) / 18.5);
        ScenePart::new(CROW_WING, perch.then(raised).then(Affine::shift(0.0, 5.5)))
    } else {
        ScenePart::new(CROW_WING_FOLDED, perch)
    };
    vec![ScenePart::new(CROW, perch), wing]
}
