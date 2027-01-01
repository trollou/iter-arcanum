//! Cités (spec 062) : l'état d'une cité révélée ; Mégapole, deux moitiés d'une même cité (spec #502).

use std::collections::BTreeMap;

use crate::{BasicColor, Hex, PlayerId};

/// Les couleurs d'une cité : une, ou celles des deux moitiés d'une Mégapole (spec #502).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub struct CityColors {
    first: BasicColor,
    second: Option<BasicColor>,
}

impl CityColors {
    pub fn new(first: BasicColor, second: Option<BasicColor>) -> CityColors {
        CityColors { first, second }
    }

    pub fn contains(self, color: BasicColor) -> bool {
        self.iter().any(|one| one == color)
    }

    /// La moitié gauche d'abord.
    pub fn iter(self) -> impl Iterator<Item = BasicColor> {
        std::iter::once(self.first).chain(self.second)
    }
}

impl From<BasicColor> for CityColors {
    fn from(color: BasicColor) -> CityColors {
        CityColors::new(color, None)
    }
}

/// La moitié droite d'une Mégapole (MKUE p. 18, *Megapolis* ; spec #502).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CityHalf {
    pub hex: Hex,
    pub color: BasicColor,
    pub level: u8,
}

/// Une cité révélée : sa couleur, son niveau, ses Boucliers et son Seigneur (MKUE p. 7, 5.g ;
/// p. 10, *City Assaults* ; spec 062). Ses défenseurs restent dans les jetons d'ennemis du plateau.
///
/// Spec #502 : une Mégapole est une seule cité, rangée à la case de sa moitié gauche, dont `color` et
/// `level` sont ceux.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CityState {
    pub color: BasicColor,
    pub level: u8,
    /// Les Boucliers posés sur la cité, dans l'ordre : le joueur de chacun (MKUE p. 10, 1.a).
    pub shields: Vec<crate::PlayerId>,
    /// Le Seigneur de la cité, une fois conquise (MKUE p. 10, *City Assaults* 2).
    pub leader: Option<PlayerId>,
    /// Spec #502 : la moitié droite d'une Mégapole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<CityHalf>,
    /// Maquette #440 : amie, ouverte à tous, sans Seigneur.
    #[serde(default)]
    pub friendly: bool,
}

/// La cité de cette case, depuis l'une ou l'autre moitié d'une Mégapole (spec #502), et la case où elle
/// est rangée.
pub fn city_of(cities: &BTreeMap<Hex, CityState>, hex: Hex) -> Option<(Hex, &CityState)> {
    cities
        .iter()
        .find(|(home, city)| city.hexes(**home).any(|one| one == hex))
        .map(|(home, city)| (*home, city))
}

impl CityState {
    /// Une cité qui entre en jeu, sans Bouclier.
    pub fn new(color: BasicColor, level: u8) -> CityState {
        CityState {
            color,
            level,
            shields: Vec::new(),
            leader: None,
            second: None,
            friendly: false,
        }
    }

    /// Les couleurs de la cité, des deux moitiés d'une Mégapole.
    pub fn colors(&self) -> CityColors {
        CityColors::new(self.color, self.second.map(|half| half.color))
    }

    /// Le niveau de la cité entière : la somme des deux moitiés d'une Mégapole (MKUE p. 18).
    pub fn total_level(&self) -> u8 {
        self.level + self.second.map_or(0, |half| half.level)
    }

    /// Les cases de la cité rangée à `home`, la moitié gauche d'abord.
    pub fn hexes(&self, home: Hex) -> impl Iterator<Item = Hex> + use<> {
        std::iter::once(home).chain(self.second.map(|half| half.hex))
    }

    /// Vrai une fois conquise.
    pub fn is_conquered(&self) -> bool {
        self.leader.is_some() || self.friendly
    }

    /// Le Seigneur qu'auraient ces Boucliers : le joueur qui en a le plus, à égalité celui du
    /// premier posé (MKUE p. 10, *City Assaults* 2 ; spec 062).
    pub fn leader_of(shields: &[PlayerId]) -> Option<PlayerId> {
        let count = |player: PlayerId| shields.iter().filter(|&&owner| owner == player).count();
        let most = shields.iter().map(|&player| count(player)).max()?;
        shields
            .iter()
            .copied()
            .find(|&player| count(player) == most)
    }

    /// Le nombre de Boucliers de ce joueur sur la cité.
    pub fn shields_of(&self, player: PlayerId) -> usize {
        self.shields
            .iter()
            .filter(|&&owner| owner == player)
            .count()
    }
}
