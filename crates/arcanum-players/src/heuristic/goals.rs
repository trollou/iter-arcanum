//! Spec #201, avenant 1 : le terme « buts » de la note, ce que le héros cherche à atteindre
//! (cités, exploration, combats, recrutement).

use std::collections::HashSet;

use arcanum_core::{
    BasicColor, CityRule, Combat, CombatPhase, CommonCard, Enemy, EnemyColor, EnemyToken, Feature,
    Hex, Offer, PlayerView, RecruitSite, Site, TilePosition, Unit,
};

use super::estimate::round_influence;
use super::fight::{Fight, FightRules};
use super::note::{ChoiceMemo, goal_term, rampaging};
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
/// pas. `without` : les cases dont le combat est ignoré. `urgency` : le facteur de la manche ; pas pour
/// un combat ni une cité, sinon le but vaudrait plus que sa réalisation et le héros le garderait
/// (avenant 3).
pub(super) fn goals(
    view: &PlayerView,
    params: &AiParams,
    memo: &ChoiceMemo,
    without: &[Hex],
    urgency: f64,
) -> f64 {
    let Some(figure) = view.figure else {
        return 0.0;
    };
    let travel = memo.travel.travel(view, figure);
    let weights = &params.goals;
    let reach = weights.reach;
    let values = cities(view, params, &travel, memo, without)
        .into_iter()
        .map(|value| weights.cities * value)
        .chain(std::iter::once(
            urgency * weights.exploration * exploration(view, &travel, reach),
        ))
        .chain(
            combats(view, params, &travel, memo, without)
                .into_iter()
                .map(|value| weights.combat * value),
        )
        .chain(
            recruitment(view, params, &travel)
                .into_iter()
                .map(|value| urgency * weights.recruitment * value),
        );
    combine(values, weights.runner_up)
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

fn enemies(tokens: Option<&Vec<EnemyToken>>) -> Vec<Enemy> {
    tokens
        .into_iter()
        .flatten()
        .map(|token| token.enemy())
        .collect()
}

/// Le combat d'un site, jetons visibles et jetons cachés ; aucun si rien n'y attend le héros.
fn site_fight(view: &PlayerView, params: &AiParams, hex: Hex, site: Site) -> Option<Fight> {
    let known = enemies(view.enemy_tokens.get(&hex));
    let hidden = match site {
        Site::Keep | Site::MageTower => view
            .face_down_defenders
            .get(&hex)
            .cloned()
            .unwrap_or_default(),
        _ if site.is_adventure() && !view.shields.contains_key(&hex) => {
            adventure_draws(view, hex, site, known.len())
        }
        _ => return None,
    };
    (!known.is_empty() || !hidden.is_empty()).then(|| Fight {
        known,
        hidden,
        rules: FightRules::at(Some(site), view.time_of_day),
        reward: params.goals.site_rewards.get(&site).copied().unwrap_or(0.0),
    })
}

/// Entrer dans le site d'aventure de sa case, ennemis à tirer : ce que l'entrée ajoute à la note,
/// l'issue avec la main réelle à la place du but de ce site (sinon la même Gloire compterait deux
/// fois). `None` sans ennemi à tirer (ruines face cachée) : la frontière garde sa valeur.
pub(super) fn entry_gain(view: &PlayerView, params: &AiParams, memo: &ChoiceMemo) -> Option<f64> {
    let hex = view.figure?;
    let Some(Feature::Site(site)) = view.map.space(hex)?.feature else {
        return None;
    };
    let fight = site_fight(view, params, hex, site)?;
    if fight.hidden.is_empty() {
        return None;
    }
    let goal = goal_term(view, params, memo, &[]) - goal_term(view, params, memo, &[hex]);
    Some(memo.outlooks.real(view, &fight, params) - goal)
}

/// Le combat au seuil duquel est le héros, avec ses cases : des ennemis connus à combattre, ou un
/// combat engagé dont rien n'est encore joué. `None` si un défenseur est encore face cachée (sa
/// révélation est une frontière) ou contre un héros.
fn threshold_fight(view: &PlayerView, params: &AiParams) -> Option<(Fight, Vec<Hex>)> {
    let (hexes, known) = match &view.combat {
        None => {
            let hexes = view.enemies_to_fight.clone();
            let known = hexes
                .iter()
                .flat_map(|hex| enemies(view.enemy_tokens.get(hex)))
                .collect();
            (hexes, known)
        }
        Some(combat) if untouched(combat) => (
            combat.enemies.iter().map(|enemy| enemy.hex).collect(),
            combat
                .enemies
                .iter()
                .map(|enemy| enemy.token.enemy())
                .collect::<Vec<Enemy>>(),
        ),
        Some(_) => return None,
    };
    let hidden = |hex| view.face_down_defenders.contains_key(hex);
    if known.is_empty() || hexes.iter().any(hidden) {
        return None;
    }
    // Un assaut peut provoquer des ennemis errants : les règles sont celles du site.
    let site = hexes
        .iter()
        .find_map(|&hex| match view.map.space(hex)?.feature {
            Some(Feature::Site(site)) => Some(site),
            _ => None,
        });
    let reward = match site {
        Some(Site::City(_)) => Some(&params.goals.city_reward),
        site => site.and_then(|site| params.goals.site_rewards.get(&site)),
    };
    let fight = Fight {
        known,
        hidden: Vec::new(),
        rules: FightRules::at(site, view.time_of_day),
        reward: reward.copied().unwrap_or(0.0),
    };
    Some((fight, hexes))
}

/// Un combat contre des ennemis, dans sa première phase, sans carte, unité ni attaque résolue.
fn untouched(combat: &Combat) -> bool {
    !combat.ended
        && combat.duel.is_none()
        && combat.phase == CombatPhase::RangedAndSiege
        && combat.history.is_empty()
        && combat.played.is_empty()
        && combat.played_units.is_empty()
        && !combat.unit_activated
}

/// Au seuil d'un combat contre des ennemis connus (avenant 2, D12) : ce que le combat ajoute à la
/// note de fin du tour, l'issue avec la main réelle à la place du but de ces ennemis. `None` si
/// l'issue n'est pas positive : un combat nul n'est pas une raison de l'ouvrir.
pub(super) fn threshold_gain(
    view: &PlayerView,
    params: &AiParams,
    memo: &ChoiceMemo,
) -> Option<f64> {
    let (fight, hexes) = threshold_fight(view, params)?;
    let outcome = memo.outlooks.real(view, &fight, params);
    if outcome <= 0.0 {
        return None;
    }
    let goal = goal_term(view, params, memo, &[]) - goal_term(view, params, memo, &hexes);
    Some(outcome - goal)
}

/// D'où se mène un combat : depuis une case voisine, ou sur la case.
enum Approach {
    Next(Hex),
    On(Hex),
}

/// Les combats : ennemis errants (MKUE p. 7, 4.c), défenseurs visibles ou cachés d'une forteresse
/// ou d'une tour de mage (MKUE p. 8, 1), sites d'aventure (D7). Chacun vaut l'issue estimée avec
/// la main type, si elle est positive, par la proximité (avenant 2).
fn combats(
    view: &PlayerView,
    params: &AiParams,
    travel: &[(Hex, u32)],
    memo: &ChoiceMemo,
    without: &[Hex],
) -> Vec<f64> {
    let errant = rampaging(view)
        .into_iter()
        .filter(|hex| !without.contains(hex))
        .map(|hex| {
            let fight = Fight {
                known: enemies(view.enemy_tokens.get(&hex)),
                hidden: Vec::new(),
                rules: FightRules::at(None, view.time_of_day),
                reward: 0.0,
            };
            (Approach::Next(hex), fight)
        });
    // Sites fortifiés, depuis une case voisine ; sites d'aventure, sur le site lui-même.
    let sites = view
        .map
        .tiles()
        .flat_map(|(position, _)| position.hexes())
        .filter(|hex| !without.contains(hex))
        .filter_map(|hex| {
            let Some(Feature::Site(site)) = view.map.space(hex)?.feature else {
                return None;
            };
            let approach = if site.is_fortified() {
                Approach::Next(hex)
            } else {
                Approach::On(hex)
            };
            Some((approach, site_fight(view, params, hex, site)?))
        });
    fight_goals(view, params, travel, memo, errant.chain(sites))
}

/// Chaque combat atteignable : son issue avec la main type, si elle est positive, par la proximité
/// de la case d'où il se mène.
fn fight_goals(
    view: &PlayerView,
    params: &AiParams,
    travel: &[(Hex, u32)],
    memo: &ChoiceMemo,
    fights: impl Iterator<Item = (Approach, Fight)>,
) -> Vec<f64> {
    let reachable: Vec<(u32, Fight)> = fights
        .filter_map(|(approach, fight)| {
            let cost = match approach {
                Approach::Next(hex) => cheapest(travel, |to| to.is_adjacent(hex)),
                Approach::On(hex) => cheapest(travel, |to| to == hex),
            }?;
            // Trop loin pour valoir quelque chose : son issue n'est pas estimée (A6).
            (nearness(cost, params.goals.reach) > 0.0).then_some((cost, fight))
        })
        .collect();
    if reachable.is_empty() {
        return Vec::new();
    }
    let fights: Vec<&Fight> = reachable.iter().map(|(_, fight)| fight).collect();
    memo.outlooks
        .typical(view, &fights, params)
        .into_iter()
        .zip(&reachable)
        .map(|(value, &(cost, _))| value.max(0.0) * nearness(cost, params.goals.reach))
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

/// Assaillir une cité non conquise, depuis une case voisine (avenant 3) : comme un combat, chaque
/// défenseur vaincu rapportant déjà sa part de `city_reward`.
fn cities(
    view: &PlayerView,
    params: &AiParams,
    travel: &[(Hex, u32)],
    memo: &ChoiceMemo,
    without: &[Hex],
) -> Vec<f64> {
    if !view
        .scenario
        .is_some_and(|scenario| scenario.cities() != CityRule::Closed)
    {
        return Vec::new();
    }
    let assaults = view
        .cities
        .iter()
        .filter(|(hex, city)| city.leader.is_none() && !without.contains(hex))
        .map(|(&hex, city)| {
            let hidden = view.face_down_defenders.get(&hex);
            let fight = Fight {
                known: enemies(view.enemy_tokens.get(&hex)),
                hidden: hidden.cloned().unwrap_or_default(),
                rules: FightRules::at(Some(Site::City(city.color)), view.time_of_day),
                reward: params.goals.city_reward,
            };
            (Approach::Next(hex), fight)
        });
    fight_goals(view, params, travel, memo, assaults)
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
    let influence = round_influence(view, params.goals.deck_share);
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
