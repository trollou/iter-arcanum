//! Spec #201 : la note de situation, somme pondérée de termes lus dans la vue du joueur (tableau
//! « Note de situation » de la spec). Une unité de note vaut à peu près 1 point de Gloire.

use std::cell::RefCell;
use std::rc::Rc;

use arcanum_core::{
    CardId, CityRule, DeedCard, Feature, Hex, Map, ModifierKind, MoveRules, OpponentView, PlayerId,
    PlayerView, Scenario, Site, Skill, SkillState, TurnFact, routes_ending_in,
};

use super::fight::OutlookMemo;
use super::goals::{exploration_cost, goals};
use super::params::{AiParams, NoteParams};
use super::prospect::{PlanMemo, prospect_with, spoils_won};

/// La note d'une vue en cours de tour : ressources du tour comprises.
pub fn note(view: &PlayerView, params: &AiParams) -> f64 {
    notes(view, params, &ChoiceMemo::default()).0
}

/// La note à la fin du tour : les points du tour disparaissent (MKUE p. 11, *End of the Turn*).
pub fn turn_end_note(view: &PlayerView, params: &AiParams) -> f64 {
    turn_end_with(view, params, &ChoiceMemo::default())
}

/// La note et la note de fin du tour d'une vue, d'un seul calcul (avenant 1, coût d'un coup).
pub(super) fn notes(view: &PlayerView, params: &AiParams, memo: &ChoiceMemo) -> (f64, f64) {
    let end = turn_end_with(view, params, memo);
    let weights = &params.note;
    // En combat, l'issue de la suite, Blessures à venir comprises (avenant 3).
    let ahead = prospect_with(view, params, &memo.plans).unwrap_or(0.0);
    (end + weights.turn * turn_resources(view) + ahead, end)
}

/// Ce qui est déjà calculé pendant un choix : trajets, issues des combats et plans
/// du combat en cours.
#[derive(Default)]
pub(super) struct ChoiceMemo {
    pub(super) travel: TravelMemo,
    pub(super) outlooks: OutlookMemo,
    pub(super) plans: PlanMemo,
}

/// Les trajets déjà calculés pendant un choix (avenant 1) : sans frontière, le plateau ne change
/// pas ; les trajets ne dépendent que de la case de la figurine, des ennemis errants, des sites
/// conquis et des règles de déplacement en cours. Le plateau est gardé et comparé par prudence ;
/// la prochaine tuile, dont dépend `Travel::explore`, ne change qu'avec lui.
#[derive(Default)]
pub(super) struct TravelMemo(RefCell<Vec<TravelEntry>>);

struct TravelEntry {
    figure: Hex,
    rampaging: Vec<Hex>,
    conquered: Vec<Hex>,
    rules: MoveRules,
    map: Map,
    travel: Travel,
}

/// Le coût du trajet vers chaque case atteignable, et le plus bas vers une case d'où explorer.
#[derive(Clone)]
pub(super) struct Travel {
    pub(super) costs: Rc<Vec<(Hex, u32)>>,
    pub(super) explore: Option<u32>,
}

impl TravelMemo {
    pub(super) fn travel(&self, view: &PlayerView, figure: Hex) -> Travel {
        let rampaging = rampaging(view);
        let conquered = passable_sites(view);
        let known = self.0.borrow().iter().find_map(|entry| {
            (entry.figure == figure
                && entry.rampaging == rampaging
                && entry.conquered == conquered
                && entry.rules == view.move_rules
                && entry.map == view.map)
                .then(|| entry.travel.clone())
        });
        if let Some(travel) = known {
            return travel;
        }
        let costs = travel_costs(view, figure, &rampaging, &conquered);
        let travel = Travel {
            explore: exploration_cost(view, &costs),
            costs: Rc::new(costs),
        };
        self.0.borrow_mut().push(TravelEntry {
            figure,
            rampaging,
            conquered,
            rules: view.move_rules.clone(),
            map: view.map.clone(),
            travel: travel.clone(),
        });
        travel
    }
}

fn turn_end_with(view: &PlayerView, all: &AiParams, memo: &ChoiceMemo) -> f64 {
    let params = &all.note;
    let scenario = view.scenario;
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
        + params.crystals * f64::from(view.inventory.total() + frozen_crystal(view))
        + params.reputation * f64::from(view.reputation.value())
        + params.round_reserve * round_reserve(view)
        + goal_term(view, all, memo, &[])
        + spoils_won(view, all)
        + params.opponents * best_opponent_fame(view, scenario)
        + params.team * team_fame(view, scenario)
        + params.duel_opportunity * duel_opportunity(view, scenario, params)
        + params.setbacks * setbacks(view) as f64
        + coming_turns(view, params)
        + campaign(view, params)
        + homecoming(view, memo)
}

/// Maquette #439 (MKUE p. 22) : quitter le portail le premier Jour, y revenir avant la fin. Réglage
/// par `RETOUR_POIDS` (dernière manche, avant-dernière, portée).
fn homecoming(view: &PlayerView, memo: &ChoiceMemo) -> f64 {
    let Some(scenario) = view.scenario.filter(Scenario::portal_closes) else {
        return 0.0;
    };
    let Some(figure) = view.figure else {
        return 0.0;
    };
    static WEIGHTS: std::sync::OnceLock<[f64; 3]> = std::sync::OnceLock::new();
    let [last, before, reach] = *WEIGHTS.get_or_init(|| {
        let text = std::env::var("RETOUR_POIDS").unwrap_or_default();
        let read: Vec<f64> = text
            .split(',')
            .filter_map(|part| part.parse().ok())
            .collect();
        read.try_into().unwrap_or([60.0, 0.0, 40.0])
    });
    let portal = Hex::ORIGIN;
    let rounds = u32::from(scenario.rounds());
    if view.round <= 1 {
        return if figure == portal { -10.0 } else { 0.0 };
    }
    let weight = if view.round >= rounds {
        last
    } else if view.round + 1 == rounds {
        before
    } else {
        return 0.0;
    };
    let travel = memo.travel.travel(view, figure);
    let cost = travel.costs.iter().find(|(hex, _)| *hex == portal);
    let Some(&(_, cost)) = cost else {
        return 0.0;
    };
    let near = (1.0 - f64::from(cost) / reach).max(0.0);
    // Un autre y est : la place n'est pas prise.
    let taken = view
        .opponents
        .iter()
        .any(|other| other.figure == Some(portal));
    let home = if figure == portal && !taken { 0.5 } else { 0.0 };
    weight * (near * 0.5 + home)
}

/// Spec #358 : ce qui est acquis vers la prise des cités, défenseurs vaincus et tuiles révélées.
fn campaign(view: &PlayerView, params: &NoteParams) -> f64 {
    if !cities_open(view) {
        return 0.0;
    }
    let defeated: usize = view.cities.values().map(|city| city.shields.len()).sum();
    let hidden = view.tile_deck.countryside + view.tile_deck.core;
    params.defenders * defeated as f64 - params.tiles * hidden as f64
}

/// Des cités sont-elles à prendre dans ce scénario ?
pub(super) fn cities_open(view: &PlayerView) -> bool {
    view.scenario
        .is_some_and(|scenario| scenario.cities() != CityRule::Closed)
}

/// Le terme « buts », l'exploration et le recrutement plus pressants à chaque manche ; `without` :
/// sans les combats de ces cases.
pub(super) fn goal_term(
    view: &PlayerView,
    all: &AiParams,
    memo: &ChoiceMemo,
    without: &[Hex],
) -> f64 {
    let urgency = 1.0 + all.goals.urgency * round_progress(view, view.scenario);
    goals(view, all, memo, without, urgency)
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

/// Spec #206 (A5) : le cristal que donnera au tour suivant sa Source gelée, posée au centre.
fn frozen_crystal(view: &PlayerView) -> u32 {
    let waiting = view
        .skills
        .iter()
        .any(|skill| skill.skill == Skill::SourceFreeze && skill.state == SkillState::InCenter);
    u32::from(waiting)
}

/// Toutes les cartes du joueur : main, pioche, défausse et zone de jeu.
pub(crate) fn owned_cards(view: &PlayerView) -> impl Iterator<Item = CardId> + '_ {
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

/// Le coût du trajet le moins cher vers chaque case atteignable, la case de la figurine comprise
/// (coût 0) : les trajets de l'écran (spec 017), qui évitent les ennemis errants (spec 030) et
/// passent par les sites conquis.
fn travel_costs(
    view: &PlayerView,
    figure: Hex,
    rampaging: &[Hex],
    conquered: &[Hex],
) -> Vec<(Hex, u32)> {
    let routes = routes_ending_in(
        &view.map,
        figure,
        &view.move_rules,
        rampaging,
        &[],
        conquered,
    );
    std::iter::once((figure, 0))
        .chain(routes.into_iter().map(|route| (route.to, route.cost)))
        .collect()
}

/// Issue #388 : les cases à Bouclier et les cités conquises, sans la forteresse d'un adversaire, où
/// entrer est un assaut (spec #191). Les trajets n'en retiennent que les sites fortifiés, devenus
/// des cases ordinaires de leur terrain.
fn passable_sites(view: &PlayerView) -> Vec<Hex> {
    let team = view.scenario.is_some_and(|scenario| scenario.team());
    let opponents_keep = |hex: Hex, owner: PlayerId| {
        !team
            && owner != view.player
            && view.map.space(hex).and_then(|space| space.feature)
                == Some(Feature::Site(Site::Keep))
    };
    let shielded = view
        .shields
        .iter()
        .filter(|&(&hex, &owner)| !opponents_keep(hex, owner))
        .map(|(&hex, _)| hex);
    let cities = view
        .cities
        .iter()
        .filter(|(_, city)| city.is_conquered())
        .map(|(&hex, _)| hex);
    shielded.chain(cities).collect()
}

/// Les cases des ennemis errants (hors sites fortifiés et sites d'aventure), que les trajets
/// évitent.
pub(crate) fn rampaging(view: &PlayerView) -> Vec<Hex> {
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

/// Spec #206 : les Blessures données, les cristaux perdus et les unités épuisées chez les adversaires
/// ce tour.
fn setbacks(view: &PlayerView) -> usize {
    view.turn_facts
        .iter()
        .filter(|fact| {
            matches!(
                fact,
                TurnFact::WoundGiven { .. }
                    | TurnFact::CrystalLost { .. }
                    | TurnFact::UnitSpent { .. }
            )
        })
        .count()
}

/// Les tours que le joueur peut encore jouer dans la manche après celui-ci, d'après sa pioche (spec
/// #206, C67) : 0 une fois la fin de la manche annoncée.
fn turns_ahead(view: &PlayerView) -> usize {
    if view.round_announced_by.is_some() {
        return 0;
    }
    view.deck_size.div_ceil(view.hand_limit.max(1))
}

/// Ce qui ne servira qu'aux tours à venir de la manche : les jetons promis par Puits de mana (C67) et les
/// unités disponibles, par niveau (C68).
fn coming_turns(view: &PlayerView, params: &NoteParams) -> f64 {
    let turns = turns_ahead(view);
    if turns == 0 {
        return 0.0;
    }
    let claimed = view
        .modifiers
        .iter()
        .filter(|modifier| matches!(modifier.kind, ModifierKind::ManaClaimPerTurn(_)))
        .count();
    let ready: u32 = view
        .units
        .iter()
        .filter(|unit| unit.ready && !unit.is_wounded())
        .map(|unit| u32::from(unit.card.unit.definition().level))
        .sum();
    params.future_mana * (claimed * turns) as f64 + params.ready_units * f64::from(ready)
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

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{GameConfig, Hero, apply, new_game, view};

    // Issue #388 — pendant un choix, un coup simulé peut conquérir un site sans bouger la
    // figurine : les trajets calculés avant ne servent plus.
    #[test]
    fn travel_is_recomputed_after_a_conquest() {
        let config = GameConfig::solo(3, Scenario::sandbox(), Hero::Tovak);
        let state = new_game(&config, &mut config.rngs())
            .iter()
            .fold(Default::default(), apply);
        let mut view = view(&state, PlayerId::SOLO);
        let figure = Hex::new(0, 0);
        let memo = TravelMemo::default();
        let before = memo.travel(&view, figure);
        assert!(Rc::ptr_eq(&before.costs, &memo.travel(&view, figure).costs));
        view.shields.insert(Hex::new(1, 0), PlayerId::SOLO);
        assert!(!Rc::ptr_eq(
            &before.costs,
            &memo.travel(&view, figure).costs
        ));
    }
}
