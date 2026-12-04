//! Explications du tutoriel à la première occurrence (spec #157) : après les tours guidés, la
//! bulle explique une situation la première fois qu'elle se présente. Le moteur n'en sait rien :
//! chaque situation se lit dans la vue et les actions légales.

use arcanum_core::{Action, PlayerView};

use crate::TutorialTarget;

/// Une explication : son identifiant (texte `tutorial.explain.<id>`) et sa situation.
#[derive(Clone, Copy, Debug)]
pub struct Explanation {
    pub id: &'static str,
    /// Vraie quand l'explication vient, lue dans la vue et les actions légales du moteur.
    pub applies: fn(&PlayerView, &[Action]) -> bool,
}

const fn explain(id: &'static str, applies: fn(&PlayerView, &[Action]) -> bool) -> Explanation {
    Explanation { id, applies }
}

fn never(_: &PlayerView, _: &[Action]) -> bool {
    false
}

/// Les explications, dans l'ordre du tableau de la spec #157 : la première vraie s'affiche.
pub const EXPLANATIONS: [Explanation; 19] = [
    explain("round_end", never),
    explain("new_round", never),
    explain("night", never),
    explain("wound", never),
    explain("combat_ranged", never),
    explain("combat_block", never),
    explain("combat_damage", never),
    explain("combat_attack", never),
    explain("odd_level", never),
    explain("spell", never),
    explain("artifact", never),
    explain("site_monastery", never),
    explain("site_mage_tower", never),
    explain("site_keep", never),
    explain("site_glade", never),
    explain("site_dungeon", never),
    explain("site_den", never),
    explain("site_ruins", never),
    explain("city_revealed", never),
];

/// L'explication `id` de la liste.
pub fn explanation(id: &str) -> Option<&'static Explanation> {
    EXPLANATIONS.iter().find(|explanation| explanation.id == id)
}

/// Les éléments surlignés par l'explication `id` ; vide : bulle au centre.
pub(crate) fn targets(_id: &str, _view: &PlayerView) -> Vec<TutorialTarget> {
    Vec::new()
}
