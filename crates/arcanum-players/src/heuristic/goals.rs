//! Spec #201, avenant 1 : le terme « buts » de la note, ce que le héros cherche à atteindre
//! (cités, exploration, combats, recrutement).

use std::collections::HashSet;

use arcanum_core::{
    BasicColor, Combat, CombatPhase, CommonCard, Enemy, EnemyColor, EnemyToken, Feature, Hex,
    MoveCost, Offer, Placement, PlayerView, Site, TilePosition, Unit, move_cost, placement,
    provoked, recruit_place,
};

use super::estimate::Influence;
use super::fight::{Fight, FightRules, Resources};
use super::note::{ChoiceMemo, cities_open, distance, goal_term, rampaging};
use super::params::AiParams;
use super::prospect::garrison;

/// La proximité d'un but : 1 sur place, puis linéaire jusqu'à 0 à `reach` points de déplacement.
/// Une pente constante fait valoir chaque pas pareil, même loin, et le coût du trajet contourne
/// lacs et montagnes : `1 / (1 + distance)` à vol d'oiseau, trop plat à 4 pas, laissait le héros
/// sur place, ou bloqué derrière un lac (fil 3).
fn nearness(cost: u32, reach: f64) -> f64 {
    (1.0 - f64::from(cost) / reach.max(1.0)).max(0.0)
}

/// Le terme « buts », en cours de tour et à la fin du tour : ils ne diffèrent que par l'Influence déjà
/// jouée, qui rapproche une unité pendant le tour et disparaît à sa fin (issue #435).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct GoalTerm {
    pub(super) now: f64,
    pub(super) end: f64,
}

/// Le terme « buts » : chaque but vaut `poids × valeur × proximité`, la valeur étant l'issue estimée d'un
/// combat ou d'un assaut, 1 pour explorer, ou ce que gagne un recrutement par sa faisabilité ;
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
) -> GoalTerm {
    let Some(figure) = view.figure else {
        return GoalTerm::default();
    };
    let travel = memo.travel.travel(view, figure);
    let explore = travel.explore;
    let travel = travel.costs;
    let weights = &params.goals;
    let reach = weights.reach;
    let others: Vec<f64> = cities(view, params, &travel, memo, without)
        .into_iter()
        .map(|value| weights.cities * value)
        .chain(std::iter::once(
            besieging(view, params)
                * urgency
                * weights.exploration
                * explore.map_or(0.0, |cost| nearness(cost, reach)),
        ))
        .chain(
            combats(view, params, &travel, memo, without)
                .into_iter()
                .map(|value| weights.combat * value),
        )
        .collect();
    let recruits = recruitment(view, params, &travel);
    let with = |recruit: fn(&GoalTerm) -> f64| {
        let recruits = recruits.iter().map(recruit);
        let recruits = recruits.map(|value| urgency * weights.recruitment * value);
        combine(others.iter().copied().chain(recruits), weights.runner_up)
    };
    GoalTerm {
        now: with(|recruit| recruit.now),
        end: with(|recruit| recruit.end),
    }
}

/// Spec #358 : le facteur de l'exploration, but et tuile révélée, tant qu'une cité connue reste à
/// prendre ; 1 sinon, même si d'autres sont encore cachées (L4).
pub(super) fn besieging(view: &PlayerView, params: &AiParams) -> f64 {
    let standing = view.cities.values().any(|city| city.leader.is_none());
    if standing {
        params.goals.besieging
    } else {
        1.0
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
    let goal = goal_term(view, params, memo, &[]).now - goal_term(view, params, memo, &[hex]).now;
    Some(memo.outlooks.real(view, &fight, params) - goal)
}

/// Spec #358, C9 : engager, de nuit, l'assaut d'une forteresse ou d'une tour de mage au défenseur
/// face cachée ; ce que le combat ajoute à la note, comme `entry_gain`, ennemis errants provoqués
/// compris. `None` sans défenseur caché à combattre.
pub(super) fn assault_gain(view: &PlayerView, params: &AiParams, memo: &ChoiceMemo) -> Option<f64> {
    let hexes = &view.enemies_to_fight;
    let &hex = hexes
        .iter()
        .find(|hex| view.face_down_defenders.contains_key(hex))?;
    let Some(Feature::Site(site)) = view.map.space(hex)?.feature else {
        return None;
    };
    let mut fight = site_fight(view, params, hex, site)?;
    // Les ennemis visibles des cases à combattre : ceux que l'assaut provoque (le caché n'y est pas).
    fight.known = hexes.iter().flat_map(|&hex| to_fight(view, hex)).collect();
    let goal = goal_term(view, params, memo, &[]).now - goal_term(view, params, memo, hexes).now;
    Some(memo.outlooks.real(view, &fight, params) - goal)
}

/// Le combat au seuil duquel est le héros, avec ses cases : des ennemis connus à combattre, ou un
/// combat engagé dont rien n'est encore joué. `None` si un défenseur est encore face cachée (sa
/// révélation est une frontière) ou contre un héros.
fn threshold_fight(view: &PlayerView, params: &AiParams) -> Option<(Fight, Vec<Hex>)> {
    let (hexes, known) = match &view.combat {
        None => {
            let hexes = view.enemies_to_fight.clone();
            let known = hexes.iter().flat_map(|&hex| to_fight(view, hex)).collect();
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
        // La part d'un assaut coopératif ne rapporte que sa fraction de la cité.
        Some(Site::City(_)) => {
            let share = known.len() as f64 / garrison(view, known.len()) as f64;
            params.goals.city_reward * share
        }
        site => site
            .and_then(|site| params.goals.site_rewards.get(&site))
            .copied()
            .unwrap_or(0.0),
    };
    let fight = Fight {
        known,
        hidden: Vec::new(),
        rules: FightRules::at(site, view.time_of_day),
        reward,
    };
    Some((fight, hexes))
}

/// Les ennemis de cette case que le héros combat : dans un assaut coopératif, sa part (MKUE p. 13, 6).
fn to_fight(view: &PlayerView, hex: Hex) -> Vec<Enemy> {
    let assault = view.cooperative_assault.as_ref();
    match assault.filter(|assault| assault.city == hex) {
        Some(assault) => assault
            .enemies_of(view.player)
            .iter()
            .map(|token| token.enemy())
            .collect(),
        None => enemies(view.enemy_tokens.get(&hex)),
    }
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
    // Les buts de fin du tour, note à laquelle ce gain s'ajoute ; ouvrir le combat a déjà perdu l'Influence.
    let goal = goal_term(view, params, memo, &[]).end - goal_term(view, params, memo, &hexes).end;
    Some(outcome - goal)
}

/// Issue #333 (oracle des cités) : l'issue estimée, avec la main réelle, du combat au seuil duquel est
/// le héros ; `None` hors d'un seuil.
pub fn threshold_outcome(view: &PlayerView, params: &AiParams) -> Option<f64> {
    let (fight, _) = threshold_fight(view, params)?;
    Some(ChoiceMemo::default().outlooks.real(view, &fight, params))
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
    let reachable: Vec<(u32, (Fight, u32))> = fights
        .filter_map(|(approach, fight)| {
            let (cost, entry) = match approach {
                Approach::Next(hex) => (
                    cheapest(travel, |to| to.is_adjacent(hex)),
                    assault_cost(view, hex),
                ),
                Approach::On(hex) => (cheapest(travel, |to| to == hex), 0),
            };
            let cost = cost?;
            // Trop loin pour valoir quelque chose : son issue n'est pas estimée (A6).
            (nearness(cost, params.goals.reach) > 0.0).then_some((cost, (fight, entry)))
        })
        .collect();
    if reachable.is_empty() {
        return Vec::new();
    }
    let fights: Vec<(&Fight, u32)> = reachable
        .iter()
        .map(|(_, (fight, entry))| (fight, *entry))
        .collect();
    memo.outlooks
        .typical(view, &fights, params)
        .into_iter()
        .zip(&reachable)
        .map(|(value, &(cost, _))| value.max(0.0) * nearness(cost, params.goals.reach))
        .collect()
}

/// Issue #435 : les points de déplacement qu'une main dépense pour entrer dans ce site fortifié depuis une
/// case voisine (MKUE p. 7, 4.a) ; 0 pour un ennemi errant, qui se défie sans bouger.
fn assault_cost(view: &PlayerView, hex: Hex) -> u32 {
    let cost = view
        .map
        .space(hex)
        .map(|space| move_cost(space, &view.move_rules));
    match cost {
        Some(MoveCost::Fortified(points)) => u32::from(points),
        _ => 0,
    }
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

/// Assaillir une cité non conquise, depuis une case voisine (avenant 3), chaque défenseur vaincu
/// rapportant déjà sa part de `city_reward` : seul, ou pour une part égale d'un assaut coopératif.
fn cities(
    view: &PlayerView,
    params: &AiParams,
    travel: &[(Hex, u32)],
    memo: &ChoiceMemo,
    without: &[Hex],
) -> Vec<f64> {
    if !cities_open(view) {
        return Vec::new();
    }
    let reach = params.goals.reach;
    let standing = view
        .cities
        .iter()
        .filter(|(hex, city)| city.leader.is_none() && !without.contains(hex));
    standing
        .filter_map(|(&hex, city)| {
            let cost = cheapest(travel, |to| to.is_adjacent(hex))?;
            // Trop loin pour valoir quelque chose : son issue n'est pas estimée (A6).
            let near = nearness(cost, reach);
            if near <= 0.0 {
                return None;
            }
            let garrison = Garrison::of(view, hex, city.color);
            let outcome = |share| {
                let fights = garrison.shares(view, params, share);
                let fights: Vec<(&Fight, u32)> = fights.iter().map(|fight| (fight, 0)).collect();
                mean(&memo.outlooks.typical(view, &fights, params))
            };
            let alone = outcome(garrison.count());
            let best = match rally(view, params, hex) {
                Some(rally) if garrison.count() >= 2 => {
                    let part = garrison.count().div_ceil(1 + view.opponents.len());
                    alone.max(rally * outcome(part))
                }
                _ => alone,
            };
            Some(best.max(0.0) * near)
        })
        .collect()
}

/// L'attirance vers un équipier proche de cette cité (`goals.rally`) ; `None` si l'assaut coopératif
/// n'est pas permis (MKUE p. 13, *Cooperative City Assault* 1).
fn rally(view: &PlayerView, params: &AiParams, city: Hex) -> Option<f64> {
    if !view
        .scenario
        .is_some_and(|scenario| scenario.cooperative_assault_allowed())
    {
        return None;
    }
    let rally = params.goals.rally;
    let nearest = view
        .opponents
        .iter()
        .filter_map(|mate| Some(distance(mate.figure?, city)))
        .min()?;
    let beyond = f64::from((nearest - 1).max(0));
    Some((rally.beside - rally.per_hex * beyond).max(rally.far))
}

/// Entrer dans une cité, quel que soit son terrain (MKUE p. 7, 3.a, note).
const CITY_COST: u32 = 2;

/// L'issue moyenne, avec la main réelle une fois payée l'entrée, d'une part de `share` défenseurs de
/// cette cité ; `None` si la main ne permet pas d'entrer.
pub(super) fn share_outcome(
    view: &PlayerView,
    params: &AiParams,
    memo: &ChoiceMemo,
    (hex, color): (Hex, BasicColor),
    share: usize,
) -> Option<f64> {
    let fights = Garrison::of(view, hex, color).shares(view, params, share);
    entry_outcome(view, params, memo, hex, fights)
}

/// Spec #402 : l'issue de sa part de l'assaut coopératif en cours, avec la main réelle une fois payée
/// l'entrée : contre ses défenseurs s'ils sont tirés, sinon la moyenne des parts possibles. `None` sans
/// part, ou si la main ne permet pas d'entrer.
pub fn own_share_outcome(view: &PlayerView, params: &AiParams) -> Option<f64> {
    let assault = view.cooperative_assault.as_ref()?;
    let (city, player) = (assault.city, view.player);
    let color = view.cities.get(&city)?.color;
    let own = assault.shares.iter().find(|share| share.player == player)?;
    let memo = ChoiceMemo::default();
    if own.enemies.is_empty() {
        let count = usize::from(own.count);
        return share_outcome(view, params, &memo, (city, color), count);
    }
    let known: Vec<Enemy> = own.enemies.iter().map(|token| token.enemy()).collect();
    let part = known.len() as f64 / garrison(view, known.len()) as f64;
    let fight = Fight {
        known,
        hidden: Vec::new(),
        rules: FightRules::at(Some(Site::City(color)), view.time_of_day),
        reward: params.goals.city_reward * part,
    };
    entry_outcome(view, params, &memo, city, vec![fight])
}

/// L'issue moyenne de ces combats dans `city`, avec ceux que l'entrée provoque, une fois celle-ci payée
/// de la meilleure façon ; `None` si la main ne permet pas d'entrer.
fn entry_outcome(
    view: &PlayerView,
    params: &AiParams,
    memo: &ChoiceMemo,
    city: Hex,
    mut fights: Vec<Fight>,
) -> Option<f64> {
    let provoked = provoked_by_entry(view, city);
    for fight in &mut fights {
        fight.known.extend(&provoked);
    }
    let missing = CITY_COST.saturating_sub(view.move_points);
    Resources::after_moving(view, missing)
        .iter()
        .map(|resources| {
            let outcomes = fights
                .iter()
                .map(|fight| memo.outlooks.value(view, fight, params, resources));
            mean(&outcomes.collect::<Vec<f64>>())
        })
        .reduce(f64::max)
}

/// Les ennemis errants que provoque l'entrée dans cette cité (MKUE p. 13, 6.c), sauf ceux qu'un participant
/// précédent a déjà engagés (Compendium, *Cities* S12) ; aucun avec Distorsion spatiale.
fn provoked_by_entry(view: &PlayerView, city: Hex) -> Vec<Enemy> {
    let Some(figure) = view.figure.filter(|_| !view.move_rules.space_bending) else {
        return Vec::new();
    };
    let engaged = |hex: &Hex| {
        let assault = view.cooperative_assault.as_ref();
        assault.is_some_and(|assault| assault.engaged.contains(hex))
    };
    provoked(figure, city, &rampaging(view))
        .into_iter()
        .filter(|hex| !engaged(hex))
        .flat_map(|hex| enemies(view.enemy_tokens.get(&hex)))
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

/// Les défenseurs d'une cité, visibles puis cachés.
struct Garrison {
    color: BasicColor,
    known: Vec<Enemy>,
    hidden: Vec<EnemyColor>,
}

impl Garrison {
    fn of(view: &PlayerView, hex: Hex, color: BasicColor) -> Garrison {
        let hidden = view.face_down_defenders.get(&hex);
        Garrison {
            color,
            known: enemies(view.enemy_tokens.get(&hex)),
            hidden: hidden.cloned().unwrap_or_default(),
        }
    }

    fn count(&self) -> usize {
        self.known.len() + self.hidden.len()
    }

    /// Les combats contre `share` de ces défenseurs, un par groupe possible : les jetons d'une part
    /// sont tirés au hasard (MKUE p. 13, 5). Chacun rapporte sa fraction de `city_reward`.
    fn shares(&self, view: &PlayerView, params: &AiParams, share: usize) -> Vec<Fight> {
        let count = self.count();
        let reward = params.goals.city_reward * share as f64 / count.max(1) as f64;
        (0u32..1 << count)
            .filter(|group| group.count_ones() as usize == share)
            .map(|group| {
                let taken = |index: usize| group & (1 << index) != 0;
                let known = self.known.iter().enumerate();
                let hidden = self.hidden.iter().enumerate();
                Fight {
                    known: known
                        .filter(|&(index, _)| taken(index))
                        .map(|(_, &enemy)| enemy)
                        .collect(),
                    hidden: hidden
                        .filter(|&(index, _)| taken(self.known.len() + index))
                        .map(|(_, &color)| color)
                        .collect(),
                    rules: FightRules::at(Some(Site::City(self.color)), view.time_of_day),
                    reward,
                }
            })
            .collect()
    }
}

/// Explorer : le coût de la case la plus proche d'où poser la prochaine tuile (voisine d'une case d'un
/// emplacement permis, MKUE p. 7, 5.a et 5.e ; issue #412), tant que la pioche de tuiles a des tuiles.
pub(super) fn exploration_cost(view: &PlayerView, travel: &[(Hex, u32)]) -> Option<u32> {
    if view.tile_deck.countryside + view.tile_deck.core == 0 {
        return None;
    }
    let shape = view.scenario?.shape();
    let unexplored: HashSet<Hex> = view
        .map
        .free_neighbor_positions()
        .into_iter()
        .filter(|&position| {
            placement(&view.map, shape, position, view.next_tile) == Placement::Allowed
        })
        .flat_map(TilePosition::hexes)
        .collect();
    cheapest(travel, |hex| {
        hex.neighbors().iter().any(|near| unexplored.contains(near))
    })
}

/// Recruter (MKUE p. 8, 4.a) : un but par site où se recrute une unité de l'offre, la meilleure.
/// Valeur : niveau × `units` × part des manches restantes, moins celle de l'unité renvoyée faute
/// de jeton de commandement libre (MKUE p. 5, 4.a) ; faisabilité : `affordable`.
fn recruitment(view: &PlayerView, params: &AiParams, travel: &[(Hex, u32)]) -> Vec<GoalTerm> {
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
    let influence = Influence::of(view);
    let sites = view.map.tiles().flat_map(|(position, _)| position.hexes());
    sites
        .filter_map(|hex| {
            let Some(Feature::Site(site)) = view.map.space(hex).and_then(|space| space.feature)
            else {
                return None;
            };
            let place = recruit_place(view, hex, site)?;
            if site == Site::Keep && owner_inside(view, hex) {
                return None;
            }
            let best = offer
                .iter()
                .map(|unit| unit.definition())
                .filter(|definition| place.is_none_or(|place| definition.recruit.contains(&place)))
                .map(|definition| {
                    let gain = worth(definition.level) - disbanded;
                    let cost = (f64::from(definition.influence) - f64::from(bonus)).max(0.0);
                    let worth = |influence| gain.max(0.0) * affordable(influence, cost);
                    GoalTerm {
                        now: worth(influence.now),
                        end: worth(influence.next),
                    }
                })
                .fold(GoalTerm::default(), |best, unit| GoalTerm {
                    now: best.now.max(unit.now),
                    end: best.end.max(unit.end),
                });
            let near = nearness(cheapest(travel, |to| to == hex)?, params.goals.reach);
            Some(GoalTerm {
                now: best.now * near,
                end: best.end * near,
            })
        })
        .collect()
}

/// Issue #435 : à quel point cette Influence paie ce coût : 1 si elle y suffit, 0 à la moitié, négatif en
/// dessous (un but négatif ne compte pas). Une unité qu'aucune main ne paie gardait le héros à ses pieds.
fn affordable(influence: f64, cost: f64) -> f64 {
    if influence >= cost {
        1.0
    } else {
        2.0 * influence / cost - 1.0
    }
}

/// Issue #388 (spec #198, C19) : le propriétaire de la forteresse de cette case s'y trouve : le
/// héros n'y entre pas.
fn owner_inside(view: &PlayerView, hex: Hex) -> bool {
    view.shields.get(&hex).is_some_and(|&owner| {
        view.opponents
            .iter()
            .any(|other| other.player == owner && other.figure == Some(hex))
    })
}
