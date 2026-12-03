//! Tutoriel guidé (spec #156) : la partie imposée et le script des étapes, côté client. Le
//! moteur n'en sait rien : la session filtre les actions légales et lit la vue.

use arcanum_core::{GameConfig, Hero, Scenario};

/// Q2 : graine choisie par l'essai de faisabilité (Paysans dans l'offre, Chevaucheurs de loups à
/// côté du village).
pub const TUTORIAL_SEED: u64 = 4;
pub const TUTORIAL_HERO: Hero = Hero::Tovak;

/// La partie du tutoriel : Première reconnaissance, Tovak, graine 4, sans joueur fantôme.
pub fn tutorial_config() -> GameConfig {
    GameConfig {
        seed: TUTORIAL_SEED,
        scenario: Scenario::first_reconnaissance().without_dummy(),
        hero: TUTORIAL_HERO,
        dummy_hero: Default::default(),
    }
}
