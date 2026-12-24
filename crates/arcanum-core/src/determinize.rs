//! Spec #302 : la déterminisation, un état plausible où tout ce que le joueur ne voit pas est tiré
//! de nouveau parmi ce qui reste possible.

use crate::{GameState, SimNode};

impl SimNode {
    /// Spec #302 : un état tiré, sans plus aucun secret de la partie ; `seed` vient du joueur.
    pub fn determinize(&self, _seed: u64) -> GameState {
        todo!("spec #302")
    }
}
