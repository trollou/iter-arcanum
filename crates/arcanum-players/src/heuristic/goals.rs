//! Spec #201, avenant 1 : le terme « buts » de la note, ce que le héros cherche à atteindre
//! (cités, exploration, combats, recrutement).

use std::collections::HashSet;

use arcanum_core::{
    BasicColor, CityRule, CommonCard, Enemy, EnemyAttack, EnemyColor, EnemyToken, Feature, Hex,
    Offer, PlayerView, RecruitSite, Scenario, Site, TilePosition, Unit,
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
        )
        .chain(
            recruitment(view, params, &travel)
                .into_iter()
                .map(|value| weights.recruitment * value),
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
        let mut fight = Fight {
            reward,
            armor: 0.0,
            attack: 0.0,
            siege,
        };
        for token in tokens {
            fight.add(&Foe::of(token.enemy()), 1.0);
        }
        fight
    }

    fn add(&mut self, foe: &Foe, times: f64) {
        self.reward += times * foe.fame;
        self.armor += times * foe.armor;
        self.attack += times * foe.attack;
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

/// Un ennemi, ou la moyenne des jetons inconnus d'une couleur.
#[derive(Default)]
struct Foe {
    fame: f64,
    armor: f64,
    attack: f64,
}

impl Foe {
    fn of(enemy: Enemy) -> Foe {
        let definition = enemy.definition();
        Foe {
            fame: f64::from(definition.fame),
            armor: f64::from(definition.armor),
            attack: f64::from(attack_value(definition.attack)),
        }
    }

    /// La moyenne des jetons de `color` encore inconnus (D7) : les définitions, moins les jetons
    /// défaussés et ceux visibles sur le plateau de jeu. `None` s'il n'en reste aucun.
    fn unknown(view: &PlayerView, color: EnemyColor) -> Option<Foe> {
        let seen: Vec<EnemyToken> = view
            .enemy_discards
            .get(&color)
            .into_iter()
            .flatten()
            .chain(view.enemy_tokens.values().flatten())
            .copied()
            .collect();
        let mut sum = Foe::default();
        let mut count = 0.0;
        for enemy in Enemy::ALL {
            let definition = enemy.definition();
            if definition.color != color {
                continue;
            }
            let known = seen.iter().filter(|token| token.enemy() == enemy).count();
            let left = usize::from(definition.count).saturating_sub(known) as f64;
            let foe = Foe::of(enemy);
            sum.fame += left * foe.fame;
            sum.armor += left * foe.armor;
            sum.attack += left * foe.attack;
            count += left;
        }
        (count > 0.0).then(|| Foe {
            fame: sum.fame / count,
            armor: sum.armor / count,
            attack: sum.attack / count,
        })
    }
}

/// Les couleurs des jetons tirés en entrant dans un site d'aventure non conquis (spec 044, cartes
/// de site), moins ceux qui y sont restés ; des ruines face cachée ne disent rien.
fn adventure_draws(view: &PlayerView, hex: Hex, site: Site, staying: usize) -> Vec<EnemyColor> {
    match site {
        Site::Tomb => vec![EnemyColor::Red],
        Site::Dungeon => vec![EnemyColor::Brown],
        Site::MonsterDen => vec![EnemyColor::Brown; 1usize.saturating_sub(staying)],
        Site::SpawningGrounds => vec![EnemyColor::Brown; 2usize.saturating_sub(staying)],
        Site::Ruins if staying == 0 => view
            .ruins
            .get(&hex)
            .copied()
            .flatten()
            .map(|token| token.definition().enemies().to_vec())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Le combat d'un site, jetons visibles et jetons cachés de `colors` (moyennes des inconnus).
fn site_fight(
    view: &PlayerView,
    hex: Hex,
    colors: &[EnemyColor],
    reward: f64,
    siege: bool,
) -> Option<Fight> {
    let visible = view.enemy_tokens.get(&hex).map_or(&[][..], Vec::as_slice);
    let mut fight = Fight::of_tokens(visible, reward, siege);
    for &color in colors {
        fight.add(&Foe::unknown(view, color)?, 1.0);
    }
    (fight.armor > 0.0).then_some(fight)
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

/// D'où se mène un combat : depuis une case voisine, ou sur la case.
enum Approach {
    Next(Hex),
    On(Hex),
}

/// Les combats : ennemis errants (MKUE p. 7, 4.c) et défenseurs visibles d'une forteresse
/// ou d'une tour de mage (MKUE p. 8, 1), défenseurs cachés et sites d'aventure (D7).
fn combats(view: &PlayerView, params: &AiParams, travel: &[(Hex, u32)]) -> Vec<f64> {
    let goals = &params.goals;
    let mut fights: Vec<(Approach, Fight)> = rampaging(view)
        .into_iter()
        .filter_map(|hex| {
            let tokens = view.enemy_tokens.get(&hex)?;
            Some((Approach::Next(hex), Fight::of_tokens(tokens, 0.0, false)))
        })
        .collect();
    // Sites fortifiés à défenseurs visibles ou face cachée, depuis une case voisine ; sites
    // d'aventure non conquis, sur le site lui-même (D7).
    let sites = view.map.tiles().flat_map(|(position, _)| position.hexes());
    for hex in sites {
        let Some(Feature::Site(site)) = view.map.space(hex).and_then(|space| space.feature) else {
            continue;
        };
        let reward = goals.site_rewards.get(&site).copied().unwrap_or(0.0);
        let fight = match site {
            Site::Keep | Site::MageTower => {
                let hidden = view
                    .face_down_defenders
                    .get(&hex)
                    .map_or(&[][..], Vec::as_slice);
                site_fight(view, hex, hidden, reward, true)
            }
            _ if site.is_adventure() && !view.shields.contains_key(&hex) => {
                let staying = view.enemy_tokens.get(&hex).map_or(0, Vec::len);
                let draws = adventure_draws(view, hex, site, staying);
                site_fight(view, hex, &draws, reward, false)
            }
            _ => None,
        };
        if let Some(fight) = fight {
            let goal = if site.is_fortified() {
                Approach::Next(hex)
            } else {
                Approach::On(hex)
            };
            fights.push((goal, fight));
        }
    }
    if fights.is_empty() {
        return Vec::new();
    }
    let strength = round_strength(view, goals.deck_share);
    let hero_armor = f64::from(view.armor);
    fights
        .into_iter()
        .filter_map(|(goal, fight)| {
            let cost = match goal {
                Approach::Next(hex) => cheapest(travel, |to| to.is_adjacent(hex)),
                Approach::On(hex) => cheapest(travel, |to| to == hex),
            }?;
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

/// Le lieu de recrutement d'un site où le héros peut interagir (MKUE p. 8, 4) : village,
/// monastère non incendié, forteresse, tour de mage ou cité conquises par lui. `Some(None)` : toutes
/// les unités (cité blanche, MKUE p. 8, 4.e).
fn recruit_site(view: &PlayerView, hex: Hex, site: Site) -> Option<Option<RecruitSite>> {
    let own = view.shields.get(&hex) == Some(&view.player);
    let city_own = view
        .cities
        .get(&hex)
        .is_some_and(|city| city.leader == Some(view.player));
    match site {
        Site::Village => Some(Some(RecruitSite::Village)),
        Site::Monastery if !view.burned_monasteries.contains(&hex) => {
            Some(Some(RecruitSite::Monastery))
        }
        Site::Keep if own => Some(Some(RecruitSite::Keep)),
        Site::MageTower if own => Some(Some(RecruitSite::MageTower)),
        Site::City(BasicColor::White) if city_own => Some(None),
        Site::City(_) if city_own => Some(Some(RecruitSite::City)),
        _ => None,
    }
}

/// Recruter (MKUE p. 8, 4.a) : un but par site où se recrute une unité de l'offre, la meilleure.
/// Valeur : niveau × `units` × part des manches restantes, moins celle de l'unité renvoyée faute
/// de jeton de commandement libre (MKUE p. 5, 4.a) ; faisabilité : Influence estimée / coût.
fn recruitment(view: &PlayerView, params: &AiParams, travel: &[(Hex, u32)]) -> Vec<f64> {
    let Some(bonus) = view.reputation_bonus else {
        return Vec::new();
    };
    let offer: Vec<Unit> = view
        .offers
        .get(&Offer::Units)
        .into_iter()
        .flatten()
        .filter_map(|card| match card {
            CommonCard::Unit(unit) => Some(unit.unit),
            CommonCard::Deed(_) => None,
        })
        .collect();
    if offer.is_empty() {
        return Vec::new();
    }
    let rounds = f64::from(view.scenario.map_or(1, |scenario| scenario.rounds()).max(1));
    let fade = 1.0 - (f64::from(view.round.max(1)) - 1.0) / rounds;
    let worth = |level: u8| f64::from(level) * params.note.units * fade;
    let disbanded = if view.units.len() >= usize::from(view.command_tokens) {
        view.units
            .iter()
            .map(|owned| {
                let value = worth(owned.card.unit.definition().level);
                if owned.is_wounded() {
                    value * params.note.wounded_unit_factor
                } else {
                    value
                }
            })
            .fold(f64::INFINITY, f64::min)
    } else {
        0.0
    };
    let influence = round_strength(view, params.goals.deck_share).influence;
    let sites = view.map.tiles().flat_map(|(position, _)| position.hexes());
    sites
        .filter_map(|hex| {
            let Some(Feature::Site(site)) = view.map.space(hex).and_then(|space| space.feature)
            else {
                return None;
            };
            let place = recruit_site(view, hex, site)?;
            let best = offer
                .iter()
                .map(|unit| unit.definition())
                .filter(|definition| place.is_none_or(|place| definition.recruit.contains(&place)))
                .map(|definition| {
                    let gain = worth(definition.level) - disbanded;
                    let cost = (f64::from(definition.influence) - f64::from(bonus)).max(0.0);
                    let feasibility = if cost > 0.0 {
                        (influence / cost).min(1.0)
                    } else {
                        1.0
                    };
                    gain.max(0.0) * feasibility
                })
                .fold(0.0, f64::max);
            let cost = cheapest(travel, |to| to == hex)?;
            Some(best * nearness(cost, params.goals.reach))
        })
        .collect()
}
