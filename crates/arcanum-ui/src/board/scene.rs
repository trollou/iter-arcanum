//! Spec #531 : ce qui bouge sur une case, calculé sans egui hors géométrie. Une scène est une image de
//! fond et des pièces, chacune posée à un instant donné ; rien n'est retenu d'une image à l'autre.

use eframe::egui::{Color32, Pos2, Rect};

use super::images::ImageId;
use super::screen::BoardInput;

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

/// Toutes les pièces des scènes.
pub fn scene_sprites() -> Vec<Sprite> {
    vec![]
}

/// Toutes les images des scènes, fonds compris, à charger avant d'en peindre une (C18).
pub fn scene_images() -> Vec<ImageId> {
    vec![]
}

/// Des scènes ou des créatures bougent sur ce plateau, même sans figurine.
pub fn scenes_animated(_input: &BoardInput<'_>) -> bool {
    false
}
