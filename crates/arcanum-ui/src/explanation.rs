//! Explications du tutoriel à la première occurrence (spec #157) : après les tours guidés, la
//! bulle explique une situation la première fois qu'elle se présente. Le moteur n'en sait rien :
//! chaque situation se lit dans la vue et les actions légales.

use arcanum_core::{
    Action, CardId, CombatPhase, DeedCard, Feature, Hex, PlayerView, Site, TacticSlot, TimeOfDay,
};

use crate::{Command, TutorialTarget};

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

fn round_end(_: &PlayerView, legal: &[Action]) -> bool {
    legal.contains(&Action::AnnounceEndOfRound)
}

fn new_round(view: &PlayerView, _: &[Action]) -> bool {
    view.round >= 2 && !view.tactic_choice.is_empty()
}

fn night(view: &PlayerView, _: &[Action]) -> bool {
    view.time_of_day == TimeOfDay::Night
}

/// Le joueur fantôme a annoncé la fin de la manche : dernier tour du joueur.
fn dummy_round_end(view: &PlayerView, _: &[Action]) -> bool {
    view.dummy.as_ref().is_some_and(|dummy| dummy.announced)
}

/// La première carte de la main qui satisfait `kind`.
fn first_in_hand(view: &PlayerView, kind: fn(DeedCard) -> bool) -> Option<CardId> {
    view.hand.iter().copied().find(|id| kind(id.card()))
}

fn is_wound(card: DeedCard) -> bool {
    card == DeedCard::Wound
}

fn is_spell(card: DeedCard) -> bool {
    matches!(card, DeedCard::Spell(_))
}

fn is_artifact(card: DeedCard) -> bool {
    matches!(card, DeedCard::Artifact(_))
}

fn wound(view: &PlayerView, _: &[Action]) -> bool {
    first_in_hand(view, is_wound).is_some()
}

/// Spec #221 : Blessure en main au début du tour, quand le Repos est encore possible.
fn rest(view: &PlayerView, _: &[Action]) -> bool {
    view.can_rest && first_in_hand(view, is_wound).is_some()
}

fn spell(view: &PlayerView, _: &[Action]) -> bool {
    first_in_hand(view, is_spell).is_some()
}

fn artifact(view: &PlayerView, _: &[Action]) -> bool {
    first_in_hand(view, is_artifact).is_some()
}

/// La phase du combat en cours, pas encore fini.
fn phase(view: &PlayerView) -> Option<CombatPhase> {
    view.combat
        .as_ref()
        .filter(|combat| !combat.ended)
        .map(|combat| combat.phase)
}

fn combat_ranged(view: &PlayerView, _: &[Action]) -> bool {
    phase(view) == Some(CombatPhase::RangedAndSiege)
}

fn combat_block(view: &PlayerView, _: &[Action]) -> bool {
    phase(view) == Some(CombatPhase::Block)
}

/// Phase des dégâts avec une attaque non parée : un combat sans dégâts garde l'explication.
fn combat_damage(view: &PlayerView, _: &[Action]) -> bool {
    phase(view) == Some(CombatPhase::AssignDamage)
        && view.combat.as_ref().is_some_and(|combat| {
            combat
                .enemies
                .iter()
                .any(|enemy| !enemy.defeated && !enemy.blocked)
        })
}

fn combat_attack(view: &PlayerView, _: &[Action]) -> bool {
    phase(view) == Some(CombatPhase::Attack)
}

fn odd_level(view: &PlayerView, _: &[Action]) -> bool {
    view.level >= 3
}

/// Le site du genre `kind`, encore à visiter ou à conquérir, sur la case de la figurine ou à côté.
fn site_near(view: &PlayerView, kind: fn(Site) -> bool) -> Option<Hex> {
    let figure = view.figure?;
    std::iter::once(figure)
        .chain(figure.neighbors())
        .find(|&hex| {
            matches!(
                view.map.space(hex).and_then(|space| space.feature),
                Some(Feature::Site(site)) if kind(site) && still_open(view, site, hex)
            )
        })
}

/// Un monastère incendié, un site conquis ou des ruines vidées n'ont plus rien à expliquer.
fn still_open(view: &PlayerView, site: Site, hex: Hex) -> bool {
    match site {
        Site::Monastery => !view.burned_monasteries.contains(&hex),
        Site::Ruins => view.ruins.contains_key(&hex),
        Site::MagicalGlade => true,
        _ => !view.shields.contains_key(&hex),
    }
}

fn is_monastery(site: Site) -> bool {
    site == Site::Monastery
}

fn is_mage_tower(site: Site) -> bool {
    site == Site::MageTower
}

fn is_keep(site: Site) -> bool {
    site == Site::Keep
}

fn is_glade(site: Site) -> bool {
    site == Site::MagicalGlade
}

fn is_dungeon(site: Site) -> bool {
    matches!(site, Site::Dungeon | Site::Tomb)
}

fn is_den(site: Site) -> bool {
    matches!(site, Site::MonsterDen | Site::SpawningGrounds)
}

fn is_ruins(site: Site) -> bool {
    site == Site::Ruins
}

/// Le genre de site d'une explication de site.
fn site_kind(id: &str) -> Option<fn(Site) -> bool> {
    Some(match id {
        "site_monastery" => is_monastery,
        "site_mage_tower" => is_mage_tower,
        "site_keep" => is_keep,
        "site_glade" => is_glade,
        "site_dungeon" => is_dungeon,
        "site_den" => is_den,
        "site_ruins" => is_ruins,
        _ => return None,
    })
}

fn site_monastery(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_monastery).is_some()
}

fn site_mage_tower(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_mage_tower).is_some()
}

fn site_keep(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_keep).is_some()
}

fn site_glade(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_glade).is_some()
}

fn site_dungeon(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_dungeon).is_some()
}

fn site_den(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_den).is_some()
}

fn site_ruins(view: &PlayerView, _: &[Action]) -> bool {
    site_near(view, is_ruins).is_some()
}

fn city_revealed(view: &PlayerView, _: &[Action]) -> bool {
    !view.cities.is_empty()
}

/// Les explications, dans l'ordre du tableau de la spec #157 : la première vraie s'affiche.
pub const EXPLANATIONS: [Explanation; 22] = [
    explain("round_end", round_end),
    explain("dummy_round_end", dummy_round_end),
    explain("new_round", new_round),
    explain("night", night),
    explain("night_source", night),
    explain("wound", wound),
    explain("rest", rest),
    explain("combat_ranged", combat_ranged),
    explain("combat_block", combat_block),
    explain("combat_damage", combat_damage),
    explain("combat_attack", combat_attack),
    explain("odd_level", odd_level),
    explain("spell", spell),
    explain("artifact", artifact),
    explain("site_monastery", site_monastery),
    explain("site_mage_tower", site_mage_tower),
    explain("site_keep", site_keep),
    explain("site_glade", site_glade),
    explain("site_dungeon", site_dungeon),
    explain("site_den", site_den),
    explain("site_ruins", site_ruins),
    explain("city_revealed", city_revealed),
];

/// L'explication `id` de la liste.
pub fn explanation(id: &str) -> Option<&'static Explanation> {
    EXPLANATIONS.iter().find(|explanation| explanation.id == id)
}

/// Les éléments surlignés par l'explication `id` (spec #157, tableau « Les explications ») ;
/// vide : bulle au centre.
pub(crate) fn targets(id: &str, view: &PlayerView) -> Vec<TutorialTarget> {
    let card = |kind| first_in_hand(view, kind).map(TutorialTarget::Card);
    let target = match id {
        // Le deck à zéro d'abord, que pointe la bulle ; le bouton d'annonce aussi surligné.
        "round_end" => {
            return vec![
                TutorialTarget::Deck,
                TutorialTarget::Button(Command::OpenAnnounce),
            ];
        }
        "dummy_round_end" => Some(TutorialTarget::DummyPiles),
        "new_round" => {
            return view
                .tactic_choice
                .iter()
                .filter(|(_, slot)| *slot == TacticSlot::Available)
                .map(|(tactic, _)| TutorialTarget::Button(Command::SelectTactic(*tactic)))
                .collect();
        }
        "night" => Some(TutorialTarget::Round),
        "night_source" => Some(TutorialTarget::Source),
        "wound" => card(is_wound),
        "rest" => Some(TutorialTarget::Button(Command::OpenEndTurn)),
        "spell" => card(is_spell),
        "artifact" => card(is_artifact),
        "combat_ranged" => Some(TutorialTarget::Phase(0)),
        "combat_block" => Some(TutorialTarget::Phase(1)),
        "combat_damage" => Some(TutorialTarget::Phase(2)),
        "combat_attack" => Some(TutorialTarget::Phase(3)),
        "city_revealed" => view.cities.keys().next().copied().map(TutorialTarget::Hex),
        _ => site_kind(id)
            .and_then(|kind| site_near(view, kind))
            .map(TutorialTarget::Hex),
    };
    target.into_iter().collect()
}
