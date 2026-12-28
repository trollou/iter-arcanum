//! Essai #387, jetable : le budget de recherche près d'une cité, et la suite gardée d'un coup à l'autre.
//! Réglé par des variables d'environnement, sans effet sans elles.
use std::collections::VecDeque;
use std::sync::OnceLock;

use arcanum_core::{Action, Feature, Hex, Interrupt, PlayerView, SimNode, SimStep, Simulator};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::note::distance;
use super::params::AiParams;
use super::plan::{End, Line, plan_and_line};
use crate::grouping::group_actions;

pub fn on(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v != "0")
}

fn number(name: &str) -> Option<usize> {
    std::env::var(name).ok()?.parse().ok()
}

/// L'attirance minimale vers une cité à prendre, à partir de la manche `EX_FROM`.
pub(super) fn pull(view: &PlayerView) -> f64 {
    static PULL: OnceLock<(usize, f64)> = OnceLock::new();
    let &(from, pull) = PULL.get_or_init(|| {
        let pull = std::env::var("EX_PULL").ok().and_then(|v| v.parse().ok());
        (number("EX_FROM").unwrap_or(99), pull.unwrap_or(0.0))
    });
    static LEVEL: OnceLock<usize> = OnceLock::new();
    let level = *LEVEL.get_or_init(|| number("EX_LEVEL").unwrap_or(0));
    if view.round as usize >= from && usize::from(view.level) >= level {
        pull
    } else {
        0.0
    }
}

/// (distance d'une cité, facteur du budget, largeur, largeur en combat)
fn boost() -> &'static (i32, usize, Option<usize>, Option<usize>) {
    static BOOST: OnceLock<(i32, usize, Option<usize>, Option<usize>)> = OnceLock::new();
    BOOST.get_or_init(|| {
        (
            number("EX_CITY").map_or(-1, |n| n as i32),
            number("EX_NODES").unwrap_or(1),
            number("EX_BEAM"),
            number("EX_CBEAM"),
        )
    })
}

/// Le budget, multiplié quand une cité à prendre est à `EX_CITY` cases ou moins.
pub fn budget(view: &PlayerView, params: &AiParams) -> AiParams {
    let &(reach, factor, beam, combat) = boost();
    let mut params = params.clone();
    let near = view.figure.is_some_and(|figure| {
        view.cities
            .iter()
            .any(|(&hex, city)| city.leader.is_none() && distance(figure, hex) <= reach)
    });
    // Fin de partie : d'autres poids à partir de la manche `EX_FROM`, une cité connue restant à prendre.
    let known = view.cities.values().any(|city| city.leader.is_none());
    if number("EX_FROM").is_some_and(|from| view.round as usize >= from) && known {
        let real = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
        if let Some(v) = real("EX_REWARD") {
            params.goals.city_reward = v;
        }
        if let Some(v) = real("EX_WOUND") {
            params.note.expected_wound = -v;
            params.note.wound_in_hand = -v / 1.5;
        }
        if let Some(v) = real("EX_EXPLO") {
            params.goals.exploration *= v;
        }
        if let Some(v) = real("EX_RECRUIT") {
            params.goals.recruitment *= v;
        }
    }
    if near && params.planner.max_nodes >= 2000 {
        params.planner.max_nodes *= factor;
        if let Some(beam) = beam {
            params.planner.beam_width *= beam;
        }
        if let Some(combat) = combat {
            params.planner.combat_beam_width *= combat;
        }
    }
    params
}

type Kept = Option<(SimNode, VecDeque<Action>, f64)>;

/// Le choix du planificateur, ou la suite du coup précédent si la nouvelle recherche fait moins bien.
pub fn keep_line(
    kept: &mut Kept,
    simulator: &Simulator,
    legal: &[Action],
    params: &AiParams,
    rng: &mut ChaCha8Rng,
    forbidden: &[usize],
) -> usize {
    let root = simulator.root();
    let (plan, line) = plan_and_line(root, params, rng, forbidden, simulator.interrupt());
    let mut choice = plan.choice;
    if on("EX_TRACE") {
        eprintln!(
            "plan {:?} gardé {:?} -> {:.150}",
            line.as_ref().map(|line| line.value),
            kept.as_ref().map(|(at, _, value)| (at.same_state(root), *value)),
            format!("{:?}", legal[choice])
        );
    }
    let mut next = line.map(|line| (VecDeque::from(line.actions), line.value));
    if let Some((expected, rest, value)) = kept.take()
        && expected.same_state(root)
        && next.as_ref().is_none_or(|(_, new)| value > new + 1e-9)
        && let Some(index) = rest
            .front()
            .and_then(|first| legal.iter().position(|action| action == first))
        && !forbidden.contains(&index)
    {
        choice = index;
        next = Some((rest, value));
    }
    if let Some((mut rest, value)) = next
        && rest.pop_front().as_ref() == legal.get(choice)
        && !rest.is_empty()
        && let Ok(SimStep::Continue(node)) = root.play(&legal[choice])
    {
        *kept = Some((node, rest, value));
    }
    choice
}

/// Un nœud et les coups qui y mènent.
type Reached = (SimNode, Vec<Action>);

fn play(node: &SimNode, action: &Action) -> Option<SimNode> {
    match node.play(action) {
        Ok(SimStep::Continue(next)) => Some(next),
        _ => None,
    }
}

/// La meilleure suite qui assaille une cité (`EX_PROBE=1`), ou aussi un site fortifié (`2`), cherchée à
/// part : l'entrée la moins chère en cartes, puis le combat, avec tout le budget à chaque coup.
fn assaults(root: &SimNode, params: &AiParams, interrupt: &Interrupt) -> Option<Whole> {
    let scope = number("EX_PROBE").unwrap_or(0);
    let view = root.view();
    let figure = view.figure?;
    if scope == 0 || view.combat.is_some() || !view.enemies_to_fight.is_empty() {
        return None;
    }
    let held = |hex: &Hex| {
        !view.shields.contains_key(hex)
            && view
                .enemy_tokens
                .get(hex)
                .is_some_and(|tokens| !tokens.is_empty())
    };
    let mut targets: Vec<Hex> = view
        .cities
        .iter()
        .filter(|(_, city)| city.leader.is_none())
        .map(|(&hex, _)| hex)
        .collect();
    if scope >= 2 {
        targets.extend(
            view.map
                .tiles()
                .flat_map(|(position, _)| position.hexes())
                .filter(|&hex| {
                    matches!(view.map.space(hex).and_then(|space| space.feature),
                        Some(Feature::Site(site)) if site.is_fortified())
                        && !view.cities.contains_key(&hex)
                }),
        );
    }
    let far = number("EX_FAR").unwrap_or(3) as i32;
    targets.retain(|hex| held(hex) && distance(figure, *hex) <= far);
    let mut best: Option<Whole> = None;
    for target in targets {
        for (node, path) in entries(root, target) {
            let hand = node.view().hand.len();
            let steps = path.len();
            let line = play(&node, &Action::StartCombat).and_then(|node| {
                let path = path.into_iter().chain([Action::StartCombat]).collect();
                verified(node, path, params, &[], interrupt)
            });
            if on("EX_TRACE") {
                eprintln!(
                    "sonde {target:?} main {hand} entrée {steps} : {:?}",
                    line.as_ref().map(|line| (line.value, line.actions.len()))
                );
            }
            let Some(line) = line else {
                continue;
            };
            if best.as_ref().is_none_or(|known| line.value > known.value) {
                best = Some(line);
            }
        }
    }
    best
}

/// Les entrées dans `target` : des cartes qui donnent du déplacement, des pas qui en rapprochent. Celles
/// qui gardent le plus de cartes d'abord.
fn entries(root: &SimNode, target: Hex) -> Vec<Reached> {
    const WIDTH: usize = 24;
    const DEPTH: usize = 7;
    let mut found: Vec<(usize, Reached)> = Vec::new();
    let mut level: Vec<Reached> = vec![(root.clone(), Vec::new())];
    for _ in 0..DEPTH {
        let mut next: Vec<((usize, i32, i64), Reached)> = Vec::new();
        for (node, path) in &level {
            let view = node.view();
            let Some(here) = view.figure else { continue };
            let legal = node.legal_actions();
            for group in group_actions(&view, &legal) {
                let action = &legal[group.representative];
                let step = match action {
                    Action::MoveHero { to } => distance(*to, target) < distance(here, target),
                    Action::PlayCard { .. } | Action::ActivateUnit { .. } => true,
                    _ => false,
                };
                if !step {
                    continue;
                }
                let Some(after) = play(node, action) else {
                    continue;
                };
                if next.iter().any(|(_, (known, _))| known.same_state(&after)) {
                    continue;
                }
                let seen = after.view();
                let moved = matches!(action, Action::MoveHero { .. });
                if !moved && seen.move_points <= view.move_points {
                    continue;
                }
                let mut path = path.clone();
                path.push(action.clone());
                if moved && seen.figure == Some(target) {
                    found.push((seen.hand.len(), (after, path)));
                    continue;
                }
                let gap = seen.figure.map_or(99, |hex| distance(hex, target));
                let key = (
                    usize::MAX - seen.hand.len(),
                    gap,
                    -i64::from(seen.move_points),
                );
                next.push((key, (after, path)));
            }
        }
        next.sort_by_key(|(key, _)| *key);
        next.truncate(WIDTH);
        level = next.into_iter().map(|(_, reached)| reached).collect();
        if level.is_empty() {
            break;
        }
    }
    found.sort_by_key(|(hand, _)| usize::MAX - hand);
    found.truncate(number("EX_ENTRIES").unwrap_or(3));
    found.into_iter().map(|(_, reached)| reached).collect()
}

/// Une suite entière, de la racine à une frontière : sa valeur n'est plus une estimation de combat.
#[derive(Clone)]
struct Whole {
    actions: Vec<Action>,
    value: f64,
}

/// Les recherches d'un coup : celle de Normal, et une par largeur de combat de `EX_PB`.
fn planners(params: &AiParams) -> Vec<AiParams> {
    static WIDTHS: OnceLock<Vec<usize>> = OnceLock::new();
    let widths = WIDTHS.get_or_init(|| {
        std::env::var("EX_PB").map_or(Vec::new(), |text| {
            text.split(',').filter_map(|w| w.parse().ok()).collect()
        })
    });
    let extra = widths.iter().map(|&width| {
        let mut narrow = params.clone();
        narrow.planner.combat_beam_width = width;
        if let Some(nodes) = number("EX_PN") {
            narrow.planner.max_nodes = nodes;
        }
        narrow
    });
    std::iter::once(params.clone()).chain(extra).collect()
}

/// `actions` depuis `root` atteint-elle une frontière ?
fn is_whole(root: &SimNode, actions: &[Action]) -> bool {
    let mut node = root.clone();
    for action in actions {
        match node.play(action) {
            Ok(SimStep::Continue(next)) => node = next,
            Ok(SimStep::Frontier(_)) => return true,
            Err(_) => return false,
        }
    }
    false
}

/// Joue la suite depuis `node` (atteint par `path`), une recherche neuve à chaque coup, jusqu'à une
/// frontière : la meilleure suite entière rencontrée.
fn verified(
    mut node: SimNode,
    mut path: Vec<Action>,
    params: &AiParams,
    forbidden: &[usize],
    interrupt: &Interrupt,
) -> Option<Whole> {
    let planners = planners(params);
    let mut rng = ChaCha8Rng::seed_from_u64(0);
    let mut whole: Option<Whole> = None;
    let mut first = true;
    for _ in 0..60 {
        let forbidden = if first { forbidden } else { &[] };
        first = false;
        let mut guess: Option<Whole> = None;
        for params in &planners {
            let (plan, line) = plan_and_line(&node, params, &mut rng, forbidden, interrupt);
            let line = match line {
                Some(line) => Whole {
                    actions: line.actions,
                    value: line.value,
                },
                None => Whole {
                    actions: vec![node.legal_actions().get(plan.choice)?.clone()],
                    value: f64::NEG_INFINITY,
                },
            };
            if line.value.is_finite()
                && whole.as_ref().is_none_or(|known| line.value > known.value + 1e-9)
                && is_whole(&node, &line.actions)
            {
                whole = Some(Whole {
                    actions: path.iter().chain(&line.actions).cloned().collect(),
                    value: line.value,
                });
            }
            if guess.as_ref().is_none_or(|known| line.value > known.value) {
                guess = Some(line);
            }
        }
        let guess = guess?;
        // Plus rien ne promet mieux que la suite entière connue.
        if whole
            .as_ref()
            .is_some_and(|known| guess.value.is_finite() && guess.value <= known.value + 1e-9)
        {
            return whole;
        }
        let action = guess.actions.first()?.clone();
        path.push(action.clone());
        match node.play(&action) {
            Ok(SimStep::Continue(next)) => node = next,
            // Un coup seul (aucune recherche) qui ferme la suite : sans valeur connue.
            _ => return whole,
        }
    }
    whole
}

/// Le choix vérifié : la meilleure suite entière, celle du planificateur menée au bout ou celle d'un
/// assaut, puis suivie sans nouvelle recherche jusqu'à la frontière.
pub fn verified_choice(
    kept: &mut Kept,
    simulator: &Simulator,
    legal: &[Action],
    params: &AiParams,
    forbidden: &[usize],
) -> Option<usize> {
    let root = simulator.root();
    let interrupt = simulator.interrupt();
    // `EX_NEAR` : seulement à ce nombre de cases d'une cité à prendre, ou en combat dans une cité.
    if let Some(near) = number("EX_NEAR") {
        let view = root.view();
        let figure = view.figure?;
        let close = view.cities.iter().any(|(&hex, city)| {
            city.leader.is_none() && distance(figure, hex) <= near as i32
        });
        if !close {
            *kept = None;
            return None;
        }
    }
    let (mut rest, value) = match kept.take() {
        Some((expected, rest, value)) if expected.same_state(root) => (rest, value),
        _ => {
            let plain = verified(root.clone(), Vec::new(), params, forbidden, interrupt);
            let assault = assaults(root, params, interrupt);
            if on("EX_TRACE") {
                eprintln!(
                    "choix: plan {:?} assaut {:?}",
                    plain.as_ref().map(|line| (line.value, line.actions.len())),
                    assault.as_ref().map(|line| (line.value, line.actions.len()))
                );
            }
            let best = plain
                .into_iter()
                .chain(assault)
                .reduce(|a, b| if b.value > a.value { b } else { a })?;
            (VecDeque::from(best.actions), best.value)
        }
    };
    let first = rest.pop_front()?;
    let index = legal.iter().position(|action| *action == first)?;
    if forbidden.contains(&index) {
        return None;
    }
    if !rest.is_empty()
        && let Some(node) = play(root, &first)
    {
        *kept = Some((node, rest, value));
    }
    Some(index)
}

/// Pour Difficile : la meilleure suite d'assaut et celle du planificateur menée au bout.
pub fn whole_lines(
    root: &SimNode,
    params: &AiParams,
    forbidden: &[usize],
    interrupt: &Interrupt,
) -> Vec<Line> {
    let legal = root.legal_actions();
    let plain = verified(root.clone(), Vec::new(), params, forbidden, interrupt);
    assaults(root, params, interrupt)
        .into_iter()
        .chain(plain)
        .filter(|whole| {
            let first = legal.iter().position(|a| Some(a) == whole.actions.first());
            first.is_some_and(|index| !forbidden.contains(&index))
        })
        .filter_map(|whole| {
            let (last, before) = whole.actions.split_last()?;
            let mut node = root.clone();
            for action in before {
                node = play(&node, action)?;
            }
            Some(Line {
                end: End::new(&node.view(), Some(last)),
                value: whole.value,
                actions: whole.actions.clone(),
            })
        })
        .collect()
}
