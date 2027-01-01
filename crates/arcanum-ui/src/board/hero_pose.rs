//! Squelette (spec #523) : remplacé par la maquette.
use arcanum_core::Hero;
use eframe::egui::{Pos2, pos2};

use super::ImageId;

pub const FIGURE_CANVAS: (f32, f32) = (120.0, 160.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeroMotion {
    Rest,
    Walk(f32),
    Flourish(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine([f32; 6]);

impl Affine {
    pub fn apply(self, x: f32, y: f32) -> Pos2 {
        pos2(x, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroPart {
    pub image: ImageId,
    pub transform: Affine,
    pub opacity: f32,
}

pub fn hero_piece_images(_hero: Hero) -> impl Iterator<Item = ImageId> {
    std::iter::empty()
}

pub fn hero_parts(_hero: Hero, _motion: HeroMotion) -> Vec<HeroPart> {
    Vec::new()
}
