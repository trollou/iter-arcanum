//! Spec #531 : le brouillard des ennemis face cachée. Il ne reçoit que la case, la place et l'heure : rien
//! de l'ennemi n'y paraît (C14).

use arcanum_core::Hex;
use eframe::egui::{Color32, Pos2, Rect, vec2};

use super::hero_pose::{Affine, FIGURE_CANVAS};
use super::scene::{HexScene, ScenePart, Sprite, disc, ease, eyelid, hex_seed, own_time, spot};

const SHADOW: Sprite = Sprite::new("figure-fog", "shadow", [12.0, 140.0, 96.0, 20.0]);
const PUFF: Sprite = Sprite::new("figure-fog", "puff", [-20.0, -20.0, 40.0, 40.0]);
const SHAPE: Sprite = Sprite::new("figure-fog", "shape", [20.0, 14.0, 80.0, 134.0]);

pub(super) const FOG_SPRITES: &[Sprite] = &[SHADOW, PUFF, SHAPE];

/// Les volutes de `figure/fog.svg` : centre, demi-axes et opacité. Les deux premières passent derrière la
/// silhouette.
const PUFFS: [[f64; 5]; 10] = [
    [34.0, 60.0, 28.0, 24.0, 0.6],
    [88.0, 52.0, 26.0, 22.0, 0.55],
    [22.0, 104.0, 22.0, 17.0, 0.8],
    [98.0, 96.0, 22.0, 18.0, 0.8],
    [60.0, 112.0, 26.0, 15.0, 0.6],
    [30.0, 134.0, 28.0, 17.0, 1.0],
    [90.0, 134.0, 28.0, 17.0, 1.0],
    [60.0, 138.0, 30.0, 15.0, 1.0],
    [74.0, 76.0, 16.0, 9.0, 0.5],
    [42.0, 84.0, 15.0, 8.0, 0.45],
];
const PUFFS_BEHIND: usize = 2;

/// Le brouillard du défenseur `place` de cette case.
pub(super) fn fog_scene(hex: Hex, place: usize, time: f64) -> HexScene {
    let seed = hex_seed(hex).wrapping_add(1 + place as u64);
    let t = own_time(time, seed);
    let puff = |(index, [x, y, rx, ry, opacity]): (usize, [f64; 5])| {
        let i = index as f64;
        let drift = spot(
            x + 7.0 * (t * 0.55 + i * 1.9).sin(),
            y + 3.5 * (t * 0.8 + i * 2.7).sin(),
            0.0,
            rx / 20.0 * (1.0 + 0.13 * (t * 0.7 + i * 1.3).sin()),
            ry / 20.0 * (1.0 + 0.13 * (t * 0.6 + i).cos()),
        );
        ScenePart::new(PUFF, drift).faded(opacity)
    };
    let sway = 1.6 * (t * 0.9).sin();
    let gaze = 4.0 * ease(2.0 * (t * 0.8).sin() + 0.5) - 2.0;
    let shape = ScenePart::new(SHAPE, Affine::shift(sway as f32, 0.0))
        .faded(0.55 + 0.45 * ease(0.5 + (t * 0.55).sin()));
    let open = eyelid(t, seed);
    let eye = |x: f64| disc(x + sway + gaze, 46.0, 4.0, 2.4 * open, Color32::WHITE).faded(0.95);
    let mut puffs = PUFFS.into_iter().enumerate().map(puff);
    let mut parts = vec![ScenePart::new(SHADOW, Affine::IDENTITY)];
    parts.extend(puffs.by_ref().take(PUFFS_BEHIND));
    parts.extend([shape, eye(52.0), eye(68.0)]);
    parts.extend(puffs);
    let (width, height) = FIGURE_CANVAS;
    HexScene::new(
        Rect::from_min_size(Pos2::ZERO, vec2(width, height)),
        None,
        parts,
    )
}
