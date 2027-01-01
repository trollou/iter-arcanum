//! Spec #303 : le joueur des niveaux Difficile et Expert, une recherche entre stratégies. Au premier
//! coup d'un segment de tour (entre deux points de non-retour), les meilleures suites de Normal et de
//! ses variantes sont jouées sur les mêmes états tirés (spec #302), puis poursuivies par le planificateur
//! pour tous les joueurs ; la meilleure moyenne gagne. Il ne lit que sa vue, le simulateur scellé et ces
//! états tirés (ADR 0011).

mod campaign;
mod judge;
mod params;
mod rollout;

pub use campaign::{Campaign, Phase};
pub use judge::{Judge, JudgeError, Target};
pub use params::{Judges, SearchParams, SearchParamsError, Strategy};
pub use rollout::policy_moves;

use std::collections::VecDeque;

use arcanum_core::{
    Action, Interrupt, Player, PlayerView, ScenarioId, SimNode, SimStep, Simulator,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::heuristic::{AiParams, End, Line, Ruling, plan_lines, plan_until, rule_from};
use rollout::{Rollout, spread};

/// Ce que la recherche a fait depuis le début : pour les tests et les mesures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchStats {
    pub searches: usize,
    /// Les recherches qui ont préféré une autre suite que celle de Normal.
    pub overruled: usize,
    pub rollouts: usize,
}

/// Les fils d'une recherche à l'écran : la moitié des cœurs, un au moins et quatre au plus (D5).
pub fn search_threads(cores: usize) -> usize {
    (cores / 2).clamp(1, 4)
}

/// La suite retenue, d'après les notes de chacune sur les mêmes tirages ; la première est celle de Normal.
/// Une suite jouée moins longtemps que les autres (écartée en route) ne gagne pas.
pub fn preferred(values: &[Vec<f64>], margin: f64) -> usize {
    let Some(normal) = values.first().filter(|normal| !normal.is_empty()) else {
        return 0;
    };
    // Un seul tirage ne mesure pas l'erreur : aucun gain n'y est clair (C13).
    if margin > 0.0 && normal.len() < 2 {
        return 0;
    }
    let count = normal.len() as f64;
    let mut best = (0, 0.0);
    for (index, line) in values.iter().enumerate().skip(1) {
        if line.len() < normal.len() {
            continue;
        }
        let gaps: Vec<f64> = line.iter().zip(normal).map(|(a, b)| a - b).collect();
        let gain = mean(&gaps);
        let spread = gaps.iter().map(|gap| (gap - gain).powi(2)).sum::<f64>();
        // L'erreur type de la moyenne.
        let error = (spread / (count - 1.0).max(1.0) / count).sqrt();
        if gain > (margin * error).max(TIE) && gain > best.1 {
            best = (index, gain);
        }
    }
    best.0
}

/// En deçà, deux notes sont égales : l'écart ne vient que des arrondis.
const TIE: f64 = 1e-9;

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

/// Une stratégie prête : ses poids, ceux de son joueur simulé, et les destinations qu'elle propose.
struct Prepared {
    params: AiParams,
    policy: AiParams,
    destinations: usize,
}

/// Les stratégies d'une recherche, à partir des poids `base` : ceux-ci d'abord, puis leurs variantes.
fn strategies(base: &AiParams, search: &SearchParams) -> Vec<Prepared> {
    let prepared = |weights: AiParams, destinations| Prepared {
        policy: AiParams {
            planner: search.policy.clone(),
            ..weights.clone()
        },
        params: weights,
        destinations,
    };
    let variants = search
        .strategies
        .iter()
        .map(|strategy| prepared(strategy.applied_to(base), strategy.destinations));
    std::iter::once(prepared(base.clone(), search.destinations))
        .chain(variants)
        .collect()
}

/// Le segment de tour que la recherche a réglé : `aim` à atteindre, ou `None` pour suivre Normal.
struct Segment {
    aim: Option<Aim>,
    /// La décision où mène le dernier coup joué ; toute autre (retour en arrière) ferme le segment.
    expected: SimNode,
}

/// Une destination choisie contre l'avis de Normal.
#[derive(Clone)]
struct Aim {
    strategy: usize,
    end: End,
    /// Les coups qu'il reste à jouer, si aucun plan plus récent n'y mène.
    rest: VecDeque<Action>,
}

/// Une suite à comparer, et la stratégie qui la propose.
struct Contender {
    strategy: usize,
    line: Line,
}

pub struct SearchPlayer {
    params: SearchParams,
    /// Les poids de Normal, et ceux de la campagne si le joueur la suit (spec #358).
    normal: AiParams,
    campaign: Option<Campaign>,
    /// Spec #426 : les juges entraînés, sans adversaire et contre des adversaires.
    solo_judge: Option<Judge>,
    duel_judge: Option<Judge>,
    /// Les poids en cours d'abord, puis les stratégies des paramètres.
    strategies: Vec<Prepared>,
    threads: usize,
    rng: ChaCha8Rng,
    choice: Option<usize>,
    segment: Option<Segment>,
    /// Le tour en cours et les simulations qu'il a coûtées (D2).
    spent: (u32, usize),
    stats: SearchStats,
}

impl SearchPlayer {
    /// `normal` : les poids, et le juge des simulations ; `threads` : les fils d'une recherche, qui ne
    /// changent pas son choix (C4).
    pub fn new(seed: u64, normal: AiParams, params: SearchParams, threads: usize) -> Self {
        Self {
            strategies: strategies(&normal, &params),
            solo_judge: params.judges.solo.then(Judge::solo),
            duel_judge: params.judges.duel.then(Judge::duel),
            params,
            normal,
            campaign: None,
            threads: threads.max(1),
            rng: ChaCha8Rng::seed_from_u64(seed),
            choice: None,
            segment: None,
            spent: (0, 0),
            stats: SearchStats::default(),
        }
    }

    /// Spec #358 : le même joueur, dont les poids suivent la campagne.
    pub fn with_campaign(self, campaign: Campaign) -> Self {
        Self {
            campaign: Some(campaign),
            ..self
        }
    }

    /// Spec #426 : le même joueur, avec `judge` là où sert un juge qui prédit la même chose (l'entraînement).
    pub fn with_judge(mut self, judge: Judge) -> Self {
        match judge.predicts() {
            Target::Score => self.solo_judge = Some(judge),
            Target::Margin => self.duel_judge = Some(judge),
        }
        self
    }

    /// Le juge entraîné qui note les simulations de cette partie ; `None` : la note des poids en cours.
    pub fn judge(&self, view: &PlayerView) -> Option<&Judge> {
        // Spec #439 (C24) : sans points, l'écart de score que prédit le juge de duel ne dit rien.
        if view
            .scenario
            .is_some_and(|scenario| scenario.portal_closes())
        {
            return None;
        }
        if Phase::of(view) == Phase::Duel {
            return self.duel_judge.as_ref();
        }
        // Pas de juge en équipe, où il coûterait des cités (D1), ni au bac à sable (L3).
        view.scenario
            .filter(|scenario| scenario.id() == ScenarioId::SoloConquest)
            .and(self.solo_judge.as_ref())
    }

    /// Les poids en cours, ceux de Normal ou de la campagne : la première stratégie, et la note des simulations sans
    /// juge entraîné.
    pub fn weights(&self) -> &AiParams {
        &self.strategies[0].params
    }

    /// Prend les poids de la manche de `view`. Une recherche n'en change pas en route : la manche ne
    /// tourne qu'à une frontière, qui ferme le segment (spec #358, L1).
    pub(crate) fn follow_campaign(&mut self, view: &PlayerView) {
        if let Some(campaign) = &self.campaign {
            let weights = match Phase::of(view) {
                // Validés à la lecture (C12) ; sinon ceux de Normal.
                Phase::Duel => self.normal.with_weights(&self.params.duel),
                phase => Ok(campaign.weights(&self.normal, phase)),
            };
            let weights = weights.unwrap_or_else(|_| self.normal.clone());
            self.strategies = strategies(&weights, &self.params);
        }
    }

    pub fn stats(&self) -> SearchStats {
        self.stats
    }

    /// Le choix d'une décision que les règles laissent ouverte.
    fn planned(
        &mut self,
        root: &SimNode,
        turn: u32,
        forbidden: &[usize],
        stop: &Interrupt,
    ) -> usize {
        if self.segment.is_none() {
            self.open_segment(root, turn, forbidden, stop);
        }
        let aimed = match &mut self.segment {
            Some(Segment { aim: Some(aim), .. }) => {
                let params = &self.strategies[aim.strategy].params;
                aim.next(root, params, forbidden, stop)
            }
            _ => None,
        };
        aimed.unwrap_or_else(|| {
            // Destination perdue, ou celle de Normal, qui revoit la sienne à chaque coup.
            if let Some(segment) = &mut self.segment {
                segment.aim = None;
            }
            // Sans bruit, le générateur ne sert pas.
            let mut rng = ChaCha8Rng::seed_from_u64(0);
            plan_until(root, self.weights(), &mut rng, forbidden, stop).choice
        })
    }

    /// Compare les suites du segment qui commence. Sans choix ou sans budget, il ne s'ouvre pas : le
    /// joueur suit Normal, et la prochaine décision pourra chercher.
    fn open_segment(&mut self, root: &SimNode, turn: u32, forbidden: &[usize], stop: &Interrupt) {
        if self.spent.0 != turn {
            self.spent = (turn, 0);
        }
        let left = self.params.rollouts_per_turn.saturating_sub(self.spent.1);
        let budget = self.params.rollouts.min(left);
        // De quoi essayer la suite de Normal et une autre, au moins.
        if budget < 2 {
            return;
        }
        let mut contenders = self.contenders(root, forbidden, stop);
        if contenders.len() < 2 {
            return;
        }
        contenders.truncate(budget);
        let values = self.compare(root, &contenders, budget, stop);
        let done: usize = values.iter().map(Vec::len).sum();
        let winner = preferred(&values, self.params.margin);
        self.spent.1 += done;
        self.stats.searches += 1;
        self.stats.rollouts += done;
        self.stats.overruled += usize::from(winner != 0);
        let aim = (winner != 0).then(|| {
            let Contender { strategy, line } = contenders.swap_remove(winner);
            Aim {
                strategy,
                end: line.end,
                rest: line.actions.into(),
            }
        });
        self.segment = Some(Segment {
            aim,
            expected: root.clone(),
        });
    }

    /// Les meilleures destinations de chaque stratégie, celle de Normal en tête, sans doublon.
    fn contenders(&self, root: &SimNode, forbidden: &[usize], stop: &Interrupt) -> Vec<Contender> {
        let lines = spread(self.threads, &self.strategies, |strategy| {
            let mut lines = plan_lines(root, &strategy.params, forbidden, stop);
            lines.truncate(strategy.destinations);
            lines
        });
        let mut contenders: Vec<Contender> = Vec::new();
        for (strategy, lines) in lines.into_iter().enumerate() {
            for line in lines {
                if !contenders.iter().any(|known| known.line.end == line.end) {
                    contenders.push(Contender { strategy, line });
                }
            }
        }
        contenders
    }

    /// Joue les suites sur les mêmes états tirés, au plus `budget` simulations ; à chaque passe, la
    /// moitié la moins bonne est écartée, jamais celle de Normal, qu'il faut battre.
    fn compare(
        &mut self,
        root: &SimNode,
        contenders: &[Contender],
        budget: usize,
        stop: &Interrupt,
    ) -> Vec<Vec<f64>> {
        let mut values: Vec<Vec<f64>> = vec![Vec::new(); contenders.len()];
        let mut alive: Vec<usize> = (0..contenders.len()).collect();
        let rounds = contenders.len().next_power_of_two().trailing_zeros().max(1) as usize;
        let view = root.view();
        let mut done = 0;
        for _ in 0..rounds {
            let draws = (budget / rounds / alive.len()).max(1);
            if done + draws * alive.len() > budget {
                break;
            }
            let seeds: Vec<u64> = (0..draws).map(|_| self.rng.random()).collect();
            let jobs: Vec<(usize, u64)> = seeds
                .iter()
                .flat_map(|&seed| alive.iter().map(move |&index| (index, seed)))
                .collect();
            let rollout = Rollout {
                me: root.player(),
                note: self.weights(),
                judge: self.judge(&view),
                others: &self.strategies[0].policy,
                horizon: self.params.horizon,
                interrupt: stop,
            };
            let results = spread(self.threads, &jobs, |&(index, seed)| {
                // Interrompue, la recherche ne rend plus rien d'utile (C8).
                if stop.raised() {
                    return 0.0;
                }
                let Contender { strategy, line } = &contenders[index];
                let mine = &self.strategies[*strategy].policy;
                rollout.value(root.determinize(seed), &line.actions, mine, seed)
            });
            done += jobs.len();
            for ((index, _), value) in jobs.into_iter().zip(results) {
                values[index].push(value);
            }
            alive.sort_by(|&a, &b| mean(&values[b]).total_cmp(&mean(&values[a])));
            alive.truncate(alive.len().div_ceil(2));
            if !alive.contains(&0) {
                alive.push(0);
            }
        }
        values
    }

    /// Le segment après `action` : il continue jusqu'au prochain point de non-retour.
    fn follow(&mut self, root: &SimNode, action: &Action) {
        if let Some(mut segment) = self.segment.take()
            && let Ok(SimStep::Continue(next)) = root.play(action)
            && next.deciding()
        {
            if let Some(aim) = &mut segment.aim {
                if aim.rest.pop_front().as_ref() != Some(action) {
                    aim.rest.clear();
                } else if aim.rest.is_empty() {
                    // Arrivé avant la frontière : Normal reprend la main.
                    segment.aim = None;
                }
            }
            segment.expected = next;
            self.segment = Some(segment);
        }
    }
}

impl Aim {
    /// Le prochain coup vers la destination : celui d'un plan neuf, qui profite du budget de chaque
    /// décision, sinon celui de la suite retenue. `None` si plus rien n'y mène.
    fn next(
        &mut self,
        root: &SimNode,
        params: &AiParams,
        forbidden: &[usize],
        stop: &Interrupt,
    ) -> Option<usize> {
        let legal = root.legal_actions();
        let place = |action: Option<&Action>| {
            legal
                .iter()
                .position(|known| Some(known) == action)
                .filter(|index| !forbidden.contains(index))
        };
        let fresh = plan_lines(root, params, forbidden, stop)
            .into_iter()
            .find(|line| line.end == self.end);
        if let Some(line) = fresh
            && let Some(index) = place(line.actions.first())
        {
            self.rest = line.actions.into();
            return Some(index);
        }
        place(self.rest.front())
    }
}

impl Player for SearchPlayer {
    /// Sans simulateur (jamais dans une partie) : la première action.
    fn request(&mut self, _view: &PlayerView, _legal_actions: &[Action]) {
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
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        let root = simulator.root();
        self.segment
            .take_if(|segment| !segment.expected.same_state(root));
        self.follow_campaign(view);
        let choice = match rule_from(root, view, legal_actions, self.weights()) {
            Ruling::Play(index) => index,
            Ruling::Plan { forbidden } => {
                self.planned(root, view.turn, &forbidden, simulator.interrupt())
            }
        };
        match legal_actions.get(choice) {
            // Une réflexion interrompue n'a rien décidé.
            Some(action) if !simulator.interrupt().raised() => self.follow(root, action),
            _ => self.segment = None,
        }
        self.choice = Some(choice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card_to_play(state: &GameState) -> Option<Action> {
        let player = pending_decision(state)?.player;
        legal_actions(state, player)
            .into_iter()
            .find(|action| matches!(action, Action::PlayCard { .. }))
    }

    /// Une partie en solitaire de `scenario`, à la première décision où jouer une carte.
    fn ready_to_play(scenario: Scenario) -> GameState {
        first_card(&GameConfig::solo(3, scenario, Hero::Tovak))
    }

    /// La partie de `config` à la première décision où jouer une carte.
    fn first_card(config: &GameConfig) -> GameState {
        let mut rngs = config.rngs();
        let mut state = new_game(config, &mut rngs)
            .iter()
            .fold(GameState::default(), apply);
        while card_to_play(&state).is_none() {
            let player = pending_decision(&state).expect("la partie continue").player;
            let first = legal_actions(&state, player).remove(0);
            state = simulate(&state, player, &first, &mut rngs).expect("légale");
        }
        state
    }

    // Spec #358, Modèle, « Où » — Au siège, tout part des poids de campagne : les stratégies, leurs joueurs
    // simulés et le juge. Comme un joueur dont ce seraient les poids de Normal.
    #[test]
    fn whole_search_uses_campaign_weights() {
        // Seul dans un scénario d'équipe : la phase ne regarde que le scénario (D4).
        let state = ready_to_play(Scenario::blitz_cooperation());
        let simulator = Simulator::new(&state).expect("une décision");
        let root = simulator.root();
        let mut view = root.view();
        view.round = 3;
        let mut normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        normal.planner.beam_width = 2;
        normal.planner.max_nodes = 40;
        let mut params = SearchParams::embedded(AiLevel::Hard).expect("paramètres de Difficile");
        params.horizon = 1;
        let siege = Campaign::embedded().weights(&normal, Phase::Siege);
        let mut campaign =
            SearchPlayer::new(1, normal, params.clone(), 1).with_campaign(Campaign::embedded());
        campaign.follow_campaign(&view);
        let variants = params.strategies.iter();
        let expected: Vec<AiParams> = std::iter::once(siege.clone())
            .chain(variants.map(|strategy| strategy.applied_to(&siege)))
            .collect();
        let used = |weights: fn(&Prepared) -> &AiParams| {
            let strategies = campaign.strategies.iter().map(weights);
            strategies.cloned().collect::<Vec<AiParams>>()
        };
        assert_eq!(used(|strategy| &strategy.params), expected);
        let policies: Vec<AiParams> = expected
            .into_iter()
            .map(|weights| AiParams {
                planner: params.policy.clone(),
                ..weights
            })
            .collect();
        assert_eq!(used(|strategy| &strategy.policy), policies);
        // Le juge.
        let mut plain = SearchPlayer::new(1, siege, params, 1);
        let stop = Interrupt::default();
        let contenders = plain.contenders(root, &[], &stop);
        assert!(contenders.len() >= 2);
        let expected = plain.compare(root, &contenders, 8, &stop);
        assert_eq!(campaign.compare(root, &contenders, 8, &stop), expected);
    }
    use arcanum_core::{
        AiLevel, GameConfig, GameState, Hero, Scenario, apply, legal_actions, new_game,
        pending_decision, simulate,
    };

    // Spec #426, C6 — Le juge ne change ni les suites comparées ni les joueurs simulés, seulement leur note.
    #[test]
    fn judge_does_not_change_the_contenders() {
        let duel = GameConfig {
            heroes: vec![Hero::Arythea, Hero::Tovak],
            player_names: vec!["A".to_string(); 2],
            ..GameConfig::solo(3, Scenario::blitz_conquest(), Hero::Arythea)
        };
        let solo = GameConfig::solo(3, Scenario::solo_conquest(), Hero::Tovak);
        for config in [solo, duel] {
            let state = first_card(&config);
            let simulator = Simulator::new(&state).expect("une décision");
            let root = simulator.root();
            let mut normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
            normal.planner.beam_width = 2;
            normal.planner.max_nodes = 40;
            let stop = Interrupt::default();
            let search = |judges: Judges| {
                let mut params =
                    SearchParams::embedded(AiLevel::Expert).expect("paramètres d'Expert");
                params.horizon = 1;
                params.policy.max_nodes = 20;
                params.judges = judges;
                let mut player = SearchPlayer::new(1, normal.clone(), params, 1)
                    .with_campaign(Campaign::embedded());
                player.follow_campaign(&root.view());
                let contenders = player.contenders(root, &[], &stop);
                let values = player.compare(root, &contenders, 8, &stop);
                let ends: Vec<_> = contenders
                    .into_iter()
                    .map(|contender| (contender.strategy, contender.line.end))
                    .collect();
                let policies: Vec<AiParams> =
                    player.strategies.into_iter().map(|s| s.policy).collect();
                (ends, policies, values)
            };
            let (ends, policies, notes) = search(Judges::default());
            let judged = search(Judges {
                solo: true,
                duel: true,
            });
            assert!(ends.len() >= 2);
            assert_eq!((judged.0, judged.1), (ends, policies));
            assert_ne!(judged.2, notes, "le juge note les simulations");
        }
    }

    // Spec #303, C14 — La destination visée atteinte avant la frontière (budget du planificateur épuisé),
    // Normal reprend la main au lieu de la viser encore.
    #[test]
    fn reached_destination_hands_back_to_normal() {
        let state = ready_to_play(Scenario::first_reconnaissance());
        let action = card_to_play(&state).expect("une carte à jouer");
        let simulator = Simulator::new(&state).expect("une décision");
        let root = simulator.root();
        let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        let params = SearchParams::embedded(AiLevel::Hard).expect("paramètres de Difficile");
        let end = plan_lines(root, &normal, &[], &Interrupt::default())
            .remove(0)
            .end;
        let mut player = SearchPlayer::new(1, normal, params, 1);
        let mut aim_after = |rest: &[&Action]| {
            player.segment = Some(Segment {
                aim: Some(Aim {
                    strategy: 1,
                    end: end.clone(),
                    rest: rest.iter().map(|&action| action.clone()).collect(),
                }),
                expected: root.clone(),
            });
            player.follow(root, &action);
            let segment = player.segment.as_ref().expect("le segment continue");
            segment.aim.is_some()
        };
        assert!(aim_after(&[&action, &action]), "il reste un coup");
        assert!(!aim_after(&[&action]), "arrivé");
    }
}
