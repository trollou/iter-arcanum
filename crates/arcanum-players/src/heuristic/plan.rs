//! Spec #201 : le planificateur, recherche en faisceau des suites de coups du tour dans le
//! simulateur scellé, jusqu'aux points de non-retour (MKUE p. 5, *Reverting*).

use arcanum_core::{Action, FrontierReason, PlayerView, SimNode, SimStep};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::note::{card_value, note, turn_end_note};
use super::params::AiParams;
use crate::grouping::group_actions;

/// Le choix du planificateur : l'indice de l'action légale jouée, et le nombre de coups simulés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub choice: usize,
    pub nodes: usize,
}

/// Un nœud du faisceau : l'état simulé, sa vue, sa note et le choix de la racine qui y mène.
struct Candidate {
    node: SimNode,
    view: PlayerView,
    value: f64,
    first: usize,
}

/// Choisit l'action de la décision `root` (voir le pseudo-algorithme de la spec), sans jouer
/// d'abord une action légale de `forbidden` (écartée par une règle).
pub fn plan(root: &SimNode, params: &AiParams, rng: &mut ChaCha8Rng, forbidden: &[usize]) -> Plan {
    let view = root.view();
    let legal = root.legal_actions();
    let groups = group_actions(&view, &legal);
    let allowed = groups
        .iter()
        .filter(|group| !forbidden.contains(&group.representative));
    let first_choice = allowed
        .clone()
        .chain(&groups)
        .next()
        .map_or(0, |group| group.representative);
    if allowed.count() <= 1 {
        // L1 : une seule action, jouée sans simulation.
        return Plan {
            choice: first_choice,
            nodes: 0,
        };
    }
    let mut best = vec![f64::NEG_INFINITY; groups.len()];
    let mut nodes = 0;
    let planner = &params.planner;
    let value = note(&view, &params.note);
    let mut beam = vec![Candidate {
        node: root.clone(),
        view,
        value,
        first: usize::MAX,
    }];
    let mut depth = 0;
    'search: while !beam.is_empty() {
        depth += 1;
        let mut candidates: Vec<Candidate> = Vec::new();
        let mut expanded = 0;
        for parent in &beam {
            let legal = parent.node.legal_actions();
            for (index, group) in group_actions(&parent.view, &legal).iter().enumerate() {
                if nodes >= planner.max_nodes {
                    // Budget épuisé : le reste du faisceau et les candidats deviennent des feuilles.
                    for rest in beam.iter().skip(expanded).chain(&candidates) {
                        if rest.first != usize::MAX {
                            best[rest.first] = best[rest.first].max(rest.value);
                        }
                    }
                    break 'search;
                }
                nodes += 1;
                let first = if parent.first == usize::MAX {
                    if forbidden.contains(&group.representative) {
                        continue;
                    }
                    index
                } else {
                    parent.first
                };
                let action = &legal[group.representative];
                match parent.node.play(action) {
                    // L2 : un coup refusé est écarté.
                    Err(_) => {}
                    Ok(SimStep::Frontier(reasons)) => {
                        let value = frontier_value(&parent.view, &reasons, action, params);
                        best[first] = best[first].max(value);
                    }
                    Ok(SimStep::Continue(node)) => {
                        let view = node.view();
                        let value = note(&view, &params.note);
                        if node.deciding() {
                            candidates.push(Candidate {
                                node,
                                view,
                                value,
                                first,
                            });
                        } else {
                            // L3, L6 : partie finie ou décision d'un autre joueur.
                            best[first] = best[first].max(value);
                        }
                    }
                }
            }
            expanded += 1;
        }
        if planner.horizon.is_some_and(|horizon| depth >= horizon) {
            for leaf in &candidates {
                best[leaf.first] = best[leaf.first].max(leaf.value);
            }
            break;
        }
        // Tri stable : à égalité, l'ordre de développement.
        candidates.sort_by(|a, b| b.value.total_cmp(&a.value));
        candidates.truncate(planner.beam_width);
        beam = candidates;
    }
    let choice =
        pick(&best, planner.noise, rng).map_or(first_choice, |index| groups[index].representative);
    Plan { choice, nodes }
}

/// Le choix de plus grande valeur, bruit compris ; à égalité, le premier.
fn pick(best: &[f64], noise: f64, rng: &mut ChaCha8Rng) -> Option<usize> {
    let mut chosen: Option<(usize, f64)> = None;
    for (index, &value) in best.iter().enumerate() {
        if value == f64::NEG_INFINITY {
            continue;
        }
        let value = if noise > 0.0 {
            value + rng.random::<f64>() * noise
        } else {
            value
        };
        if chosen.is_none_or(|(_, top)| value > top) {
            chosen = Some((index, value));
        }
    }
    chosen.map(|(index, _)| index)
}

/// Valeur espérée d'un coup qui atteint une frontière : la note du nœud d'où il part (de fin du
/// tour si le tour se ferme), la valeur de chaque raison et le gain connu du coup.
pub fn frontier_value(
    view: &PlayerView,
    reasons: &[FrontierReason],
    action: &Action,
    params: &AiParams,
) -> f64 {
    let frontier = &params.frontier;
    let turn_end = reasons.contains(&FrontierReason::TurnEnd);
    let base = if turn_end {
        turn_end_note(view, &params.note)
    } else {
        note(view, &params.note)
    };
    let reasons_value: f64 = reasons
        .iter()
        .map(|reason| match reason {
            FrontierReason::TurnEnd => 0.0,
            FrontierReason::Tile => frontier.tile,
            FrontierReason::Enemies { colors } => colors
                .iter()
                .filter_map(|color| frontier.enemies.get(color))
                .map(|value| value.base + value.per_level * f64::from(view.level))
                .sum(),
            // La pioche de fin du tour remplit la main à chaque tour : ce n'est pas un gain.
            FrontierReason::Cards { .. } if turn_end => 0.0,
            FrontierReason::Cards { count } => frontier.cards * *count as f64,
            FrontierReason::Random => frontier.random,
            FrontierReason::OtherPlayer => frontier.other_player,
        })
        .sum();
    base + reasons_value + known_gain(action, params)
}

/// Ce que le coup nomme : une carte, une unité, une compétence ; ou ce qu'il coûte à coup sûr
/// (piller un village : Réputation −1, spec 041).
fn known_gain(action: &Action, params: &AiParams) -> f64 {
    let note = &params.note;
    match action {
        Action::GainAdvancedAction { card }
        | Action::BuyAdvancedAction { card }
        | Action::BuySpell { card, .. }
        | Action::TakeArtifact { card }
        | Action::TakeSpell { card }
        | Action::LearnAdvancedAction { card } => note.cards * card_value(card.card(), note),
        Action::ChooseSkill { skill } => {
            note.skill
                * note
                    .skill_overrides
                    .get(skill)
                    .copied()
                    .unwrap_or(note.skill_value)
        }
        Action::RecruitUnit { unit, .. } | Action::TakeUnitReward { unit, .. } => {
            note.units * f64::from(unit.unit.definition().level)
        }
        Action::PlunderVillage => -note.reputation,
        _ => 0.0,
    }
}
