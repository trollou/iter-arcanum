//! Spec #201 : le planificateur, recherche en faisceau des suites de coups du tour dans le
//! simulateur scellé, jusqu'aux points de non-retour (MKUE p. 5, *Reverting*).

use std::collections::HashMap;
use std::rc::Rc;

use arcanum_core::{
    Action, CardId, CardPlay, DeedCard, Effect, FrontierReason, Hex, ManaPayment, OpponentView,
    PlayerView, SimNode, SimStep, Spell,
};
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
    /// Maquette #303 : les coups joués depuis la racine.
    path: Trail,
}

/// Maquette #303 : une suite de coups, partagée entre les nœuds qui la prolongent.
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

/// Maquette #303 : le meilleur d'un choix de la racine, avec la suite qui y mène (son premier coup
/// compris, et le coup de la frontière s'il y en a un).
#[derive(Clone, Debug)]
pub struct Line {
    pub choice: usize,
    pub value: f64,
    pub depth: u32,
    pub actions: Vec<Action>,
}

/// Maquette #303 : toutes les destinations atteintes par `plan`, chacune avec sa meilleure suite, la
/// meilleure d'abord. Une destination : la case, le coup qui atteint la frontière (sans ses
/// variantes de paiement ni de défausse), les unités, les ennemis vaincus.
pub fn plan_ends(
    root: &SimNode,
    params: &AiParams,
    forbidden: &[usize],
) -> (Vec<(String, Line)>, usize) {
    let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    let mut lines = Vec::new();
    let mut ends = HashMap::new();
    let plan = plan_full(
        root,
        params,
        &mut rng,
        forbidden,
        Some(&mut lines),
        Some(&mut ends),
    );
    let legal = root.legal_actions();
    let mut ends: Vec<(String, Line)> = ends
        .into_iter()
        .filter_map(|(key, best): (String, Best)| {
            let actions = actions(&best.path);
            let choice = legal
                .iter()
                .position(|known| Some(known) == actions.first())?;
            Some((
                key,
                Line {
                    choice,
                    value: best.value,
                    depth: best.depth,
                    actions,
                },
            ))
        })
        .collect();
    if ends.is_empty() {
        let action = legal[plan.choice].clone();
        ends.push((
            "seul".into(),
            Line {
                choice: plan.choice,
                value: 0.0,
                depth: 1,
                actions: vec![action],
            },
        ));
    }
    ends.sort_by(|(a_key, a), (b_key, b)| {
        b.value
            .total_cmp(&a.value)
            .then(a.depth.cmp(&b.depth))
            .then(a.choice.cmp(&b.choice))
            .then(a_key.cmp(b_key))
    });
    (ends, plan.nodes)
}

/// La destination d'une feuille : où en est `view`, et le coup qui y atteint une frontière.
fn end_key(view: &PlayerView, frontier: Option<&Action>) -> String {
    let last = match frontier {
        None => "arrêt".to_string(),
        Some(action) => {
            let name = format!("{action:?}");
            let kind: String = name.chars().take_while(|c| c.is_alphanumeric()).collect();
            match action {
                Action::EndTurn { .. } | Action::PlayCard { .. } | Action::ActivateUnit { .. } => {
                    kind
                }
                _ => name,
            }
        }
    };
    let (won, left) = view.combat.as_ref().map_or((0, 0), |combat| {
        (usize::from(combat.ended), combat.enemies.len())
    });
    format!(
        "{:?} {last} u{} g{} c{won}/{left}",
        view.figure,
        view.units.len(),
        view.fame
    )
}

/// Maquette #303 : les suites de `plan`, la meilleure d'abord ; et les coups simulés.
pub fn plan_lines(root: &SimNode, params: &AiParams, forbidden: &[usize]) -> (Vec<Line>, usize) {
    let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    let mut lines = Vec::new();
    let plan = plan_with(root, params, &mut rng, forbidden, Some(&mut lines));
    if lines.is_empty() {
        lines.push(Line {
            choice: plan.choice,
            value: 0.0,
            depth: 1,
            actions: root
                .legal_actions()
                .get(plan.choice)
                .cloned()
                .into_iter()
                .collect(),
        });
    }
    lines.sort_by(|a, b| b.value.total_cmp(&a.value).then(a.depth.cmp(&b.depth)));
    (lines, plan.nodes)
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
    plan_with(root, params, rng, forbidden, None)
}

fn plan_with(
    root: &SimNode,
    params: &AiParams,
    rng: &mut ChaCha8Rng,
    forbidden: &[usize],
    lines: Option<&mut Vec<Line>>,
) -> Plan {
    plan_full(root, params, rng, forbidden, lines, None)
}

fn plan_full(
    root: &SimNode,
    params: &AiParams,
    rng: &mut ChaCha8Rng,
    forbidden: &[usize],
    lines: Option<&mut Vec<Line>>,
    ends: Option<&mut HashMap<String, Best>>,
) -> Plan {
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
    let planner = &params.planner;
    let mut search = Search::new(&view, &legal, groups.len(), params, forbidden);
    search.ends = ends.is_some().then(HashMap::new);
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
                search.best[leaf.first].offer(leaf.value, depth, &leaf.path);
            }
            break;
        }
        beam = search.keep_best(candidates, depth);
    }
    if let (Some(ends), Some(found)) = (ends, search.ends.take()) {
        *ends = found;
    }
    if let Some(lines) = lines {
        lines.extend(
            search
                .best
                .iter()
                .enumerate()
                .filter(|(_, best)| best.value > f64::NEG_INFINITY)
                .map(|(index, best)| Line {
                    choice: groups[index].representative,
                    value: best.value,
                    depth: best.depth,
                    actions: actions(&best.path),
                }),
        );
    }
    let choice = pick(&search.best, planner.noise, rng)
        .map_or(first_choice, |index| groups[index].representative);
    Plan {
        choice,
        nodes: search.nodes,
        duplicates: search.duplicates,
    }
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
    /// Renoncer à l'assaut accepté est écarté à toute profondeur, pas seulement en premier coup : sinon
    /// il jouait toutes ses cartes pour en avoir le droit (C77, D14).
    promised: bool,
    memo: ChoiceMemo,
    /// La meilleure feuille de chaque choix de la racine.
    best: Vec<Best>,
    nodes: usize,
    duplicates: usize,
    /// Maquette #303 : la meilleure feuille par destination, si on la demande.
    ends: Option<HashMap<String, Best>>,
}

impl<'a> Search<'a> {
    fn note_end(
        &mut self,
        view: &PlayerView,
        frontier: Option<&Action>,
        value: f64,
        depth: u32,
        path: &Trail,
    ) {
        if let Some(ends) = &mut self.ends {
            ends.entry(end_key(view, frontier))
                .or_insert(Best::NONE)
                .offer(value, depth, path);
        }
    }

    fn new(
        view: &PlayerView,
        legal: &[Action],
        choices: usize,
        params: &'a AiParams,
        forbidden: &'a [usize],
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
                if self.nodes >= self.params.planner.max_nodes {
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

    /// Un coup qu'aucune suite n'essaie : renoncer à l'assaut promis, ou marcher au-delà de la limite de
    /// pas du tour (chaque aller-retour gratuit est un état neuf, et le faisceau marchait jusqu'au bout
    /// du budget, D9).
    fn is_barred(&self, view: &PlayerView, action: &Action) -> bool {
        (self.promised && *action == Action::GiveUpCooperativeAssault)
            || (view.turn_steps >= MAX_TURN_STEPS && walks(action))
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
        let path = extend(&parent.path, action);
        // L2 : un coup refusé est écarté.
        let node = match parent.node.play(action).ok()? {
            SimStep::Frontier(reasons) => {
                let value = frontier_value_from(
                    (parent.value, parent.end),
                    &parent.view,
                    &reasons,
                    action,
                    self.params,
                    &self.memo,
                );
                self.best[first].offer(value, depth, &path);
                self.note_end(&parent.view, Some(action), value, depth, &path);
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
            self.best[first].offer(value, depth, &path);
            self.note_end(&view, None, value, depth, &path);
            return None;
        }
        // Ouvrir un combat vaut au moins son issue estimée, que la recherche atteigne sa fin ou
        // non (D12).
        if !self.in_fight
            && let Some(gain) = threshold_gain(&view, self.params, &self.memo)
        {
            self.best[first].offer(end + gain, depth, &path);
            self.note_end(&view, None, end + gain, depth, &path);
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
                self.best[node.first].offer(node.settled(), depth, &node.path);
                self.note_end(&node.view, None, node.settled(), depth, &node.path);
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
            self.best[pruned.first].offer(pruned.settled(), depth, &pruned.path);
            self.note_end(&pruned.view, None, pruned.settled(), depth, &pruned.path);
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
#[derive(Clone)]
struct Best {
    value: f64,
    depth: u32,
    path: Trail,
}

impl Best {
    const NONE: Best = Best {
        value: f64::NEG_INFINITY,
        depth: u32::MAX,
        path: None,
    };

    /// À valeur égale, la feuille la moins profonde : la suite la plus courte vers le même
    /// résultat (fil 3 : deux Herboristes qui se redressent l'un l'autre sans fin).
    fn offer(&mut self, value: f64, depth: u32, path: &Trail) {
        if value > self.value || (value == self.value && depth < self.depth) {
            *self = Best {
                value,
                depth,
                path: path.clone(),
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
        // Les cartes défaussées en fin de tour quittent la réserve de la manche : sans ce coût, la
        // note du nœud de départ ne voit pas la défausse (fil 3).
        Action::EndTurn { discard, .. } => {
            -note.round_reserve
                * discard
                    .iter()
                    .filter(|card| !card.card().is_wound())
                    .count() as f64
        }
        Action::PlayCard { card, play } if card.card().is_spell() => {
            rival_spell_gain(view, *card, play, params)
        }
        _ => 0.0,
    }
}
