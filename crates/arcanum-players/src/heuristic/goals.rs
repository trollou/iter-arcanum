//! Spec #201, avenant 1 : le terme « buts » de la note, ce que le héros cherche à atteindre
//! (cités, exploration, combats, recrutement).

use std::collections::HashSet;

use arcanum_core::{CityRule, Hex, PlayerView, Scenario, TilePosition};

use super::note::TravelMemo;
use super::params::AiParams;

/// La proximité d'un but : 1 sur place, puis linéaire jusqu'à 0 à `reach` points de déplacement.
/// Une pente constante fait valoir chaque pas pareil, même loin, et le coût du trajet contourne
/// lacs et montagnes : `1 / (1 + distance)` à vol d'oiseau, trop plat à 4 pas, laissait le héros
/// sur place, ou bloqué derrière un lac (fil 3).
fn nearness(cost: u32, reach: f64) -> f64 {
    (1.0 - f64::from(cost) / reach.max(1.0)).max(0.0)
}

/// Le terme « buts » (avenant 1) : chaque but vaut `poids × valeur × faisabilité × proximité` ;
/// le terme vaut le meilleur plus `runner_up` × le deuxième (D8). Un but nul ou négatif ne compte
/// pas.
pub(super) fn goals(view: &PlayerView, params: &AiParams, memo: &TravelMemo) -> f64 {
    let Some(figure) = view.figure else {
        return 0.0;
    };
    let travel = memo.travel(view, figure);
    let weights = &params.goals;
    let reach = weights.reach;
    let values = cities(view, view.scenario, &travel, reach)
        .into_iter()
        .map(|value| weights.cities * value)
        .chain(std::iter::once(
            weights.exploration * exploration(view, &travel, reach),
        ));
    combine(values, weights.runner_up)
}

/// Le meilleur but plus `runner_up` × le deuxième, sans les buts nuls ou négatifs.
fn combine(values: impl Iterator<Item = f64>, runner_up: f64) -> f64 {
    let (mut best, mut second) = (0.0, 0.0);
    for value in values.filter(|&value| value > 0.0) {
        if value > best {
            second = best;
            best = value;
        } else if value > second {
            second = value;
        }
    }
    best + runner_up * second
}

/// Le coût le plus bas d'une case qui remplit `goal`.
fn cheapest(travel: &[(Hex, u32)], goal: impl Fn(Hex) -> bool) -> Option<u32> {
    travel
        .iter()
        .filter(|&&(hex, _)| goal(hex))
        .map(|&(_, cost)| cost)
        .min()
}

/// Préparer un assaut : un but par cité non conquise, `prêt × proximité`.
fn cities(
    view: &PlayerView,
    scenario: Option<Scenario>,
    travel: &[(Hex, u32)],
    reach: f64,
) -> Vec<f64> {
    if !scenario.is_some_and(|scenario| scenario.cities() != CityRule::Closed) {
        return Vec::new();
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
        .collect()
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

