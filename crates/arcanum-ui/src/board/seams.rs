//! Jonctions entre terrains (spec #531) : le fondu entre deux sols, calculé, et les rives au bord de l'eau, en images.

use std::collections::{BTreeMap, BTreeSet};

use arcanum_core::{Direction, Hex, Map, MapShape, Terrain, TilePosition};
use eframe::egui::{Color32, Pos2, Rect, Vec2, vec2};

use super::camera::BOARD_TILT;
use super::geometry::{hex_center, hex_corners};
use super::images::{FORBIDDEN_COLOR, ImageId, terrain_color};
use super::screen::{BoardInput, EDGE_DIRECTIONS, HexDrawing};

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

/// Demi-largeur du fondu : au-delà, un sol reste seul (D10). En rayons de case, comme toute longueur ici.
const BLEND_HALF_WIDTH: f32 = 0.26;
/// Écart le plus grand entre le milieu du fondu et le bord.
const RIPPLE: f32 = 0.08;
/// Subdivisions d'un côté de case pour le maillage : assez pour que la pente du fondu reste lisse.
const MESH_STEPS: usize = 10;
/// Distance du centre d'une case à ses bords.
const INNER_RADIUS: f32 = 0.866_025_4;
/// Ce qu'une image de rive montre autour de sa case (`MARGE` de `scripts/figurines/rives.js`).
const BANK_MARGIN: f32 = 0.4;

const LANDS: [Terrain; 7] = [
    Terrain::Plains,
    Terrain::Hills,
    Terrain::Forest,
    Terrain::Wasteland,
    Terrain::Desert,
    Terrain::Swamp,
    Terrain::Mountain,
];

impl SeamGround {
    /// Le sol d'une case ; aucun là où une tuile peut encore venir (C21).
    fn at(map: &Map, shape: MapShape, hex: Hex) -> Option<SeamGround> {
        match map.space(hex) {
            Some(content) => Some(SeamGround::Tile(content.terrain)),
            None if shape.allows(TilePosition::containing(hex)) => None,
            None => Some(SeamGround::ForbiddenSea),
        }
    }

    fn is_water(self) -> bool {
        matches!(
            self,
            SeamGround::ForbiddenSea | SeamGround::Tile(Terrain::Lake | Terrain::Sea)
        )
    }

    fn color(self) -> Color32 {
        match self {
            SeamGround::Tile(terrain) => terrain_color(terrain),
            SeamGround::ForbiddenSea => FORBIDDEN_COLOR,
        }
    }
}

/// La case, puis ses voisines qui se fondent avec elle : sols entre eux, eaux entre elles.
fn blended_spaces(map: &Map, shape: MapShape, hex: Hex) -> Vec<(SeamGround, Pos2)> {
    let Some(own) = SeamGround::at(map, shape, hex) else {
        return vec![];
    };
    let around = EDGE_DIRECTIONS
        .into_iter()
        .map(|direction| hex.neighbor(direction))
        .filter_map(|neighbor| Some((SeamGround::at(map, shape, neighbor)?, hex_center(neighbor))))
        .filter(|(ground, _)| ground.is_water() == own.is_water());
    std::iter::once((own, hex_center(hex)))
        .chain(around)
        .collect()
}

/// L'ondulation du fondu : une fonction du point seul, pour que deux cases voisines la partagent (C22).
fn ripple(point: Pos2) -> Vec2 {
    let (x, y) = (point.x * 100.0, point.y * 100.0);
    let wave = vec2(
        0.65 * (x * 0.071 + y * 0.043 + 1.3).sin() + 0.35 * (x * -0.06 + y * 0.148 + 0.4).sin(),
        0.65 * (x * 0.052 - y * 0.083 + 4.1).sin() + 0.35 * (x * 0.151 + y * 0.049 + 2.2).sin(),
    );
    RIPPLE * wave / wave.length().max(1.0)
}

/// Poids d'une case en un point, d'après la distance à son bord : 1 dedans, 1/2 sur le bord, 0 dehors.
fn weight(center: Pos2, point: Pos2) -> f32 {
    let from = point - center;
    let outside = [
        vec2(0.5, -INNER_RADIUS),
        vec2(1.0, 0.0),
        vec2(0.5, INNER_RADIUS),
    ]
    .into_iter()
    .map(|normal| from.dot(normal).abs() - INNER_RADIUS)
    .fold(f32::MIN, f32::max);
    let t = (0.5 - outside / (2.0 * BLEND_HALF_WIDTH)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn shares_in(spaces: &[(SeamGround, Pos2)], point: Pos2) -> Vec<(SeamGround, f32)> {
    let moved = point + ripple(point);
    let mut shares: Vec<(SeamGround, f32)> = vec![];
    for (ground, center) in spaces {
        let weight = weight(*center, moved);
        match shares.iter_mut().find(|(known, _)| known == ground) {
            Some((_, share)) => *share += weight,
            None => shares.push((*ground, weight)),
        }
    }
    let total: f32 = shares.iter().map(|(_, share)| share).sum();
    for (_, share) in &mut shares {
        *share /= total;
    }
    shares
}

/// Part de chaque sol en un point de `hex`, de somme 1, celle de la case en premier. Vide pour une
/// case sans sol.
pub fn seam_shares(map: &Map, shape: MapShape, hex: Hex, point: Pos2) -> Vec<(SeamGround, f32)> {
    shares_in(&blended_spaces(map, shape, hex), point)
}

/// Les fondus des cases déjà affichées, gardés tant que la carte ne change pas.
#[derive(Debug, Default)]
pub struct TerrainBlends {
    board: Option<(Map, MapShape)>,
    meshes: BTreeMap<Hex, BlendMesh>,
}

impl TerrainBlends {
    /// Calcule les fondus qui manquent pour ces jonctions, tous si la carte a changé.
    pub fn update(&mut self, map: &Map, shape: MapShape, seams: &[TerrainSeam]) {
        if self
            .board
            .as_ref()
            .is_none_or(|(known, of)| known != map || *of != shape)
        {
            self.meshes.clear();
            self.board = Some((map.clone(), shape));
        }
        for seam in seams.iter().filter(|seam| seam.kind == SeamKind::Blend) {
            if !self.meshes.contains_key(&seam.hex)
                && let Some(mesh) = blend_mesh(map, shape, seam.hex)
            {
                self.meshes.insert(seam.hex, mesh);
            }
        }
    }

    pub fn get(&self, hex: &Hex) -> Option<&BlendMesh> {
        self.meshes.get(hex)
    }
}

/// Le fondu de la case, s'il y en a un : en chaque point, la couleur de ses voisines, aussi opaque
/// que leur part. Une seule couche, quels que soient les terrains.
pub fn blend_mesh(map: &Map, shape: MapShape, hex: Hex) -> Option<BlendMesh> {
    let spaces = blended_spaces(map, shape, hex);
    let own = spaces.first()?.0;
    if spaces.iter().all(|(ground, _)| *ground == own) {
        return None;
    }
    let mut mesh = BlendMesh::default();
    let center = hex_center(hex);
    let corners = hex_corners(hex);
    // Un secteur de la case par côté, en rangées de triangles ; ses points sont ceux du secteur et
    // de la case d'à côté, donc sans fente.
    for side in 0..6 {
        let (to_first, along) = (
            (corners[side] - center) / MESH_STEPS as f32,
            (corners[(side + 1) % 6] - corners[side]) / MESH_STEPS as f32,
        );
        let first = mesh.points.len() as u32;
        for row in 0..=MESH_STEPS {
            for column in 0..=row {
                let point = center + to_first * row as f32 + along * column as f32;
                mesh.points.push(point);
                mesh.colors.push(neighbor_color(&shares_in(&spaces, point)));
            }
        }
        let index = |row: usize, column: usize| first + (row * (row + 1) / 2 + column) as u32;
        for row in 0..MESH_STEPS {
            for column in 0..=row {
                let (a, b) = (index(row + 1, column), index(row + 1, column + 1));
                mesh.triangles.push([index(row, column), a, b]);
                if column < row {
                    mesh.triangles
                        .push([index(row, column), b, index(row, column + 1)]);
                }
            }
        }
    }
    Some(without_clear_parts(mesh))
}

/// Sans les triangles transparents ni les points qu'ils laissent seuls : le cœur de la case, et les
/// côtés sans fondu. Ce qui reste est repeint à chaque image.
fn without_clear_parts(mesh: BlendMesh) -> BlendMesh {
    let mut kept = BlendMesh::default();
    let mut renumbered = vec![None; mesh.points.len()];
    for triangle in mesh.triangles {
        if triangle.iter().all(|at| mesh.colors[*at as usize].a() == 0) {
            continue;
        }
        kept.triangles.push(triangle.map(|at| {
            let at = at as usize;
            *renumbered[at].get_or_insert_with(|| {
                kept.points.push(mesh.points[at]);
                kept.colors.push(mesh.colors[at]);
                kept.points.len() as u32 - 1
            })
        }));
    }
    kept
}

/// La couleur des autres sols que le premier, aussi opaque que leur part.
fn neighbor_color(shares: &[(SeamGround, f32)]) -> Color32 {
    let mut mixed = [0.0; 4];
    for (ground, share) in shares.iter().skip(1) {
        for (sum, channel) in mixed.iter_mut().zip(ground.color().to_array()) {
            *sum += share * f32::from(channel);
        }
    }
    let [red, green, blue, alpha] = mixed.map(|channel| channel.round() as u8);
    Color32::from_rgba_premultiplied(red, green, blue, alpha)
}

/// Les fichiers des six côtés, dans l'ordre d'`EDGE_DIRECTIONS`, avec puis sans roseaux.
const SHORE_STEMS: [&str; 6] = ["ne", "e", "se", "sw", "w", "nw"];
const SHORE_BY_SEA_STEMS: [&str; 6] = ["ne-sea", "e-sea", "se-sea", "sw-sea", "w-sea", "nw-sea"];

fn shallows_image(by_lake: bool, side: usize) -> ImageId {
    let dir = if by_lake { "shore/lake" } else { "shore/sea" };
    ImageId::new(dir, SHORE_STEMS[side])
}

/// La rive d'un sol ; aucune pour une eau.
fn bank_image(land: Terrain, by_lake: bool, side: usize) -> Option<ImageId> {
    let (dir, has_reeds) = match land {
        Terrain::Plains => ("shore/plains", true),
        Terrain::Forest => ("shore/forest", true),
        Terrain::Hills => ("shore/hills", false),
        Terrain::Desert => ("shore/desert", false),
        Terrain::Wasteland => ("shore/wasteland", false),
        Terrain::Swamp => ("shore/swamp", false),
        Terrain::Mountain => ("shore/mountain", false),
        Terrain::Lake | Terrain::Sea => return None,
    };
    // D11 : pas de roseaux au bord de la mer.
    let stems = if has_reeds && !by_lake {
        SHORE_BY_SEA_STEMS
    } else {
        SHORE_STEMS
    };
    Some(ImageId::new(dir, stems[side]))
}

/// Les 66 images de rives : six par sol, six de plus sans roseaux là où il y en a, six par eau.
pub fn shore_images() -> Vec<ImageId> {
    let images: BTreeSet<ImageId> = (0..6)
        .flat_map(|side| {
            [true, false].into_iter().flat_map(move |by_lake| {
                LANDS
                    .into_iter()
                    .filter_map(move |land| bank_image(land, by_lake, side))
                    .chain([shallows_image(by_lake, side)])
            })
        })
        .collect();
    images.into_iter().collect()
}

/// Les jonctions des cases affichées, dans l'ordre où les peindre : fondus, eau peu profonde, rives
/// (C23).
pub(super) fn terrain_seams(
    input: &BoardInput<'_>,
    hexes: &[HexDrawing],
    forbidden: &[HexDrawing],
) -> Vec<TerrainSeam> {
    let ground = |hex| SeamGround::at(input.map, input.shape, hex);
    let margin = BANK_MARGIN * input.camera.zoom * vec2(1.0, BOARD_TILT);
    let (mut blends, mut shallows, mut banks) = (vec![], vec![], vec![]);
    for drawing in hexes.iter().chain(forbidden) {
        let (hex, rect) = (drawing.hex, drawing.rect);
        let Some(own) = ground(hex) else {
            continue;
        };
        let mut blended = false;
        for (index, side) in EDGE_DIRECTIONS.into_iter().enumerate() {
            let Some(other) = ground(hex.neighbor(side)) else {
                continue;
            };
            let lake = SeamGround::Tile(Terrain::Lake);
            match (own, other) {
                _ if own.is_water() == other.is_water() => blended |= own != other,
                (SeamGround::Tile(land), _) if other.is_water() => {
                    if let Some(image) = bank_image(land, other == lake, index) {
                        banks.push(TerrainSeam {
                            hex,
                            kind: SeamKind::Bank { side, image },
                            rect: rect.expand2(margin),
                        });
                    }
                }
                _ => shallows.push(TerrainSeam {
                    hex,
                    kind: SeamKind::Shallows {
                        side,
                        image: shallows_image(own == lake, index),
                    },
                    rect,
                }),
            }
        }
        if blended {
            let kind = SeamKind::Blend;
            blends.push(TerrainSeam { hex, kind, rect });
        }
    }
    blends.into_iter().chain(shallows).chain(banks).collect()
}
