//! Spec #201, avenant 1 : le terme « buts » de la note, ce que le héros cherche à atteindre
//! (cités, exploration, combats, recrutement).

use std::collections::HashSet;

use arcanum_core::{
    CityRule, EnemyAttack, EnemyToken, Feature, Hex, PlayerView, Scenario, Site, TilePosition,
};

use super::estimate::{Strength, round_strength};
use super::note::{TravelMemo, rampaging};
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
        ))
        .chain(
            combats(view, params, &travel)
                .into_iter()
                .map(|value| weights.combat * value),
        );
    combine(values, weights.runner_up)
}

/// Un combat à mener : la Gloire et la récompense espérées, l'armure et l'attaque des ennemis, et
/// s'il faut une attaque de siège.
struct Fight {
    reward: f64,
    armor: f64,
    attack: f64,
    siege: bool,
}

impl Fight {
    fn of_tokens(tokens: &[EnemyToken], reward: f64, siege: bool) -> Fight {
        let definitions = tokens.iter().map(|token| token.enemy().definition());
        let (mut fame, mut armor, mut attack) = (0.0, 0.0, 0.0);
        for definition in definitions {
            fame += f64::from(definition.fame);
            armor += f64::from(definition.armor);
            attack += f64::from(attack_value(definition.attack));
        }
        Fight {
            reward: fame + reward,
            armor,
            attack,
            siege,
        }
    }

    /// `valeur × faisabilité` : la récompense moins les Blessures attendues (`max(0, attaque −
    /// parade) / armure du héros`, au poids `expected_wound`), et la part de l'armure que
    /// l'attaque estimée perce (de siège contre un site fortifié, MKUE p. 9, 3.a).
    fn worth(&self, strength: &Strength, hero_armor: f64, wound_weight: f64) -> f64 {
        let wounds = (self.attack - strength.block).max(0.0) / hero_armor.max(1.0);
        let value = self.reward - wounds * wound_weight.abs();
        let attack = if self.siege {
            strength.siege
        } else {
            strength.attack
        };
        let feasibility = (attack / self.armor.max(1.0)).min(1.0);
        value.max(0.0) * feasibility
    }
}

/// L'attaque imprimée d'un ennemi ; une invocation compte pour rien.
fn attack_value(attack: EnemyAttack) -> u8 {
    match attack {
        EnemyAttack::Physical(value)
        | EnemyAttack::Fire(value)
        | EnemyAttack::Ice(value)
        | EnemyAttack::ColdFire(value) => value,
        EnemyAttack::Summon => 0,
    }
}

/// Les combats visibles : ennemis errants (MKUE p. 7, 4.c) et défenseurs visibles d'une forteresse
/// ou d'une tour de mage (MKUE p. 8, 1), chacun depuis une case voisine.
fn combats(view: &PlayerView, params: &AiParams, travel: &[(Hex, u32)]) -> Vec<f64> {
    let goals = &params.goals;
    let mut fights: Vec<(Hex, Fight)> = rampaging(view)
        .into_iter()
        .filter_map(|hex| {
            let tokens = view.enemy_tokens.get(&hex)?;
            Some((hex, Fight::of_tokens(tokens, 0.0, false)))
        })
        .collect();
    fights.extend(view.enemy_tokens.iter().filter_map(|(&hex, tokens)| {
        let site = match view.map.space(hex)?.feature? {
            Feature::Site(site @ (Site::Keep | Site::MageTower)) => site,
            _ => return None,
        };
        let reward = goals.site_rewards.get(&site).copied().unwrap_or(0.0);
        Some((hex, Fight::of_tokens(tokens, reward, true)))
    }));
    if fights.is_empty() {
        return Vec::new();
    }
    let strength = round_strength(view, goals.deck_share);
    let hero_armor = f64::from(view.armor);
    fights
        .into_iter()
        .filter_map(|(hex, fight)| {
            let cost = cheapest(travel, |to| to.is_adjacent(hex))?;
            let worth = fight.worth(&strength, hero_armor, params.note.expected_wound);
            Some(worth * nearness(cost, goals.reach))
        })
        .collect()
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
