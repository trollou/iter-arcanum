//! Spec #523 : depuis quand chaque héros est posé sur sa case, pour compter ses séquences.
//! L'écran reste une fonction pure du temps ; l'application retient ces instants d'une image à
//! l'autre, comme le début du trajet.

use std::collections::BTreeMap;

use arcanum_core::{Hex, PlayerId};

use super::animation::{HeroWalk, walk_to};
use super::hero_pose::FLOURISH_PERIOD;
use super::screen::BoardInput;

/// L'instant d'arrivée d'un joueur sur sa case : dans le futur pendant qu'il y marche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeroArrival {
    pub player: PlayerId,
    pub hex: Hex,
    pub at: f64,
}

/// Ce que l'application retient des arrivées d'une image à l'autre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeroArrivals {
    known: Vec<HeroArrival>,
}

impl HeroArrivals {
    /// Les arrivées à passer au plateau pour cette image (`BoardInput::arrivals`).
    pub fn update(&mut self, input: &BoardInput<'_>) -> &[HeroArrival] {
        let figures: BTreeMap<PlayerId, Hex> = input
            .others
            .iter()
            .filter_map(|other| Some((other.player, other.figure?)))
            .chain(input.figure.map(|figure| (input.viewer, figure)))
            .collect();
        // D7 : au départ, les séquences se suivent d'un joueur à l'autre.
        let stagger = FLOURISH_PERIOD / figures.len() as f64;
        self.known = figures
            .into_iter()
            .enumerate()
            .map(|(place, (player, hex))| {
                let known = self.known.iter().find(|known| known.player == player);
                let at = match known {
                    // L1 : seule sa propre case compte, pas le trajet d'un autre.
                    Some(known) if known.hex == hex => known.at,
                    Some(_) => walk_to(input, player, hex)
                        .as_ref()
                        .map_or(input.time, HeroWalk::end),
                    None => input.time + stagger * place as f64,
                };
                HeroArrival { player, hex, at }
            })
            .collect();
        &self.known
    }
}
