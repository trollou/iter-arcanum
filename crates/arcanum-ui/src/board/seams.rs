//! Jonctions entre terrains (spec #531) : le fondu entre deux sols, calculé, et les rives au bord de l'eau, en images.

use arcanum_core::{Direction, Hex, Map, MapShape, Terrain};
use eframe::egui::{Color32, Pos2, Rect};

use super::ImageId;
use super::screen::{BoardInput, HexDrawing};

/// Le sol d'une case, du point de vue de ses voisines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamGround {
    Tile(Terrain),
    /// La mer au-delà de la côte, là où la forme du plateau interdit une tuile.
    ForbiddenSea,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamKind {
    /// Les couleurs des voisines par-dessus le sol de la case ([`blend_mesh`]).
    Blend,
    /// L'eau peu profonde d'une case d'eau, le long d'un sol.
    Shallows { side: Direction, image: ImageId },
    /// La rive d'un sol, qui déborde sur l'eau voisine.
    Bank { side: Direction, image: ImageId },
}

/// Jonction d'une case avec ses voisines de terrain différent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainSeam {
    pub hex: Hex,
    pub kind: SeamKind,
    /// Où va l'image ; pour un fondu, le rectangle de la case.
    pub rect: Rect,
}

/// Le fondu d'une case, dans le repère du plateau : il ne change pas avec la caméra.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlendMesh {
    pub points: Vec<Pos2>,
    pub colors: Vec<Color32>,
    pub triangles: Vec<[u32; 3]>,
}

/// Part de chaque sol en un point de `hex`, de somme 1. Vide pour une case sans sol.
pub fn seam_shares(
    _map: &Map,
    _shape: MapShape,
    _hex: Hex,
    _point: Pos2,
) -> Vec<(SeamGround, f32)> {
    vec![]
}

/// Le fondu de la case, s'il y en a un.
pub fn blend_mesh(_map: &Map, _shape: MapShape, _hex: Hex) -> Option<BlendMesh> {
    None
}

/// Les 66 images de rives : six par sol, six de plus sans roseaux là où il y en a, six par eau.
pub fn shore_images() -> Vec<ImageId> {
    vec![]
}

/// Les jonctions des cases affichées, dans l'ordre où les peindre (C23).
pub(super) fn terrain_seams(
    _input: &BoardInput<'_>,
    _hexes: &[HexDrawing],
    _forbidden: &[HexDrawing],
) -> Vec<TerrainSeam> {
    vec![]
}
