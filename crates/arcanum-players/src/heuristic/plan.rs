//! Spec #201 : le planificateur, recherche en faisceau des suites de coups du tour dans le
//! simulateur scellé, jusqu'aux points de non-retour (MKUE p. 5, *Reverting*).

use std::collections::HashMap;
use std::rc::Rc;

use arcanum_core::{Action, FrontierReason, Hex, PlayerView, SimNode, SimStep};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::goals::{entry_gain, threshold_gain};
use super::note::{ChoiceMemo, card_value, notes};
use super::params::AiParams;
use super::rules::{MAX_TURN_STEPS, walks};
use crate::grouping::group_actions;

/// Le choix du planificateur : l'indice de l'action légale jouée, le nombre de coups simulés, et
/// parmi eux les états déjà atteints pendant ce choix (avenant 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub choice: usize,
    pub nodes: usize,
    pub duplicates: usize,
}

/// Un nœud du faisceau : l'état simulé, sa vue, sa note et le choix de la racine qui y mène.
struct Candidate {
    node: Rc<SimNode>,
    view: PlayerView,
    value: f64,
    /// Sa note de fin du tour, calculée avec `value` (avenant 1 : une fois par nœud).
    end: f64,
    first: usize,
}

impl Candidate {
    /// La valeur d'une suite arrêtée avant la fin du tour (budget épuisé, écartée du faisceau) :
    /// sa note de fin du tour, sans les points du tour qu'elle n'a pas dépensés. Sinon des points
    /// de déplacement gratuits (coût 0) faisaient préférer marcher en rond à finir le tour (fil 3).
    /// En plein combat, sa note, qui compte l'issue de la suite (avenant 3).
    fn settled(&self) -> f64 {
        if fighting(&self.view) {
            self.value
        } else {
            self.end
        }
    }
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
            duplicates: 0,
        };
    }
    let mut best = vec![Best::NONE; groups.len()];
    let mut nodes = 0;
    let planner = &params.planner;
    let memo = ChoiceMemo::default();
    let (value, end) = notes(&view, params, &memo);
    // Une fois le combat engagé, chaque décision a tout le budget : la recherche seule le juge.
    let in_fight = fighting(&view);
    // Renoncer à l'assaut accepté est écarté à toute profondeur, pas seulement en premier coup : sinon il
    // jouait toutes ses cartes pour en avoir le droit (avenant 3, D14).
    let promised = forbidden
        .iter()
        .any(|&index| legal.get(index) == Some(&Action::GiveUpCooperativeAssault));
    let opened = engaged(&view);
    let root = Rc::new(root.clone());
    let mut duplicates = 0;
    let mut beam = vec![Candidate {
        node: root,
        view,
        value,
        end,
        first: usize::MAX,
    }];
    let mut depth = 0;
    'search: while !beam.is_empty() {
        depth += 1;
        let mut candidates: Vec<Candidate> = Vec::new();
        // Les états atteints à ce niveau. Pas ceux des niveaux précédents : retrouvé plus profond
        // par un autre choix de la racine (déclarer l'attaque puis jouer Détermination, ou la jouer
        // seule), un état y perdrait sa suite, que le faisceau a pu écarter à l'autre niveau.
        let mut level = Seen::default();
        let mut expanded = 0;
        for parent in &beam {
            let legal = parent.node.legal_actions();
            for (index, group) in group_actions(&parent.view, &legal).iter().enumerate() {
                if nodes >= planner.max_nodes {
                    // Budget épuisé : le reste du faisceau et les candidats deviennent des feuilles.
                    // Pas ceux d'un combat ouvert pendant ce choix : leur note n'en voit pas les
                    // Blessures ; ils ont offert leur issue estimée si elle est positive.
                    for rest in beam.iter().skip(expanded).chain(&candidates) {
                        if rest.first != usize::MAX
                            && (opened || !engaged(&rest.view))
                            && !awaited(&rest.view)
                        {
                            best[rest.first].offer(rest.settled(), depth);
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
                if promised && *action == Action::GiveUpCooperativeAssault {
                    continue;
                }
                // La limite de pas du tour vaut aussi dans une suite : chaque aller-retour gratuit
                // est un état neuf, et le faisceau marchait jusqu'au bout du budget (D9).
                if parent.view.turn_steps >= MAX_TURN_STEPS && walks(action) {
                    continue;
                }
                match parent.node.play(action) {
                    // L2 : un coup refusé est écarté.
                    Err(_) => {}
                    Ok(SimStep::Frontier(reasons)) => {
                        let value = frontier_value_from(
                            (parent.value, parent.end),
                            &parent.view,
                            &reasons,
                            action,
                            params,
                            &memo,
                        );
                        best[first].offer(value, depth);
                    }
                    Ok(SimStep::Continue(node)) => {
                        // Avenant 1 : un état déjà atteint à ce niveau est écarté avant sa vue ; la
                        // suite qui l'a atteint la première garde sa valeur.
                        let node = Rc::new(node);
                        if !level.insert(&node) {
                            duplicates += 1;
                            continue;
                        }
                        let view = node.view();
                        let (value, end) = notes(&view, params, &memo);
                        if node.deciding() {
                            // Avenant 2 (D12) : ouvrir un combat vaut au moins son issue estimée,
                            // que la recherche atteigne sa fin ou non.
                            if !in_fight && let Some(gain) = threshold_gain(&view, params, &memo) {
                                best[first].offer(end + gain, depth);
                            }
                            candidates.push(Candidate {
                                node,
                                view,
                                value,
                                end,
                                first,
                            });
                        } else {
                            // L3, L6 : partie finie ou décision d'un autre joueur.
                            best[first].offer(value, depth);
                        }
                    }
                }
            }
            expanded += 1;
        }
        if planner.horizon.is_some_and(|horizon| depth >= horizon) {
            for leaf in &candidates {
                best[leaf.first].offer(leaf.value, depth);
            }
            break;
        }
        // Tri stable : à égalité, l'ordre de développement.
        candidates.sort_by(|a, b| b.value.total_cmp(&a.value));
        // Avenant 1 (fil 5) : les suites en combat ont leurs propres places, `combat_beam_width` en
        // plus des `beam_width` autres. La note d'un combat ne monte qu'à sa résolution (Gloire, Blessures évitées) :
        // triées avec les autres, elles en sortaient avant, et Normal ne combattait pas (C40).
        let mut kept = [0, 0];
        let (kept_candidates, pruned): (Vec<Candidate>, Vec<Candidate>) =
            candidates.into_iter().partition(|candidate| {
                let in_combat = engaged(&candidate.view) || awaited(&candidate.view);
                let width = if in_combat {
                    planner.combat_beam_width
                } else {
                    planner.beam_width
                };
                let class = &mut kept[usize::from(in_combat)];
                *class += 1;
                *class <= width
            });
        // Les suites écartées du faisceau deviennent des feuilles, arrêtées là : sans cela, un
        // choix de la racine dont aucune suite ne reste dans le faisceau n'aurait pas de valeur
        // (fil 3, un déplacement écarté au profit de cartes jouées de même note). Pas en plein
        // combat ni juste avant : la note n'y voit les Blessures qu'à l'assignation des dégâts.
        for pruned in pruned
            .iter()
            .filter(|pruned| !engaged(&pruned.view) && !awaited(&pruned.view))
        {
            best[pruned.first].offer(pruned.settled(), depth);
        }
        let candidates = kept_candidates;
        beam = candidates;
    }
    let choice =
        pick(&best, planner.noise, rng).map_or(first_choice, |index| groups[index].representative);
    Plan {
        choice,
        nodes,
        duplicates,
    }
}

/// Un combat en cours : un combat fini reste dans la vue jusqu'à la fin du tour, sans Blessure à
/// venir (avenant 1, fil 5).
fn fighting(view: &PlayerView) -> bool {
    view.combat.as_ref().is_some_and(|combat| !combat.ended)
}

/// En plein combat, ou juste avant (ennemis à combattre).
fn engaged(view: &PlayerView) -> bool {
    fighting(view) || !view.enemies_to_fight.is_empty()
}

/// Attendu dans une cité : son assaut coopératif est accepté, il n'y est pas encore entré (MKUE p. 13,
/// 6.b). Une suite arrêtée là ne vaut rien : ce serait renoncer.
fn awaited(view: &PlayerView) -> bool {
    view.cooperative_assault.as_ref().is_some_and(|assault| {
        assault.current_participant() == Some(view.player)
            && !assault.given_up.contains(&view.player)
            && view.figure != Some(assault.city)
    })
}

/// Les états atteints pendant un choix, par empreinte (avenant 1).
#[derive(Default)]
struct Seen(HashMap<u64, Vec<Rc<SimNode>>>);

impl Seen {
    /// Ajoute l'état ; faux s'il était déjà atteint.
    fn insert(&mut self, node: &Rc<SimNode>) -> bool {
        let same = self.0.entry(node.fingerprint()).or_default();
        if same.iter().any(|known| known.same_state(node)) {
            return false;
        }
        same.push(Rc::clone(node));
        true
    }
}

/// La meilleure feuille d'un choix de la racine : sa valeur, et la profondeur où elle est atteinte.
#[derive(Clone, Copy)]
struct Best {
    value: f64,
    depth: u32,
}

impl Best {
    const NONE: Best = Best {
        value: f64::NEG_INFINITY,
        depth: u32::MAX,
    };

    /// À valeur égale, la feuille la moins profonde : la suite la plus courte vers le même
    /// résultat (fil 3 : deux Herboristes qui se redressent l'un l'autre sans fin).
    fn offer(&mut self, value: f64, depth: u32) {
        if value > self.value || (value == self.value && depth < self.depth) {
            *self = Best { value, depth };
        }
    }
}

/// Le choix de plus grande valeur, bruit compris ; à égalité, la suite la plus courte, puis le
/// premier.
fn pick(best: &[Best], noise: f64, rng: &mut ChaCha8Rng) -> Option<usize> {
    let mut chosen: Option<(usize, f64, u32)> = None;
    for (index, leaf) in best.iter().enumerate() {
        if leaf.value == f64::NEG_INFINITY {
            continue;
        }
        let value = if noise > 0.0 {
            leaf.value + rng.random::<f64>() * noise
        } else {
            leaf.value
        };
        if chosen.is_none_or(|(_, top, depth)| value > top || (value == top && leaf.depth < depth))
        {
            chosen = Some((index, value, leaf.depth));
        }
    }
    chosen.map(|(index, _, _)| index)
}

/// Valeur espérée d'un coup qui atteint une frontière : la note du nœud d'où il part (de fin du
/// tour si le tour se ferme), la valeur de chaque raison et le gain connu du coup.
pub fn frontier_value(
    view: &PlayerView,
    reasons: &[FrontierReason],
    action: &Action,
    params: &AiParams,
) -> f64 {
    let memo = ChoiceMemo::default();
    let notes = notes(view, params, &memo);
    frontier_value_from(notes, view, reasons, action, params, &memo)
}

/// La case d'arrivée d'un déplacement qui ne fait que révéler des ennemis voisins (avenant 3) : les
/// voir ne les fait pas combattre.
fn revealing_step(action: &Action, reasons: &[FrontierReason]) -> Option<Hex> {
    match (action, reasons) {
        (
            Action::MoveHero { to } | Action::FollowRoute { to },
            [FrontierReason::Enemies { .. }],
        ) => Some(*to),
        _ => None,
    }
}

/// `frontier_value`, la note et la note de fin du tour du nœud de départ déjà calculées.
fn frontier_value_from(
    (note, end): (f64, f64),
    view: &PlayerView,
    reasons: &[FrontierReason],
    action: &Action,
    params: &AiParams,
    memo: &ChoiceMemo,
) -> f64 {
    if let Some(to) = revealing_step(action, reasons) {
        let mut arrived = view.clone();
        arrived.figure = Some(to);
        return notes(&arrived, params, memo).0;
    }
    let frontier = &params.frontier;
    // Avenant 2 : entrer dans un site d'aventure vaut l'issue du combat, pas la couleur tirée.
    let entry = matches!(action, Action::EnterAdventureSite)
        .then(|| entry_gain(view, params, memo))
        .flatten();
    let turn_end = reasons.contains(&FrontierReason::TurnEnd);
    let base = if turn_end { end } else { note };
    let reasons_value: f64 = reasons
        .iter()
        .map(|reason| match reason {
            FrontierReason::TurnEnd => 0.0,
            FrontierReason::Tile => frontier.tile,
            FrontierReason::Enemies { .. } if entry.is_some() => 0.0,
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
    // En plein combat, la note du nœud de départ ne voit pas encore les Blessures à venir
    // (convocation d'un ennemi, dé) : la frontière y vaut en plus `frontier.combat` (fil 3).
    let in_combat = if fighting(view) { frontier.combat } else { 0.0 };
    base + entry.unwrap_or(0.0) + reasons_value + in_combat + known_gain(action, params)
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
        // Les cartes défaussées en fin de tour quittent la réserve de la manche : sans ce coût, la
        // note du nœud de départ ne voit pas la défausse (fil 3).
        Action::EndTurn { discard, .. } => {
            -note.round_reserve
                * discard
                    .iter()
                    .filter(|card| !card.card().is_wound())
                    .count() as f64
        }
        _ => 0.0,
    }
}
