//! Spec #201 : la note de situation, somme pondérée de termes lus dans la vue du joueur (tableau
//! « Note de situation » de la spec). Une unité de note vaut à peu près 1 point de Gloire.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use arcanum_core::{
    CardId, CityRule, DeedCard, Feature, Hex, Map, MoveRules, OpponentView, PlayerView, Scenario,
    TilePosition, routes_avoiding,
};

use super::params::NoteParams;

/// La note d'une vue en cours de tour : ressources du tour comprises.
pub fn note(view: &PlayerView, params: &NoteParams) -> f64 {
    notes(view, params, &TravelMemo::default()).0
}

/// La note à la fin du tour : les points du tour disparaissent (MKUE p. 11, *End of the Turn*).
pub fn turn_end_note(view: &PlayerView, params: &NoteParams) -> f64 {
    turn_end_with(view, params, &TravelMemo::default())
}

/// La note et la note de fin du tour d'une vue, d'un seul calcul (avenant 1, coût d'un coup).
pub(super) fn notes(view: &PlayerView, params: &NoteParams, memo: &TravelMemo) -> (f64, f64) {
    let end = turn_end_with(view, params, memo);
    let note =
        end + params.turn * turn_resources(view) + params.expected_wound * expected_wounds(view);
    (note, end)
}

/// Les trajets déjà calculés pendant un choix (avenant 1) : sans frontière, le plateau ne change
/// pas ; les trajets ne dépendent que de la case de la figurine, des ennemis errants et des
/// règles de déplacement en cours. Le plateau est gardé et comparé par prudence.
#[derive(Default)]
pub(super) struct TravelMemo(RefCell<Vec<TravelEntry>>);

struct TravelEntry {
    figure: Hex,
    rampaging: Vec<Hex>,
    rules: MoveRules,
    map: Map,
    travel: Rc<Vec<(Hex, u32)>>,
}

impl TravelMemo {
    fn travel(&self, view: &PlayerView, figure: Hex) -> Rc<Vec<(Hex, u32)>> {
        let rampaging = rampaging(view);
        let known = self.0.borrow().iter().find_map(|entry| {
            (entry.figure == figure
                && entry.rampaging == rampaging
                && entry.rules == view.move_rules
                && entry.map == view.map)
                .then(|| Rc::clone(&entry.travel))
        });
        if let Some(travel) = known {
            return travel;
        }
        let travel = Rc::new(travel_costs(view, figure, &rampaging));
        self.0.borrow_mut().push(TravelEntry {
            figure,
            rampaging,
            rules: view.move_rules.clone(),
            map: view.map.clone(),
            travel: Rc::clone(&travel),
        });
        travel
    }
}

fn turn_end_with(view: &PlayerView, params: &NoteParams, memo: &TravelMemo) -> f64 {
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
        + (1.0 + params.urgency * progress) * goals(view, scenario, params, memo)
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

/// La proximité d'un but : 1 sur place, puis linéaire jusqu'à 0 à `reach` points de déplacement.
/// Une pente constante fait valoir chaque pas pareil, même loin, et le coût du trajet contourne
/// lacs et montagnes : `1 / (1 + distance)` à vol d'oiseau, trop plat à 4 pas, laissait le héros
/// sur place, ou bloqué derrière un lac (fil 3).
fn nearness(cost: u32, reach: f64) -> f64 {
    (1.0 - f64::from(cost) / reach.max(1.0)).max(0.0)
}

/// Les buts du héros, `cities` et `exploration`, sur un seul calcul des trajets.
fn goals(
    view: &PlayerView,
    scenario: Option<Scenario>,
    params: &NoteParams,
    memo: &TravelMemo,
) -> f64 {
    let Some(figure) = view.figure else {
        return 0.0;
    };
    let travel = memo.travel(view, figure);
    params.cities * cities(view, scenario, &travel, params.reach)
        + params.exploration * exploration(view, &travel, params.reach)
}

/// Le coût du trajet le moins cher vers chaque case atteignable, la case de la figurine comprise
/// (coût 0) : les trajets de l'écran (spec 017), qui évitent les ennemis errants (spec 030).
fn travel_costs(view: &PlayerView, figure: Hex, rampaging: &[Hex]) -> Vec<(Hex, u32)> {
    std::iter::once((figure, 0))
        .chain(
            routes_avoiding(&view.map, figure, &view.move_rules, rampaging)
                .into_iter()
                .map(|route| (route.to, route.cost)),
        )
        .collect()
}

/// Les cases des ennemis errants (hors sites fortifiés et sites d'aventure), que les trajets
/// évitent.
fn rampaging(view: &PlayerView) -> Vec<Hex> {
    view.enemy_tokens
        .keys()
        .copied()
        .filter(|&hex| {
            !matches!(
                view.map.space(hex).and_then(|space| space.feature),
                Some(Feature::Site(site)) if site.is_fortified() || site.is_adventure()
            )
        })
        .collect()
}

/// Le coût le plus bas d'une case qui remplit `goal`.
fn cheapest(travel: &[(Hex, u32)], goal: impl Fn(Hex) -> bool) -> Option<u32> {
    travel
        .iter()
        .filter(|&&(hex, _)| goal(hex))
        .map(|&(_, cost)| cost)
        .min()
}

/// Préparer un assaut : la cité non conquise la plus intéressante, `prêt × proximité`.
fn cities(view: &PlayerView, scenario: Option<Scenario>, travel: &[(Hex, u32)], reach: f64) -> f64 {
    if !scenario.is_some_and(|scenario| scenario.cities() != CityRule::Closed) {
        return 0.0;
    }
    let strength = f64::from(view.level)
        + view
            .units
            .iter()
            .map(|unit| f64::from(unit.card.unit.definition().level))
            .sum::<f64>();
    view.cities
        .iter()
        .filter(|(_, city)| city.leader.is_none())
        .filter_map(|(&hex, city)| {
            // Au pied de la cité, prêt à l'assaut : y entrer est l'assaut lui-même, que le
            // planificateur juge au combat.
            let cost = cheapest(travel, |to| to.is_adjacent(hex))?;
            let ready = (strength / f64::from(city.level.max(1))).min(1.0);
            Some(ready * nearness(cost, reach))
        })
        .fold(0.0, f64::max)
}

/// Explorer : la proximité de la case la plus proche d'où explorer un emplacement libre du plateau
/// de jeu du scénario (voisine d'une de ses cases), tant que la pioche de tuiles a des tuiles.
fn exploration(view: &PlayerView, travel: &[(Hex, u32)], reach: f64) -> f64 {
    if view.tile_deck.countryside + view.tile_deck.core == 0 {
        return 0.0;
    }
    let shape = view.scenario.map(|scenario| scenario.shape());
    let unexplored: HashSet<Hex> = view
        .map
        .free_neighbor_positions()
        .into_iter()
        .filter(|&position| shape.is_none_or(|shape| shape.allows(position)))
        .flat_map(TilePosition::hexes)
        .collect();
    cheapest(travel, |hex| {
        hex.neighbors().iter().any(|near| unexplored.contains(near))
    })
    .map_or(0.0, |cost| nearness(cost, reach))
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

/// Les Blessures attendues des attaques non parées (aperçu des dégâts) : leur propre poids, et
/// non celui des ressources du tour, sans quoi une suite coupée en plein combat ne voyait pas
/// les Blessures à venir (fil 3).
fn expected_wounds(view: &PlayerView) -> f64 {
    view.damage_previews
        .iter()
        .filter_map(|preview| preview.hero.as_ref())
        .map(|hero| f64::from(hero.wounds + hero.poison))
        .sum()
}

/// Les ressources du tour : points, mana, attaque et parade accumulées.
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
    f64::from(view.move_points)
        + f64::from(view.influence_points.max(0))
        + view.mana_tokens.len() as f64
        + f64::from(view.healing_points)
        + in_progress
}
