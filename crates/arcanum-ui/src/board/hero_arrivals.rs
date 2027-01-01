//! Spec #523 : depuis quand chaque héros est posé sur sa case, pour compter ses séquences.
//! L'écran reste une fonction pure du temps ; l'application retient ces instants d'une image à
//! l'autre, comme le début du trajet.

use arcanum_core::{Hex, PlayerId};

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
    pub fn update(&mut self, _input: &BoardInput<'_>) -> &[HeroArrival] {
        &self.known
    }
}
