//! Spec #201 : la note de situation, somme pondérée de termes lus dans la vue du joueur (tableau
//! « Note de situation » de la spec). Une unité de note vaut à peu près 1 point de Gloire.

use arcanum_core::{
    CardId, CityRule, DeedCard, Hex, OpponentView, PlayerView, Scenario, TilePosition,
};

use super::params::NoteParams;

/// La note d'une vue en cours de tour : ressources du tour comprises.
pub fn note(view: &PlayerView, params: &NoteParams) -> f64 {
    turn_end_note(view, params) + params.turn * turn_resources(view)
}

/// La note à la fin du tour : les points du tour disparaissent (MKUE p. 11, *End of the Turn*).
pub fn turn_end_note(view: &PlayerView, params: &NoteParams) -> f64 {
    let scenario = view.scenario;
    let progress = round_progress(view, scenario);
    let wounds_in_hand = view
        .hand
        .iter()
        .filter(|card| card.card().is_wound())
        .count();
    params.score * view.provisional_score.total() as f64
        + params.level_progress * level_progress(view)
        + params.skill * skills(view, params)
        + params.cards * deck_quality(view, params)
        + params.wound_in_hand * wounds_in_hand as f64
        + params.units * units(view, params)
        + params.crystals * f64::from(view.inventory.total())
        + params.reputation * f64::from(view.reputation.value())
        + params.round_reserve * round_reserve(view)
        + (1.0 + params.urgency * progress)
            * (params.cities * cities(view, scenario) + params.exploration * exploration(view))
        + params.opponents * best_opponent_fame(view, scenario)
        + params.team * team_fame(view, scenario)
        + params.duel_opportunity * duel_opportunity(view, scenario, params)
}

/// La valeur d'une carte non-Blessure (catégorie, ou surcharge) ; 0 pour une Blessure.
pub fn card_value(card: DeedCard, params: &NoteParams) -> f64 {
    let values = &params.card_values;
    if let Some(&value) = values.overrides.get(&card) {
        return value;
    }
    match card {
        DeedCard::Wound => 0.0,
        DeedCard::Basic(_) => values.basic_action,
        DeedCard::Advanced(_) => values.advanced_action,
        DeedCard::Spell(_) => values.spell,
        DeedCard::Artifact(_) => values.artifact,
    }
}

/// La Gloire que rapporterait la victoire sur cet adversaire (MKUE p. 13, *Outcome* 1.a à 1.c) :
/// 1 plus 2 par niveau de moins que lui ; à niveau égal, 1 avec moins de Gloire ; sinon rien.
pub fn outcome_fame(view: &PlayerView, opponent: &OpponentView) -> f64 {
    if view.level < opponent.level {
        f64::from(1 + 2 * u32::from(opponent.level - view.level))
    } else if view.level == opponent.level && view.fame < opponent.fame {
        1.0
    } else {
        0.0
    }
}

/// Distance entre deux cases, en pas (coordonnées axiales).
pub fn distance(a: Hex, b: Hex) -> i32 {
    let (dq, dr) = (a.q - b.q, a.r - b.r);
    (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
}

fn round_progress(view: &PlayerView, scenario: Option<Scenario>) -> f64 {
    let rounds = scenario.map_or(1, |scenario| scenario.rounds()).max(1);
    f64::from(view.round) / f64::from(rounds)
}

fn level_progress(view: &PlayerView) -> f64 {
    match view.next_level_fame {
        Some(next) if next > 0 => f64::from(view.fame) / f64::from(next),
        _ => 0.0,
    }
}

fn skills(view: &PlayerView, params: &NoteParams) -> f64 {
    view.skills
        .iter()
        .map(|skill| {
            params
                .skill_overrides
                .get(&skill.skill)
                .copied()
                .unwrap_or(params.skill_value)
        })
        .sum()
}

/// Toutes les cartes du joueur : main, pioche, défausse et zone de jeu.
fn owned_cards(view: &PlayerView) -> impl Iterator<Item = CardId> + '_ {
    view.hand
        .iter()
        .chain(&view.deck_cards)
        .chain(&view.discard)
        .copied()
        .chain(view.play_area.iter().map(|played| played.card))
}

fn deck_quality(view: &PlayerView, params: &NoteParams) -> f64 {
    owned_cards(view)
        .map(|card| card_value(card.card(), params))
        .sum()
}

fn units(view: &PlayerView, params: &NoteParams) -> f64 {
    view.units
        .iter()
        .map(|unit| {
            let level = f64::from(unit.card.unit.definition().level);
            if unit.is_wounded() {
                level * params.wounded_unit_factor
            } else {
                level
            }
        })
        .sum()
}

fn round_reserve(view: &PlayerView) -> f64 {
    view.hand
        .iter()
        .chain(&view.deck_cards)
        .filter(|card| !card.card().is_wound())
        .count() as f64
}

/// Préparer un assaut : la cité non conquise la plus intéressante, `prêt / (1 + distance)`.
fn cities(view: &PlayerView, scenario: Option<Scenario>) -> f64 {
    let conquerable = scenario.is_some_and(|scenario| scenario.cities() != CityRule::Closed);
    let Some(figure) = view.figure.filter(|_| conquerable) else {
        return 0.0;
    };
    let strength = f64::from(view.level)
        + view
            .units
            .iter()
            .map(|unit| f64::from(unit.card.unit.definition().level))
            .sum::<f64>();
    view.cities
        .iter()
        .filter(|(_, city)| city.leader.is_none())
        .map(|(&hex, city)| {
            let ready = (strength / f64::from(city.level.max(1))).min(1.0);
            ready / (1.0 + f64::from(distance(figure, hex)))
        })
        .fold(0.0, f64::max)
}

/// Explorer : `1 / (1 + distance)` au plus proche emplacement libre du plateau de jeu du scénario,
/// tant que la pioche de tuiles a des tuiles.
fn exploration(view: &PlayerView) -> f64 {
    if view.tile_deck.countryside + view.tile_deck.core == 0 {
        return 0.0;
    }
    let Some(figure) = view.figure else {
        return 0.0;
    };
    let shape = view.scenario.map(|scenario| scenario.shape());
    view.map
        .free_neighbor_positions()
        .into_iter()
        .filter(|&position| shape.is_none_or(|shape| shape.allows(position)))
        .flat_map(TilePosition::hexes)
        .map(|hex| distance(figure, hex))
        .min()
        .map_or(0.0, |steps| 1.0 / (1.0 + f64::from(steps)))
}

fn competitive(view: &PlayerView, scenario: Option<Scenario>) -> bool {
    !view.opponents.is_empty() && !scenario.is_some_and(|scenario| scenario.team())
}

fn best_opponent_fame(view: &PlayerView, scenario: Option<Scenario>) -> f64 {
    if !competitive(view, scenario) {
        return 0.0;
    }
    view.opponents
        .iter()
        .map(|opponent| f64::from(opponent.fame))
        .fold(0.0, f64::max)
}

fn team_fame(view: &PlayerView, scenario: Option<Scenario>) -> f64 {
    if !scenario.is_some_and(|scenario| scenario.team()) {
        return 0.0;
    }
    view.opponents
        .iter()
        .map(|teammate| f64::from(teammate.fame))
        .sum()
}

/// Attaquer un héros proche qui a peu de cartes : la meilleure Gloire d'issue, pondérée par sa main
/// et la distance (au plus 2 cases).
fn duel_opportunity(view: &PlayerView, scenario: Option<Scenario>, params: &NoteParams) -> f64 {
    if !scenario.is_some_and(|scenario| scenario.player_combat()) {
        return 0.0;
    }
    let Some(figure) = view.figure else {
        return 0.0;
    };
    let reference = params.duel_reference_hand.max(1.0);
    view.opponents
        .iter()
        .filter_map(|opponent| {
            let steps = distance(figure, opponent.figure?);
            (steps <= 2).then(|| {
                let weakness = (1.0 - opponent.hand_size as f64 / reference).max(0.0);
                outcome_fame(view, opponent) * weakness / (1.0 + f64::from(steps))
            })
        })
        .fold(0.0, f64::max)
}

/// Les ressources du tour : points, mana, attaque et parade accumulées, moins les Blessures
/// attendues des attaques non parées.
fn turn_resources(view: &PlayerView) -> f64 {
    let points = |points: &arcanum_core::ElementPoints| {
        f64::from(points.physical + points.fire + points.ice + points.cold_fire)
    };
    let in_progress = view
        .combat
        .as_ref()
        .and_then(|combat| combat.in_progress.as_ref())
        .map_or(0.0, |progress| match progress {
            arcanum_core::InProgress::Attack { points: p, .. }
            | arcanum_core::InProgress::Block { points: p, .. }
            | arcanum_core::InProgress::DuelBlock { points: p, .. } => points(p),
        });
    let expected_wounds: f64 = view
        .damage_previews
        .iter()
        .filter_map(|preview| preview.hero.as_ref())
        .map(|hero| f64::from(hero.wounds + hero.poison))
        .sum();
    f64::from(view.move_points)
        + f64::from(view.influence_points.max(0))
        + view.mana_tokens.len() as f64
        + f64::from(view.healing_points)
        + in_progress
        - expected_wounds
}
