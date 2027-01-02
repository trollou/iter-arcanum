//! Spec #531 : les petites créatures des cases vides.

use arcanum_core::{Hex, Terrain};

use super::scene::HexScene;

/// Une paire de tuiles fait sortir une créature toutes les 5 s (D2).
pub const CRITTER_PERIOD: f64 = 5.0;

/// La créature de ce terrain, `seconds` secondes après sa sortie numéro `outing`.
pub fn critter_scene(
    _terrain: Terrain,
    _hex: Hex,
    _outing: u64,
    _seconds: f64,
) -> Option<HexScene> {
    None
}
