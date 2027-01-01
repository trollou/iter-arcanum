//! Spec #201 : le planificateur, recherche en faisceau des suites de coups du tour dans le
//! simulateur scellé, jusqu'aux points de non-retour (MKUE p. 5, *Reverting*).

use std::collections::HashMap;
use std::mem::Discriminant;
use std::rc::Rc;

use arcanum_core::{
    Action, CardId, CardPlay, DeedCard, Effect, FinalScore, FrontierReason, Hex, Interrupt,
    ManaPayment, OpponentView, PlayerView, SimNode, SimStep, Spell, WoundPile,
};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::goals::{assault_gain, besieging, entry_gain, threshold_gain};
use super::note::{ChoiceMemo, card_value, notes};
use super::params::AiParams;
use super::prospect::prospect_with;
use super::rules::{MAX_TURN_STEPS, readies_twin, walks};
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
    /// Les coups joués depuis la racine.
    path: Trail,
}

/// Spec #303 : une suite de coups depuis la racine, partagée entre les nœuds qui la prolongent.
type Trail = Option<Rc<Step>>;

struct Step {
    action: Action,
    before: Trail,
}

fn extend(before: &Trail, action: &Action) -> Trail {
    Some(Rc::new(Step {
        action: action.clone(),
        before: before.clone(),
    }))
}

fn actions(trail: &Trail) -> Vec<Action> {
    let mut actions = Vec::new();
    let mut step = trail.as_ref();
    while let Some(here) = step {
        actions.push(here.action.clone());
        step = here.before.as_ref();
    }
    actions.reverse();
    actions
}

/// Spec #303 : où mène une suite de coups. Deux suites de même destination ne diffèrent que par le
/// chemin ou les cartes qui le paient : la recherche n'en compare qu'une.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct End {
    figure: Option<Hex>,
    last: LastMove,
    units: usize,
    fame: u32,
    /// Le combat est-il fini, et combien d'ennemis il reste.
    fight: Option<(bool, usize)>,
}

/// Le coup qui atteint la frontière.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum LastMove {
    /// La suite s'arrête avant.
    Stopped,
    /// Un coup dont les variantes (paiement, défausse) ne changent pas la destination.
    Kind(Discriminant<Action>),
    Exact(Action),
}

impl End {
    fn new(view: &PlayerView, frontier: Option<&Action>) -> Self {
        let last = match frontier {
            None => LastMove::Stopped,
            Some(
                action @ (Action::EndTurn { .. }
                | Action::PlayCard { .. }
                | Action::ActivateUnit { .. }),
            ) => LastMove::Kind(std::mem::discriminant(action)),
            Some(action) => LastMove::Exact(action.clone()),
        };
        End {
            figure: view.figure,
            last,
            units: view.units.len(),
            fame: view.fame,
            fight: view
                .combat
                .as_ref()
                .map(|combat| (combat.ended, combat.enemies.len())),
        }
    }
}

/// Spec #303 : une suite de coups du planificateur, celui de la frontière compris, sa destination et sa
/// valeur.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub end: End,
    pub value: f64,
    pub actions: Vec<Action>,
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

    /// En combat, juste avant, ou attendu dans la cité d'un assaut accepté.
    fn is_in_combat(&self) -> bool {
        engaged(&self.view) || awaited(&self.view)
    }
}

/// Choisit l'action de la décision `root` (voir le pseudo-algorithme de la spec), sans jouer
/// d'abord une action légale de `forbidden` (écartée par une règle).
pub fn plan(root: &SimNode, params: &AiParams, rng: &mut ChaCha8Rng, forbidden: &[usize]) -> Plan {
    plan_until(root, params, rng, forbidden, &Interrupt::default())
}

/// `plan`, arrêté par `interrupt` : son choix ne vaut alors plus rien, mais reste une action légale.
pub fn plan_until(
    root: &SimNode,
    params: &AiParams,
    rng: &mut ChaCha8Rng,
    forbidden: &[usize],
    interrupt: &Interrupt,
) -> Plan {
    search_turn(root, params, rng, forbidden, interrupt, false).0
}

/// Spec #303 : la meilleure suite vers chaque destination, celle que `plan` choisit d'abord, puis les
/// autres par valeur. Les paramètres d'une recherche n'ont pas de bruit.
pub fn plan_lines(
    root: &SimNode,
    params: &AiParams,
    forbidden: &[usize],
    interrupt: &Interrupt,
) -> Vec<Line> {
    let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    let (plan, chosen, ends) = search_turn(root, params, &mut rng, forbidden, interrupt, true);
    let first = chosen.unwrap_or_else(|| Line {
        end: End::new(&root.view(), None),
        value: 0.0,
        actions: root
            .legal_actions()
            .get(plan.choice)
            .cloned()
            .into_iter()
            .collect(),
    });
    let mut others: Vec<(u32, Line)> = ends
        .into_iter()
        .filter(|(end, best)| *end != first.end && best.path.is_some())
        .map(|(end, best)| {
            let line = Line {
                end,
                value: best.value,
                actions: actions(&best.path),
            };
            (best.depth, line)
        })
        .collect();
    // Tri stable : à égalité, l'ordre de découverte.
    others.sort_by(|(a_depth, a), (b_depth, b)| {
        b.value.total_cmp(&a.value).then(a_depth.cmp(b_depth))
    });
    std::iter::once(first)
        .chain(others.into_iter().map(|(_, line)| line))
        .collect()
}

/// Spec #303 : les coups de la suite que `plan` choisit, pour un joueur simulé.
pub fn plan_moves(
    root: &SimNode,
    params: &AiParams,
    forbidden: &[usize],
    interrupt: &Interrupt,
) -> Vec<Action> {
    let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    let (plan, chosen, _) = search_turn(root, params, &mut rng, forbidden, interrupt, false);
    match chosen {
        Some(line) => line.actions,
        None => root
            .legal_actions()
            .get(plan.choice)
            .cloned()
            .into_iter()
            .collect(),
    }
}

/// Les destinations trouvées, dans l'ordre de leur découverte.
type Ends = Vec<(End, Best)>;

/// La recherche du planificateur : son choix, la suite qui le vaut et, si `with_ends`, la meilleure
/// suite vers chaque destination.
fn search_turn(
    root: &SimNode,
    params: &AiParams,
    rng: &mut ChaCha8Rng,
    forbidden: &[usize],
    interrupt: &Interrupt,
    with_ends: bool,
) -> (Plan, Option<Line>, Ends) {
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
        let plan = Plan {
            choice: first_choice,
            nodes: 0,
            duplicates: 0,
        };
        return (plan, None, Vec::new());
    }
    let planner = &params.planner;
    let mut search = Search::new(&view, &legal, groups.len(), params, forbidden, interrupt);
    search.ends = with_ends.then(FoundEnds::default);
    let (value, end) = notes(&view, params, &search.memo);
    let mut beam = vec![Candidate {
        node: Rc::new(root.clone()),
        view,
        value,
        end,
        first: ROOT,
        path: None,
    }];
    let mut depth = 0;
    while !beam.is_empty() {
        depth += 1;
        let Some(candidates) = search.expand(&beam, depth) else {
            break;
        };
        if planner.horizon.is_some_and(|horizon| depth >= horizon) {
            for leaf in &candidates {
                search.offer(leaf.first, &leaf.view, None, leaf.value, depth, &leaf.path);
            }
            break;
        }
        beam = search.keep_best(candidates, depth);
    }
    let picked = pick(&search.best, planner.noise, rng);
    let plan = Plan {
        choice: picked.map_or(first_choice, |index| groups[index].representative),
        nodes: search.nodes,
        duplicates: search.duplicates,
    };
    let chosen = picked.and_then(|index| {
        let best = &search.best[index];
        Some(Line {
            end: best.end.clone()?,
            value: best.value,
            actions: actions(&best.path),
        })
    });
    let ends = search.ends.map(|ends| ends.found).unwrap_or_default();
    (plan, chosen, ends)
}

/// Les destinations trouvées, et la place de chacune.
#[derive(Default)]
struct FoundEnds {
    found: Ends,
    index: HashMap<End, usize>,
}

/// `Candidate::first` de la racine : aucun premier coup n'est encore joué.
const ROOT: usize = usize::MAX;

/// La recherche d'une décision : ce qui la règle, et ce qu'elle a trouvé jusqu'ici.
struct Search<'a> {
    params: &'a AiParams,
    /// Les actions légales de la racine écartées par une règle.
    forbidden: &'a [usize],
    /// Le combat est engagé : chaque décision a tout le budget, la recherche seule le juge.
    in_fight: bool,
    /// Le héros est en combat, ou des ennemis l'attendent.
    opened: bool,
    /// Renoncer à une part gagnable est écarté à toute profondeur, pas seulement en premier coup : c'est la
    /// règle qui en décide (spec #402), pas la valeur d'une suite.
    promised: bool,
    memo: ChoiceMemo,
    /// La meilleure feuille de chaque choix de la racine.
    best: Vec<Best>,
    nodes: usize,
    duplicates: usize,
    /// La meilleure suite vers chaque destination, si on la demande (spec #303).
    ends: Option<FoundEnds>,
    interrupt: &'a Interrupt,
}

impl<'a> Search<'a> {
    fn new(
        view: &PlayerView,
        legal: &[Action],
        choices: usize,
        params: &'a AiParams,
        forbidden: &'a [usize],
        interrupt: &'a Interrupt,
    ) -> Search<'a> {
        Search {
            params,
            forbidden,
            in_fight: fighting(view),
            opened: engaged(view),
            promised: forbidden
                .iter()
                .any(|&index| legal.get(index) == Some(&Action::GiveUpCooperativeAssault)),
            memo: ChoiceMemo::default(),
            best: vec![Best::NONE; choices],
            nodes: 0,
            duplicates: 0,
            ends: None,
            interrupt,
        }
    }

    /// Une feuille du choix `first` de la racine : la suite `path` y vaut `value` ; `frontier`, le coup
    /// qui atteint la frontière depuis `view`.
    fn offer(
        &mut self,
        first: usize,
        view: &PlayerView,
        frontier: Option<&Action>,
        value: f64,
        depth: u32,
        path: &Trail,
    ) {
        let end = || End::new(view, frontier);
        self.best[first].offer(value, depth, path, end);
        if let Some(ends) = &mut self.ends {
            let end = end();
            let place = *ends.index.entry(end.clone()).or_insert_with(|| {
                ends.found.push((end.clone(), Best::NONE));
                ends.found.len() - 1
            });
            ends.found[place].1.offer(value, depth, path, || end);
        }
    }

    /// Joue chaque choix de chaque nœud du faisceau : les nœuds du niveau suivant. `None` si le budget
    /// s'épuise ; les nœuds restants sont alors devenus des feuilles.
    fn expand(&mut self, beam: &[Candidate], depth: u32) -> Option<Vec<Candidate>> {
        let mut candidates: Vec<Candidate> = Vec::new();
        // Les états atteints à ce niveau. Pas ceux des niveaux précédents : retrouvé plus profond
        // par un autre choix de la racine (déclarer l'attaque puis jouer Détermination, ou la jouer
        // seule), un état y perdrait sa suite, que le faisceau a pu écarter à l'autre niveau.
        let mut level = Seen::default();
        for (expanded, parent) in beam.iter().enumerate() {
            let legal = parent.node.legal_actions();
            for (index, group) in group_actions(&parent.view, &legal).iter().enumerate() {
                if self.nodes >= self.params.planner.max_nodes || self.interrupt.raised() {
                    self.settle(beam[expanded..].iter().chain(&candidates), depth);
                    return None;
                }
                self.nodes += 1;
                let at_root = parent.first == ROOT;
                let action = &legal[group.representative];
                if (at_root && self.forbidden.contains(&group.representative))
                    || self.is_barred(&parent.view, action)
                {
                    continue;
                }
                let first = if at_root { index } else { parent.first };
                candidates.extend(self.try_action(parent, action, first, depth, &mut level));
            }
        }
        Some(candidates)
    }

    /// Un coup qu'aucune suite n'essaie : renoncer à l'assaut promis, marcher au-delà de la limite de
    /// pas du tour (chaque aller-retour gratuit est un état neuf, et le faisceau marchait jusqu'au bout
    /// du budget, D9), ou redresser une jumelle (D10) : une simulation joue la suite entière, et deux
    /// Herboristes dont un sous Loyauté sans faille s'y redressaient sans fin.
    fn is_barred(&self, view: &PlayerView, action: &Action) -> bool {
        (self.promised && *action == Action::GiveUpCooperativeAssault)
            || (view.turn_steps >= MAX_TURN_STEPS && walks(action))
            || readies_twin(view, action)
    }

    /// Joue `action` : une feuille de `first`, ou le nœud rendu.
    fn try_action(
        &mut self,
        parent: &Candidate,
        action: &Action,
        first: usize,
        depth: u32,
        level: &mut Seen,
    ) -> Option<Candidate> {
        // L2 : un coup refusé est écarté.
        let step = parent.node.play(action).ok()?;
        let path = extend(&parent.path, action);
        let node = match step {
            SimStep::Frontier(reasons) => {
                let value = frontier_value_from(
                    (parent.value, parent.end),
                    &parent.view,
                    &reasons,
                    action,
                    self.params,
                    &self.memo,
                );
                self.offer(first, &parent.view, Some(action), value, depth, &path);
                return None;
            }
            SimStep::Continue(node) => Rc::new(node),
        };
        // Un état déjà atteint à ce niveau est écarté avant sa vue ; la suite qui l'a atteint la
        // première garde sa valeur (C36).
        if !level.insert(&node) {
            self.duplicates += 1;
            return None;
        }
        let view = node.view();
        let (value, end) = notes(&view, self.params, &self.memo);
        if !node.deciding() {
            // L3, L6 : partie finie ou décision d'un autre joueur.
            self.offer(first, &view, None, value, depth, &path);
            return None;
        }
        // Ouvrir un combat vaut au moins son issue estimée, que la recherche atteigne sa fin ou
        // non (D12).
        if !self.in_fight
            && let Some(gain) = threshold_gain(&view, self.params, &self.memo)
        {
            self.offer(first, &view, None, end + gain, depth, &path);
        }
        Some(Candidate {
            node,
            view,
            value,
            end,
            first,
            path,
        })
    }

    /// Budget épuisé : ces nœuds deviennent des feuilles. Pas ceux d'un combat ouvert pendant ce choix :
    /// ils ont offert leur issue estimée au seuil, si elle est positive.
    fn settle<'b>(&mut self, nodes: impl Iterator<Item = &'b Candidate>, depth: u32) {
        for node in nodes.filter(|node| node.first != ROOT) {
            if (self.opened || !engaged(&node.view)) && !awaited(&node.view) {
                self.offer(
                    node.first,
                    &node.view,
                    None,
                    node.settled(),
                    depth,
                    &node.path,
                );
            }
        }
    }

    /// Les meilleurs candidats, qui forment le niveau suivant. Les suites en combat ont leurs propres
    /// places, `combat_beam_width` en plus des `beam_width` autres : la Gloire n'entre dans la note qu'à
    /// la résolution d'un combat ; triées avec les autres, elles sortaient avant, et Normal ne combattait
    /// pas (C40).
    fn keep_best(&mut self, mut candidates: Vec<Candidate>, depth: u32) -> Vec<Candidate> {
        let planner = &self.params.planner;
        // Tri stable : à égalité, l'ordre de développement.
        candidates.sort_by(|a, b| b.value.total_cmp(&a.value));
        let mut seen = [0, 0];
        let (kept, pruned): (Vec<Candidate>, Vec<Candidate>) =
            candidates.into_iter().partition(|candidate| {
                let in_combat = candidate.is_in_combat();
                let width = if in_combat {
                    planner.combat_beam_width
                } else {
                    planner.beam_width
                };
                let class = &mut seen[usize::from(in_combat)];
                *class += 1;
                *class <= width
            });
        // Les suites écartées deviennent des feuilles, arrêtées là : sans cela, un choix de la racine
        // dont aucune suite ne reste dans le faisceau n'aurait pas de valeur (un déplacement écarté
        // au profit de cartes jouées de même note). Pas en combat ni juste avant : une suite arrêtée
        // en plein combat n'est pas une façon de finir le tour.
        for pruned in pruned.iter().filter(|pruned| !pruned.is_in_combat()) {
            self.offer(
                pruned.first,
                &pruned.view,
                None,
                pruned.settled(),
                depth,
                &pruned.path,
            );
        }
        kept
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
pub(super) fn awaited(view: &PlayerView) -> bool {
    let inside = |city: Hex| {
        let here = view.figure.and_then(|figure| view.city_of(figure));
        here.is_some_and(|(home, _)| home == city)
    };
    view.cooperative_assault.as_ref().is_some_and(|assault| {
        assault.current_participant() == Some(view.player)
            && !assault.given_up.contains(&view.player)
            && !inside(assault.city)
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
#[derive(Clone)]
struct Best {
    value: f64,
    depth: u32,
    path: Trail,
    end: Option<End>,
}

impl Best {
    const NONE: Best = Best {
        value: f64::NEG_INFINITY,
        depth: u32::MAX,
        path: None,
        end: None,
    };

    /// À valeur égale, la feuille la moins profonde : la suite la plus courte vers le même
    /// résultat (fil 3 : deux Herboristes qui se redressent l'un l'autre sans fin).
    fn offer(&mut self, value: f64, depth: u32, path: &Trail, end: impl FnOnce() -> End) {
        if value > self.value || (value == self.value && depth < self.depth) {
            *self = Best {
                value,
                depth,
                path: path.clone(),
                end: Some(end()),
            };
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
    // Spec #358, C9 : de même engager un assaut de nuit, dont le défenseur est encore caché.
    let entry = match action {
        Action::EnterAdventureSite => entry_gain(view, params, memo),
        Action::StartCombat => assault_gain(view, params, memo),
        _ => None,
    };
    let turn_end = reasons.contains(&FrontierReason::TurnEnd);
    let base = if turn_end {
        end
    } else if *action == Action::EndCombat {
        // Spec #402 : finir le combat abandonne sa suite, que la note du nœud compte encore.
        note - prospect_with(view, params, &memo.plans).unwrap_or(0.0)
    } else {
        note
    };
    let reasons_value: f64 = reasons
        .iter()
        .map(|reason| match reason {
            FrontierReason::TurnEnd => 0.0,
            FrontierReason::Tile => frontier.tile * besieging(view, params),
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
    base + entry.unwrap_or(0.0) + reasons_value + in_combat + known_gain(view, action, params)
}

/// Ce qu'un sort contre les autres joueurs donne à coup sûr, lu dans ce qui est public (spec #206, C56) :
/// Lecture d'esprit, un cristal et la défausse probable de chaque adversaire (C69) ; Fuite de mana, une perte par adversaire (un cristal ou une Blessure) et
/// un des cristaux perdus. Moins les cristaux qui le paient.
fn rival_spell_gain(view: &PlayerView, card: CardId, play: &CardPlay, params: &AiParams) -> f64 {
    let note = &params.note;
    let (crystals, setbacks) = match card.effect(*play) {
        Some(Effect::GainCrystal(color)) if card.card() == DeedCard::Spell(Spell::MindRead) => (
            i8::from(!view.inventory.is_full(color)),
            view.opponents.iter().map(probable_discard).sum(),
        ),
        Some(Effect::OthersOnly) => {
            let held = |rival: &OpponentView| rival.inventory.total() > 0;
            (
                i8::from(view.opponents.iter().any(held)),
                view.opponents.len() as f64,
            )
        }
        _ => return 0.0,
    };
    let paid = i8::from(matches!(
        play,
        CardPlay::Cast {
            mana: ManaPayment::Crystal,
            ..
        }
    ));
    note.crystals * f64::from(crystals - paid) + note.setbacks * setbacks
}

/// La chance qu'un adversaire ait une carte de la couleur nommée, d'après la seule taille de sa main :
/// quatre couleurs, prises pour également probables.
fn probable_discard(rival: &OpponentView) -> f64 {
    1.0 - 0.75_f64.powf(rival.hand_size as f64)
}

/// Le joueur finit-il son dernier tour de la manche ? Sa main retournera dans son paquet, Blessures comprises
/// (MKUE p. 11, *Wounds and Healing* 1.c).
pub(crate) fn last_turn_of_round(view: &PlayerView) -> bool {
    view.round_announced_by.is_some()
        || view.on_last_turn
        || view.dummy.as_ref().is_some_and(|dummy| dummy.announced)
}

/// Les points que rend au score une Blessure retirée du jeu (MKUE p. 11, 4.a).
fn wound_score(view: &PlayerView) -> f64 {
    let score = view.provisional_score;
    let cleaned = FinalScore {
        wounds: score.wounds.saturating_sub(1),
        ..score
    };
    (cleaned.total() - score.total()) as f64
}

/// Ce que le coup nomme : une carte, une unité, une compétence ; ou ce qu'il coûte à coup sûr
/// (piller un village : Réputation −1, spec 041).
fn known_gain(view: &PlayerView, action: &Action, params: &AiParams) -> f64 {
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
        // La note du nœud de départ ne voit pas la fin du tour : les cartes défaussées quittent la réserve de
        // la manche (fil 3), les Blessures la main, ou le jeu sur la clairière (issue #435).
        Action::EndTurn { discard, glade, .. } => {
            let rested = discard.iter().filter(|card| card.card().is_wound()).count();
            let useful = discard.len() - rested;
            let relieved = if last_turn_of_round(view) {
                0
            } else {
                rested + usize::from(*glade == Some(WoundPile::Hand))
            };
            let removed = if glade.is_some() {
                note.score * wound_score(view)
            } else {
                0.0
            };
            removed - note.round_reserve * useful as f64 - note.wound_in_hand * relieved as f64
        }
        Action::PlayCard { card, play } if card.card().is_spell() => {
            rival_spell_gain(view, *card, play, params)
        }
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{
        BasicColor, CityHalf, CityState, CooperativeAssault, CooperativeStage, GameConfig, Hero,
        PlayerId, Scenario, apply, new_game, view,
    };

    // Spec #502, C37 — MKUE p. 13, 6.b : il entre dans la Mégapole par l'une ou l'autre moitié, et n'y est
    // alors plus attendu.
    #[test]
    fn entering_either_half_of_a_megapolis_is_arriving() {
        let config = GameConfig::solo(3, Scenario::sandbox(), Hero::Tovak);
        let state = new_game(&config, &mut config.rngs())
            .iter()
            .fold(Default::default(), apply);
        let mut view = view(&state, PlayerId::SOLO);
        let (left, right) = (Hex::new(0, 1), Hex::new(0, -1));
        let mut city = CityState::new(BasicColor::Green, 1);
        city.second = Some(CityHalf {
            hex: right,
            color: BasicColor::White,
            level: 1,
        });
        view.cities.insert(left, city);
        let mut assault = CooperativeAssault::proposed(view.player, left, &[(view.player, 1)]);
        assault.stage = CooperativeStage::Assaults;
        view.cooperative_assault = Some(assault);
        for (figure, expected) in [(Hex::ORIGIN, true), (left, false), (right, false)] {
            view.figure = Some(figure);
            assert_eq!(awaited(&view), expected, "{figure:?}");
        }
    }
}
