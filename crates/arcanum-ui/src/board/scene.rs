//! Spec #531 : ce qui bouge sur une case, calculé sans egui hors géométrie. Une scène est une image de
//! fond et des pièces, chacune posée à un instant donné ; rien n'est retenu d'une image à l'autre.

use arcanum_core::Hex;
use eframe::egui::{Color32, Pos2, Rect, pos2};

use super::critters::CRITTER_SPRITES;
use super::fog::FOG_SPRITES;
use super::hero_pose::Affine;
use super::images::ImageId;
use super::screen::{BoardInput, OVERLAY_MIN_ZOOM};
use super::site_scenes::{SITE_SPRITES, site_grounds};

/// L'image d'une pièce et le cadre qu'elle occupe, au repos, dans le repère de sa scène : x, y, largeur
/// et hauteur, les mêmes que le `viewBox` de son fichier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub image: ImageId,
    pub frame: [f32; 4],
}

impl Sprite {
    pub(super) const fn new(dir: &'static str, stem: &'static str, frame: [f32; 4]) -> Sprite {
        Sprite {
            image: ImageId::new(dir, stem),
            frame,
        }
    }
}

/// Un sommet d'une pièce : sa place dans le repère de la scène, et dans l'image (de 0 à 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenePoint {
    pub at: Pos2,
    pub uv: Pos2,
}

/// Une pièce à peindre.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenePart {
    pub sprite: Sprite,
    /// Couleur qui multiplie l'image.
    pub tint: Color32,
    pub opacity: f32,
    /// Un polygone convexe, ou les deux bords d'une bande, sommet du haut puis du bas.
    pub points: Vec<ScenePoint>,
    pub ribbon: bool,
}

/// Ce qui bouge sur une case (ou à la place d'un de ses éléments).
#[derive(Clone, Debug, PartialEq)]
pub struct HexScene {
    /// Le repère de la scène, que le rectangle de l'élément debout met à l'écran.
    pub canvas: Rect,
    /// L'image peinte sous les pièces ; aucune pour une créature et pour le brouillard.
    pub base: Option<ImageId>,
    /// De l'arrière vers l'avant.
    pub parts: Vec<ScenePart>,
}

/// Pièces communes, blanches, teintées par la scène : un disque et un halo de rayons 10 et 20, une onde.
pub(super) const DISC: Sprite =
    Sprite::new("site-anime/common", "disc", [-11.0, -11.0, 22.0, 22.0]);
pub(super) const HALO: Sprite =
    Sprite::new("site-anime/common", "halo", [-21.0, -21.0, 42.0, 42.0]);
pub(super) const RING: Sprite = Sprite::new("site-anime/common", "ring", [-26.0, -9.0, 52.0, 18.0]);
/// Le bourrelet de sable ou de vase devant une créature qui sort du sol.
pub(super) const LIP: Sprite = Sprite::new("site-anime/common", "lip", [-28.0, -4.0, 56.0, 14.0]);

/// Un drapeau est une bande découpée en huit.
const RIBBON_STRIPS: u8 = 8;

impl ScenePart {
    /// Une pièce entière, posée par cette transformation.
    pub(super) fn new(sprite: Sprite, transform: Affine) -> ScenePart {
        let [x, y, width, height] = sprite.frame;
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        ScenePart {
            sprite,
            tint: Color32::WHITE,
            opacity: 1.0,
            points: corners
                .map(|(u, v)| ScenePoint {
                    at: transform.apply(x + u * width, y + v * height),
                    uv: pos2(u, v),
                })
                .to_vec(),
            ribbon: false,
        }
    }

    /// Une bande que `bend` déforme, du bord gauche au bord droit de l'image.
    pub(super) fn ribbon(sprite: Sprite, bend: impl Fn(f32, f32) -> Pos2) -> ScenePart {
        let [x, y, width, height] = sprite.frame;
        ScenePart {
            points: (0..=RIBBON_STRIPS)
                .map(|strip| f32::from(strip) / f32::from(RIBBON_STRIPS))
                .flat_map(|u| [(u, 0.0), (u, 1.0)])
                .map(|(u, v)| ScenePoint {
                    at: bend(x + u * width, y + v * height),
                    uv: pos2(u, v),
                })
                .collect(),
            ribbon: true,
            ..ScenePart::new(sprite, Affine::IDENTITY)
        }
    }

    pub(super) fn tinted(self, tint: Color32) -> ScenePart {
        ScenePart { tint, ..self }
    }

    pub(super) fn faded(self, opacity: f64) -> ScenePart {
        ScenePart {
            opacity: self.opacity * opacity.clamp(0.0, 1.0) as f32,
            ..self
        }
    }

    /// Ne garde que ce qui dépasse du sol, à la hauteur `ground`.
    pub(super) fn above(mut self, ground: f32) -> ScenePart {
        let points = std::mem::take(&mut self.points);
        let next = points.iter().cycle().skip(1);
        for (from, to) in points.iter().zip(next) {
            if from.at.y <= ground {
                self.points.push(*from);
            }
            if (from.at.y <= ground) != (to.at.y <= ground) {
                let share = (ground - from.at.y) / (to.at.y - from.at.y);
                self.points.push(ScenePoint {
                    at: from.at + (to.at - from.at) * share,
                    uv: from.uv + (to.uv - from.uv) * share,
                });
            }
        }
        self
    }

    /// Il reste quelque chose à peindre.
    fn is_visible(&self) -> bool {
        self.opacity > 0.0 && self.points.len() > 2 && {
            let bounds = Rect::from_points(&self.points.iter().map(|p| p.at).collect::<Vec<_>>());
            bounds.width() > 0.01 && bounds.height() > 0.01
        }
    }

    /// Les triangles de la pièce, par indices de ses sommets.
    pub fn triangles(&self) -> Vec<[u32; 3]> {
        let count = self.points.len() as u32;
        (0..count.saturating_sub(2))
            .map(|index| {
                if self.ribbon {
                    [index, index + 1, index + 2]
                } else {
                    [0, index + 1, index + 2]
                }
            })
            .collect()
    }
}

impl HexScene {
    pub(super) fn new(canvas: Rect, base: Option<ImageId>, mut parts: Vec<ScenePart>) -> HexScene {
        parts.retain(ScenePart::is_visible);
        HexScene {
            canvas,
            base,
            parts,
        }
    }

    /// Un point de la scène, à l'écran quand l'élément debout y occupe `rect`.
    pub fn to_screen(&self, rect: Rect, at: Pos2) -> Pos2 {
        rect.min + (at - self.canvas.min) * (rect.size() / self.canvas.size())
    }
}

/// Un disque aplati, de demi-axes `rx` et `ry`.
pub(super) fn disc(x: f64, y: f64, rx: f64, ry: f64, tint: Color32) -> ScenePart {
    ScenePart::new(DISC, spot(x, y, 0.0, rx / 10.0, ry / 10.0)).tinted(tint)
}

pub(super) fn halo(x: f64, y: f64, radius: f64, tint: Color32, opacity: f64) -> ScenePart {
    ScenePart::new(HALO, spot(x, y, 0.0, radius / 20.0, radius / 20.0))
        .tinted(tint)
        .faded(opacity)
}

/// L'origine de la pièce posée en (`x`, `y`), tournée en degrés et étirée.
pub(super) fn spot(x: f64, y: f64, degrees: f64, sx: f64, sy: f64) -> Affine {
    Affine::shift(x as f32, y as f32).then(Affine::turn(degrees as f32, sx as f32, sy as f32))
}

/// Passage doux de 0 à 1.
pub(super) fn ease(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

pub(super) fn hex_seed(hex: Hex) -> u64 {
    (u64::from(hex.q as u32) << 32) | u64::from(hex.r as u32)
}

/// Un hasard de 0 à 1 qui ne dépend que de ses deux nombres (mélange de SplitMix64) : le générateur de
/// la partie n'est pas touché.
pub(super) fn chance(seed: u64, salt: u64) -> f64 {
    let mut mixed = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xD1B5_4A32_D192_ED03));
    for (shift, factor) in [(30, 0xBF58_476D_1CE4_E5B9), (27, 0x94D0_49BB_1331_11EB)] {
        mixed = (mixed ^ (mixed >> shift)).wrapping_mul(factor);
    }
    ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// L'heure propre d'une scène : deux scènes semblables ne bougent pas ensemble (C6, C15).
pub(super) fn own_time(time: f64, seed: u64) -> f64 {
    time + 100.0 * chance(seed, 0)
}

/// Combien des yeux sont ouverts, de 0 à 1 (C3) : un clignement de 0,16 s toutes les 3 à 6 s, parfois
/// double ; une fois sur quatre, ils disparaissent une seconde.
pub(super) fn eyelid(time: f64, seed: u64) -> f64 {
    let period = 3.0 + 3.0 * chance(seed, 1);
    let blink = (time / period).floor();
    let since = time - blink * period;
    let blink = blink as u64;
    if chance(seed, 2 * blink + 2) < 0.25 && since < 1.1 {
        return if (0.1..=1.0).contains(&since) {
            0.0
        } else {
            0.3
        };
    }
    let lid = |since: f64| {
        if (0.0..0.16).contains(&since) {
            (since - 0.08).abs() / 0.08
        } else {
            1.0
        }
    };
    let twice = chance(seed, 2 * blink + 3) > 0.5;
    lid(since).min(if twice { lid(since - 0.3) } else { 1.0 })
}

/// Toutes les pièces des scènes.
pub fn scene_sprites() -> Vec<Sprite> {
    [
        &[DISC, HALO, RING, LIP],
        SITE_SPRITES,
        CRITTER_SPRITES,
        FOG_SPRITES,
    ]
    .concat()
}

/// Toutes les images des scènes, fonds compris, à charger avant d'en peindre une (C18).
pub fn scene_images() -> Vec<ImageId> {
    let sprites = scene_sprites().into_iter().map(|sprite| sprite.image);
    sprites.chain(site_grounds()).collect()
}

/// Des scènes ou des créatures bougent sur ce plateau, même sans figurine.
pub fn scenes_animated(input: &BoardInput<'_>) -> bool {
    input.animations && input.camera.zoom >= OVERLAY_MIN_ZOOM && input.map.tiles().next().is_some()
}
