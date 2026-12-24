//! Maquette de la spec #303 : recherche plate sur des états tirés (étape A de la recherche
//! académique). Jamais fusionnée telle quelle.
//!
//! À chaque décision que les règles de Normal laissent ouverte : les meilleures suites du
//! planificateur de Normal, jouées sur les mêmes états tirés, puis poursuivies par une politique (le
//! planificateur, petit budget) jusqu'à la fin de `horizon` tours ; la meilleure moyenne gagne.

use std::collections::VecDeque;
use std::time::Instant;

use arcanum_core::{
    Action, GameRngs, GameState, Player, PlayerId, PlayerView, SimNode, SimStep, Simulator,
    pending_decision, simulate, view,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::heuristic::{AiParams, Line, Ruling, note, plan_ends, plan_lines, rule, turn_end_note};

#[derive(Clone, Debug)]
pub struct SearchConfig {
    /// Suites gardées à la racine.
    pub lines: usize,
    /// Simulations par décision, toutes suites confondues.
    pub rollouts: usize,
    /// Tours du joueur joués jusqu'au bout (1 : le tour en cours).
    pub horizon: usize,
    /// Coups simulés par plan de la politique.
    pub policy_nodes: usize,
    pub policy_beam: usize,
    pub policy_combat_beam: usize,
    /// Une suite ne remplace celle de Normal que si elle la dépasse de `margin` erreurs types.
    pub margin: f64,
    /// Suivre la suite choisie jusqu'à sa frontière sans chercher de nouveau.
    pub follow: bool,
    /// Le plus grand retard sur la suite de Normal, dans la note de Normal, pour être essayée.
    pub window: f64,
    /// Fils pour les simulations d'une décision.
    pub threads: usize,
    /// Étape B : un arbre avant la première frontière, avec cette constante d'exploration.
    pub tree: Option<f64>,
    /// Élargissement progressif de l'arbre : enfants ouverts ≤ `widen` × visites^0,5.
    pub widen: f64,
    /// Une recherche par segment (entre deux révélations), sur les destinations du tour ; ensuite, un
    /// plan neuf à chaque coup, tenu à la destination choisie.
    pub segments: bool,
    /// Portefeuille : des variantes de Normal (cités, recrutement, exploration, audace), chacune avec ses
    /// destinations et sa politique ; toutes jugées par la note de Normal.
    pub portfolio: bool,
    /// La politique revoit son plan à chaque coup, comme Normal, au lieu de suivre sa suite.
    pub replan: bool,
}

/// Ce que la recherche a fait, pour l'essai.
#[derive(Clone, Debug, Default)]
pub struct SearchStats {
    pub searches: usize,
    pub overruled: usize,
    pub rollouts: usize,
    pub nanos: u128,
    pub gain: f64,
}

pub struct SearchPlayer {
    params: AiParams,
    policy: AiParams,
    /// Les variantes du portefeuille et leur politique ; la première est Normal.
    variants: Vec<(AiParams, AiParams)>,
    config: SearchConfig,
    rng: ChaCha8Rng,
    follow: VecDeque<Action>,
    choice: Option<usize>,
    /// La destination choisie par la recherche du segment en cours.
    aim: Option<String>,
    aim_variant: usize,
    pub stats: std::sync::Arc<std::sync::Mutex<SearchStats>>,
}

impl SearchPlayer {
    pub fn new(seed: u64, params: AiParams, config: SearchConfig) -> Self {
        let mut policy = params.clone();
        policy.planner.max_nodes = config.policy_nodes;
        policy.planner.beam_width = config.policy_beam;
        policy.planner.combat_beam_width = config.policy_combat_beam;
        let cheap = |params: &AiParams| {
            let mut cheap = params.clone();
            cheap.planner = policy.planner.clone();
            cheap
        };
        let mut variants = vec![(params.clone(), policy.clone())];
        if config.portfolio {
            for index in 0..4 {
                let mut variant = params.clone();
                match index {
                    0 => {
                        variant.goals.city_reward *= 4.0;
                        variant.note.expected_wound *= 0.5;
                    }
                    1 => variant.goals.recruitment *= 3.0,
                    2 => variant.goals.exploration *= 2.5,
                    _ => variant.note.expected_wound *= 0.4,
                }
                let cheap = cheap(&variant);
                variants.push((variant, cheap));
            }
        }
        Self {
            params,
            policy,
            variants,
            aim_variant: 0,
            config,
            rng: ChaCha8Rng::seed_from_u64(seed),
            follow: VecDeque::new(),
            choice: None,
            aim: None,
            stats: Default::default(),
        }
    }

    /// Le coup d'un segment : la recherche au premier, puis le meilleur chemin vers sa destination.
    fn segment(&mut self, root: &SimNode, forbidden: &[usize]) -> usize {
        let line = match self.aim.clone() {
            Some(aim) => {
                let params = &self.variants[self.aim_variant].0;
                let (mut ends, _) = plan_ends(root, params, forbidden);
                let index = if aim == NORMAL {
                    // La destination de Normal : il la revoit à chaque coup.
                    Some(0)
                } else {
                    ends.iter().position(|(key, _)| *key == aim)
                };
                index.map(|index| ends.swap_remove(index).1)
            }
            None => None,
        };
        let line = line.unwrap_or_else(|| {
            let mut keys: Vec<String> = Vec::new();
            let mut lines: Vec<Line> = Vec::new();
            let mut owners: Vec<usize> = Vec::new();
            let each = self.config.lines.div_ceil(self.variants.len());
            for (owner, (params, _)) in self.variants.iter().enumerate() {
                let kept = if owner == 0 && self.variants.len() > 1 {
                    each + 1
                } else {
                    each
                };
                let (ends, _) = plan_ends(root, params, forbidden);
                for (key, line) in ends.into_iter().take(kept) {
                    if owner == 0 || !keys.contains(&key) {
                        keys.push(key);
                        lines.push(line);
                        owners.push(owner);
                    }
                }
            }
            let (index, line) = self.compare(root, lines, &owners);
            self.aim_variant = owners[index];
            self.aim = Some(if index == 0 {
                NORMAL.into()
            } else {
                keys[index].clone()
            });
            line
        });
        // Le coup atteint la frontière : le prochain segment cherchera de nouveau.
        if line.actions.len() <= 1 {
            self.aim = None;
        }
        line.choice
    }

    fn search(&mut self, root: &SimNode, forbidden: &[usize]) -> Line {
        if let Some(exploration) = self.config.tree {
            return self.tree_search(root, forbidden, exploration);
        }
        let (lines, _) = plan_lines(root, &self.params, forbidden);
        let owners = vec![0; lines.len()];
        self.compare(root, lines, &owners).1
    }

    /// Essaie `lines` sur les mêmes états tirés ; la première est celle de Normal.
    fn compare(&mut self, root: &SimNode, mut lines: Vec<Line>, owners: &[usize]) -> (usize, Line) {
        if lines.len() < 2 || self.config.rollouts == 0 {
            return (0, lines.swap_remove(0));
        }
        let start = Instant::now();
        let me = root.player();
        let mut alive: Vec<usize> = (0..lines.len()).collect();
        let mut values: Vec<Vec<f64>> = vec![Vec::new(); lines.len()];
        let rounds = (lines.len() as f64).log2().ceil().max(1.0) as usize;
        let mut done = 0;
        let mut seeds: Vec<u64> = Vec::new();
        for _ in 0..rounds {
            let each = (self.config.rollouts / rounds / alive.len()).max(1);
            let from = seeds.len();
            seeds.extend((0..each).map(|_| self.rng.random::<u64>()));
            let jobs: Vec<(usize, u64)> = seeds[from..]
                .iter()
                .flat_map(|&seed| alive.iter().map(move |&line| (line, seed)))
                .collect();
            done += jobs.len();
            let threads = self.config.threads.max(1);
            let run = |part: &[(usize, u64)]| -> Vec<(usize, f64)> {
                part.iter()
                    .map(|&(line, seed)| {
                        let state = root.determinize(seed);
                        (
                            line,
                            self.rollout(state, me, &lines[line].actions, seed, owners[line]),
                        )
                    })
                    .collect()
            };
            let results: Vec<(usize, f64)> = if threads == 1 {
                run(&jobs)
            } else {
                let size = jobs.len().div_ceil(threads);
                std::thread::scope(|scope| {
                    let handles: Vec<_> = jobs
                        .chunks(size)
                        .map(|part| scope.spawn(|| run(part)))
                        .collect();
                    handles
                        .into_iter()
                        .flat_map(|handle| handle.join().unwrap())
                        .collect()
                })
            };
            for (line, value) in results {
                values[line].push(value);
            }
            alive.sort_by(|&a, &b| mean(&values[b]).total_cmp(&mean(&values[a])));
            alive.truncate(alive.len().div_ceil(2));
            // La suite de Normal reste toujours en lice : c'est elle qu'il faut battre.
            if !alive.contains(&0) {
                alive.push(0);
            }
        }
        let chosen = alive
            .iter()
            .copied()
            .filter(|&line| line != 0)
            .max_by(|&a, &b| mean(&values[a]).total_cmp(&mean(&values[b])));
        let mut stats = self.stats.lock().unwrap();
        stats.searches += 1;
        stats.rollouts += done;
        stats.nanos += start.elapsed().as_nanos();
        let mut winner = 0;
        if let Some(line) = chosen {
            let gaps: Vec<f64> = values[line]
                .iter()
                .zip(&values[0])
                .map(|(a, b)| a - b)
                .collect();
            let gain = mean(&gaps);
            let spread = gaps.iter().map(|g| (g - gain).powi(2)).sum::<f64>()
                / (gaps.len().max(2) - 1) as f64;
            let error = (spread / gaps.len() as f64).sqrt();
            if gain > self.config.margin * error && gain > 1e-9 {
                winner = line;
                stats.overruled += 1;
                stats.gain += gain;
            }
        }
        (winner, lines.swap_remove(winner))
    }

    /// Joue `line` depuis l'état tiré, puis la politique, chacun avec sa vue ; la note de fin du
    /// tour du joueur au bout de l'horizon.
    fn rollout(
        &self,
        state: GameState,
        me: PlayerId,
        line: &[Action],
        seed: u64,
        owner: usize,
    ) -> f64 {
        self.rollout_with(state, me, line, seed, owner, &mut |_, _| {})
    }

    /// `rollout`, qui montre à `seen` la vue du joueur à la fin de chacun de ses tours.
    pub fn rollout_with(
        &self,
        mut state: GameState,
        me: PlayerId,
        line: &[Action],
        seed: u64,
        variant: usize,
        seen: &mut dyn FnMut(usize, &PlayerView),
    ) -> f64 {
        let mut rngs = GameRngs::new(seed);
        let mut queue: VecDeque<Action> = line.iter().cloned().collect();
        let mut owner = me;
        let mut ended = 0;
        for _ in 0..5_000 {
            let Some(decision) = pending_decision(&state) else {
                break;
            };
            let player = decision.player;
            if player != owner {
                queue.clear();
                owner = player;
            }
            let action = match queue.pop_front() {
                Some(action) => action,
                // Sans simulation : la note juste après la révélation.
                None if self.config.horizon == 0 => {
                    let here = view(&state, me);
                    return if ended > 0 {
                        turn_end_note(&here, &self.params)
                    } else {
                        note(&here, &self.params)
                    };
                }
                None => {
                    let policy = if player == me {
                        &self.variants[variant].1
                    } else {
                        &self.policy
                    };
                    let line = Self::policy_line(&state, policy);
                    let kept = if self.config.replan { 1 } else { line.len() };
                    queue.extend(line.into_iter().take(kept));
                    match queue.pop_front() {
                        Some(action) => action,
                        None => break,
                    }
                }
            };
            let closes = player == me && matches!(action, Action::EndTurn { .. });
            match simulate(&state, player, &action, &mut rngs) {
                Ok(next) => state = next,
                // Une suite qui dépendait du caché (ne devrait pas arriver) : on replanifie.
                Err(_) => {
                    queue.clear();
                    continue;
                }
            }
            if closes {
                ended += 1;
                seen(ended, &view(&state, me));
                if ended >= self.config.horizon.max(1) {
                    break;
                }
            }
        }
        turn_end_note(&view(&state, me), &self.params)
    }

    /// Étape B : un arbre des coups d'avant la première frontière. Ces états sont les mêmes dans tous
    /// les tirages, donc un nœud est un `SimNode` ; après la frontière, la politique joue seule.
    fn tree_search(&mut self, root: &SimNode, forbidden: &[usize], exploration: f64) -> Line {
        let (lines, _) = plan_lines(root, &self.params, forbidden);
        if lines.len() < 2 || self.config.rollouts == 0 {
            return lines.into_iter().next().unwrap();
        }
        let start = Instant::now();
        let normal = lines[0].actions[0].clone();
        let me = root.player();
        let mut nodes = vec![TreeNode::new(root.clone(), lines)];
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for _ in 0..self.config.rollouts {
            let seed = self.rng.random::<u64>();
            let mut path: Vec<(usize, usize)> = Vec::new();
            let mut actions: Vec<Action> = Vec::new();
            let mut here = 0;
            loop {
                let node = &nodes[here];
                let open = ((self.config.widen * ((node.visits + 1) as f64).sqrt()).ceil()
                    as usize)
                    .clamp(1, node.children.len());
                let span = (high - low).max(1e-9);
                let score = |child: &Child| {
                    if child.visits == 0 {
                        return f64::INFINITY;
                    }
                    let n = child.visits as f64;
                    (child.total / n - low) / span
                        + exploration * ((node.visits.max(1) as f64).ln() / n).sqrt()
                };
                let mut pick = 0;
                for index in 1..open {
                    if score(&node.children[index]) > score(&node.children[pick]) {
                        pick = index;
                    }
                }
                path.push((here, pick));
                let child = &node.children[pick];
                actions.push(child.line.actions[0].clone());
                if child.visits == 0 || child.closed {
                    // Coup neuf, ou frontière : sa suite prévue, puis la politique.
                    actions.extend(child.line.actions.iter().skip(1).cloned());
                    break;
                }
                if let Some(next) = child.node {
                    here = next;
                    continue;
                }
                let action = child.line.actions[0].clone();
                let next = match node.sim.play(&action) {
                    Ok(SimStep::Continue(next)) if next.deciding() => next,
                    _ => {
                        nodes[here].children[pick].closed = true;
                        break;
                    }
                };
                let legal = next.legal_actions();
                let lines = match rule(&next.view(), &legal, &self.policy) {
                    Ruling::Play(index) => vec![Line {
                        choice: index,
                        value: 0.0,
                        depth: 1,
                        actions: vec![legal[index].clone()],
                    }],
                    Ruling::Plan { forbidden } => plan_lines(&next, &self.policy, &forbidden).0,
                };
                nodes.push(TreeNode::new(next, lines));
                let index = nodes.len() - 1;
                nodes[here].children[pick].node = Some(index);
                here = index;
            }
            let value = self.rollout(root.determinize(seed), me, &actions, seed, 0);
            low = low.min(value);
            high = high.max(value);
            for (node, child) in path {
                nodes[node].visits += 1;
                nodes[node].children[child].visits += 1;
                nodes[node].children[child].total += value;
            }
        }
        // La suite la plus visitée, jusqu'à un nœud peu visité.
        let mut here = 0;
        let mut actions = Vec::new();
        let mut choice = None;
        loop {
            let node = &nodes[here];
            let Some(best) = node
                .children
                .iter()
                .filter(|child| child.visits > 0)
                .max_by_key(|child| child.visits)
            else {
                break;
            };
            if choice.is_some() && node.visits < 8 {
                break;
            }
            choice.get_or_insert(best.line.choice);
            actions.push(best.line.actions[0].clone());
            match best.node {
                Some(next) => here = next,
                None => break,
            }
        }
        let mut stats = self.stats.lock().unwrap();
        stats.searches += 1;
        stats.rollouts += self.config.rollouts;
        stats.nanos += start.elapsed().as_nanos();
        stats.overruled += usize::from(actions.first() != Some(&normal));
        Line {
            choice: choice.unwrap_or(0),
            value: 0.0,
            depth: 1,
            actions,
        }
    }

    fn policy_line(state: &GameState, policy: &AiParams) -> Vec<Action> {
        let Some(simulator) = Simulator::new(state) else {
            return Vec::new();
        };
        let root = simulator.root();
        let legal = root.legal_actions();
        match rule(&root.view(), &legal, policy) {
            Ruling::Play(index) => vec![legal[index].clone()],
            Ruling::Plan { forbidden } => {
                let (mut lines, _) = plan_lines(root, policy, &forbidden);
                lines.swap_remove(0).actions
            }
        }
    }
}

/// `aim` quand la suite de Normal a gagné.
const NORMAL: &str = "normal";

struct TreeNode {
    sim: SimNode,
    visits: usize,
    /// Un par choix regroupé, dans l'ordre de la note de Normal (ordre d'ouverture).
    children: Vec<Child>,
}

struct Child {
    line: Line,
    visits: usize,
    total: f64,
    node: Option<usize>,
    closed: bool,
}

impl TreeNode {
    fn new(sim: SimNode, lines: Vec<Line>) -> Self {
        Self {
            sim,
            visits: 0,
            children: lines
                .into_iter()
                .map(|line| Child {
                    line,
                    visits: 0,
                    total: 0.0,
                    node: None,
                    closed: false,
                })
                .collect(),
        }
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return f64::NEG_INFINITY;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

impl Player for SearchPlayer {
    fn request(&mut self, _view: &PlayerView, _legal: &[Action]) {
        self.choice = Some(0);
    }

    fn poll(&mut self) -> Option<usize> {
        self.choice.take()
    }

    fn simulates(&self) -> bool {
        true
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal: &[Action],
        simulator: Simulator,
    ) {
        if let Some(action) = self.follow.pop_front()
            && let Some(index) = legal.iter().position(|known| *known == action)
        {
            self.choice = Some(index);
            return;
        }
        self.follow.clear();
        self.choice = Some(match rule(view, legal, &self.params) {
            Ruling::Play(index) => index,
            Ruling::Plan { forbidden } if self.config.segments => {
                self.segment(simulator.root(), &forbidden)
            }
            Ruling::Plan { forbidden } => {
                let line = self.search(simulator.root(), &forbidden);
                if self.config.follow {
                    self.follow = line.actions.into_iter().skip(1).collect();
                }
                line.choice
            }
        });
    }
}
