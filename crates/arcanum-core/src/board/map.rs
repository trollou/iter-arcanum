//! Plateau de jeu : les tuiles posées et leurs emplacements (spec 010).

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use super::hex::Hex;
use super::position::TilePosition;
use super::tile::{BasicColor, Feature, Site, SpaceContent, TileId, tile};

/// Refus de poser une tuile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum MapError {
    #[error("l'emplacement {0:?} est déjà occupé")]
    PositionOccupied(TilePosition),
    #[error("la tuile {0:?} est déjà sur le plateau de jeu")]
    TileAlreadyPlaced(TileId),
    #[error("la tuile {0:?} n'existe pas dans le jeu de base")]
    UnknownTile(TileId),
}

/// Plateau de jeu : tuiles posées, chacune à un emplacement. Ne vérifie pas les
/// règles d'exploration (spec 015).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Map {
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    tiles: BTreeMap<TilePosition, TileId>,
    /// Spec #442 : les tuiles tournées, en sixièmes de tour.
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    rotations: BTreeMap<TilePosition, u8>,
    /// La couleur des cités en jeu : celle de leur carte, que la tuile imprime sauf avec les cités
    /// au hasard (MKUE p. 16, *Random Cities* ; spec #438).
    #[serde(serialize_with = "crate::serde_pairs::serialize")]
    cities: BTreeMap<Hex, BasicColor>,
}

impl Map {
    pub fn new() -> Map {
        Map::default()
    }

    pub fn place(&mut self, id: TileId, position: TilePosition) -> Result<(), MapError> {
        if tile(id).is_none() {
            return Err(MapError::UnknownTile(id));
        }
        if self.tiles.contains_key(&position) {
            return Err(MapError::PositionOccupied(position));
        }
        if self
            .tiles
            .values()
            .any(|placed| placed.same_physical_tile(id))
        {
            return Err(MapError::TileAlreadyPlaced(id));
        }
        self.tiles.insert(position, id);
        Ok(())
    }

    /// Contenu de la case, ou rien si aucune tuile n'y est posée. Une cité en jeu y a la couleur de
    /// sa carte, et y remplace ce que la tuile imprime, moitié droite d'une Mégapole comprise (MKUE
    /// p. 18, *Megapolis* ; spec #502).
    pub fn space(&self, hex: Hex) -> Option<SpaceContent> {
        let mut space = self.printed_space(hex)?;
        if let Some(color) = self.cities.get(&hex) {
            space.feature = Some(Feature::Site(Site::City(*color)));
        }
        Some(space)
    }

    /// Ce que la tuile imprime sur la case.
    fn printed_space(&self, hex: Hex) -> Option<SpaceContent> {
        let position = TilePosition::containing(hex);
        let definition = tile(*self.tiles.get(&position)?)?;
        position
            .hexes()
            .into_iter()
            .zip(definition.spaces(self.rotation(position)))
            .find_map(|(at, space)| (at == hex).then_some(space))
    }

    /// Spec #442 : tourne la tuile posée là.
    pub fn rotate(&mut self, position: TilePosition, rotation: u8) {
        self.rotations.insert(position, rotation % 6);
    }

    /// Spec #442 : de combien de sixièmes de tour est tournée la tuile posée là.
    pub fn rotation(&self, position: TilePosition) -> u8 {
        self.rotations.get(&position).copied().unwrap_or(0)
    }

    /// La cité de `hex` entre en jeu : sa case porte désormais la cité de cette couleur (spec #438).
    pub(crate) fn set_city(&mut self, hex: Hex, color: BasicColor) {
        self.cities.insert(hex, color);
    }

    /// La tuile posée à cet emplacement, s'il y en a une.
    pub fn tile_at(&self, position: TilePosition) -> Option<TileId> {
        self.tiles.get(&position).copied()
    }

    /// Les tuiles posées, par emplacement.
    pub fn tiles(&self) -> impl Iterator<Item = (TilePosition, TileId)> + '_ {
        self.tiles.iter().map(|(position, tile)| (*position, *tile))
    }

    /// Emplacements libres voisins d'au moins une tuile posée, ordonnés par emplacement.
    pub fn free_neighbor_positions(&self) -> Vec<TilePosition> {
        let free: BTreeSet<TilePosition> = self
            .tiles
            .keys()
            .flat_map(|position| position.neighbors())
            .filter(|position| !self.tiles.contains_key(position))
            .collect();
        free.into_iter().collect()
    }
}
