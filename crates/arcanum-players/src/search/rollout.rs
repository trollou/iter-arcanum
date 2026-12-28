//! Spec #303 : une simulation, et leur répartition entre les fils d'une recherche.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use arcanum_core::{
    Action, GameRngs, GameState, Interrupt, PlayerId, Simulator, pending_decision, simulate, view,
};

use crate::heuristic::{AiParams, Ruling, plan_moves, rule, turn_end_note};
use crate::random::ends_turn;

/// Plafond de coups d'une simulation, contre une boucle sans fin.
const MAX_STEPS: usize = 5_000;

/// Les coups du joueur dont `state` attend la décision, d'après sa seule vue (C16) : ceux de ses règles,
/// sinon la suite de son planificateur. Vides sans décision.
pub fn policy_moves(state: &GameState, params: &AiParams, interrupt: &Interrupt) -> Vec<Action> {
    let Some(simulator) = Simulator::new(state) else {
        return Vec::new();
    };
    let root = simulator.root();
    let legal = root.legal_actions();
    match rule(&root.view(), &legal, params) {
        Ruling::Play(index) => vec![legal[index].clone()],
        Ruling::Plan { forbidden } => plan_moves(root, params, &forbidden, interrupt),
    }
}

/// Ce que toutes les simulations d'une recherche partagent.
pub(super) struct Rollout<'a> {
    pub me: PlayerId,
    /// Le juge : les poids en cours (Normal ou campagne), quelle que soit la stratégie.
    pub judge: &'a AiParams,
    pub learned: Option<&'a crate::heuristic::judge::Model>,
    /// Les joueurs simulés autres que `me`.
    pub others: &'a AiParams,
    pub horizon: u32,
    pub interrupt: &'a Interrupt,
}

impl Rollout<'_> {
    /// Joue `line` depuis l'état tiré `state`, puis `mine` pour le joueur et `others` pour les autres,
    /// chacun avec sa vue, jusqu'à la fin de l'horizon : la note de fin du tour du joueur.
    pub fn value(&self, mut state: GameState, line: &[Action], mine: &AiParams, seed: u64) -> f64 {
        let mut rngs = GameRngs::new(seed);
        let mut queue: VecDeque<Action> = line.iter().cloned().collect();
        let mut owner = self.me;
        let mut turns = 0;
        let mut stop_at = None;
        for _ in 0..MAX_STEPS {
            if self.interrupt.raised() {
                break;
            }
            let Some(decision) = pending_decision(&state) else {
                break;
            };
            let player = decision.player;
            // Juge entraîné : les récompenses de fin de tour choisies, jusqu'au prochain joueur ou tour.
            if let Some(ended) = stop_at
                && (state.round(), state.turn(), player) != ended
            {
                break;
            }
            if player != owner {
                queue.clear();
                owner = player;
            }
            if queue.is_empty() {
                let policy = if player == self.me { mine } else { self.others };
                queue.extend(policy_moves(&state, policy, self.interrupt));
            }
            let Some(action) = queue.pop_front() else {
                break;
            };
            let before = (state.round(), state.turn(), player);
            match simulate(&state, player, &action, &mut rngs) {
                Ok(next) => state = next,
                // L2 : ce que la suite supposait n'est pas vrai de ce tirage, un plan neuf la remplace.
                Err(_) => {
                    queue.clear();
                    continue;
                }
            }
            if player == self.me && ends_turn(&action) {
                turns += 1;
                if turns >= self.horizon && self.learned.is_some() {
                    stop_at = Some(before);
                } else if turns >= self.horizon {
                    break;
                }
            }
        }
        if let Some(model) = self.learned {
            return learned_value(model, &state, self.me);
        }
        turn_end_note(&view(&state, self.me), self.judge)
    }
}

/// Essai (#426) : le score final réel d'une partie finie, sinon celui que prédit le modèle.
fn learned_value(model: &crate::heuristic::judge::Model, state: &GameState, me: PlayerId) -> f64 {
    let seen = view(state, me);
    if seen.game_end.is_none() {
        return model.predict(&seen);
    }
    let standings = arcanum_core::final_standings(state);
    if let Some(team) = &standings.team {
        return team.total as f64;
    }
    let total = |p: &arcanum_core::PlayerStanding| p.total as f64;
    if model.margin {
        let (mine, others): (Vec<_>, Vec<_>) =
            standings.players.iter().partition(|p| p.player == me);
        return mine.into_iter().map(total).sum::<f64>()
            - others.into_iter().map(total).fold(0.0, f64::max);
    }
    seen.provisional_score.total() as f64
}

/// `work` sur chaque élément, réparti entre `threads` fils ; les résultats dans l'ordre des éléments.
pub(super) fn spread<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if threads <= 1 || items.len() <= 1 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = work(item);
                    if let Ok(mut done) = done.lock() {
                        done.push((index, result));
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_default();
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{AiLevel, GameConfig, Hero, Scenario, apply, legal_actions, new_game};

    fn params() -> AiParams {
        let mut params = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        params.planner.beam_width = 1;
        params.planner.combat_beam_width = 2;
        params.planner.max_nodes = 20;
        params
    }

    /// Une partie en solitaire, jouée en finissant ses tours, à la première décision où `ready`.
    fn state_where(ready: impl Fn(&[Action]) -> bool) -> GameState {
        let config = GameConfig::solo(3, Scenario::first_reconnaissance(), Hero::Tovak);
        let mut rngs = config.rngs();
        let mut state = new_game(&config, &mut rngs)
            .iter()
            .fold(GameState::default(), apply);
        loop {
            let player = pending_decision(&state).expect("la partie continue").player;
            let legal = legal_actions(&state, player);
            if ready(&legal) {
                return state;
            }
            // La dernière fin de tour défausse le plus.
            let ending = |action: &&Action| matches!(action, Action::EndTurn { .. });
            let action = legal.iter().rfind(ending).unwrap_or(&legal[0]);
            state = simulate(&state, player, action, &mut rngs).expect("légale");
        }
    }

    fn value(state: &GameState, line: &[Action]) -> f64 {
        let params = params();
        let rollout = Rollout {
            me: PlayerId::SOLO,
            judge: &params,
            learned: None,
            others: &params,
            horizon: 1,
            interrupt: &Interrupt::default(),
        };
        rollout.value(state.clone(), line, &params, 7)
    }

    // Spec #303 — MKUE p. 6, 3 : l'annonce de la fin de la manche tient lieu de tour ; l'horizon la compte.
    #[test]
    fn announcing_the_round_end_is_a_turn() {
        let announce = Action::AnnounceEndOfRound;
        let state = state_where(|legal| legal.contains(&announce));
        let mut rngs = GameRngs::new(7);
        let after = simulate(&state, PlayerId::SOLO, &announce, &mut rngs).expect("légale");
        let expected = turn_end_note(&view(&after, PlayerId::SOLO), &params());
        assert_eq!(value(&state, &[announce]), expected);
    }

    // Spec #303, L2 — Un coup devenu illégal dans l'état tiré : un plan neuf depuis cet état.
    #[test]
    fn illegal_move_is_replaced_by_a_fresh_plan() {
        let playing = |legal: &[Action]| {
            legal
                .iter()
                .any(|action| matches!(action, Action::PlayCard { .. }))
        };
        let state = state_where(playing);
        let illegal = Action::AnnounceEndOfRound;
        assert!(!legal_actions(&state, PlayerId::SOLO).contains(&illegal));
        let planned = value(&state, &[]);
        let untouched = turn_end_note(&view(&state, PlayerId::SOLO), &params());
        assert_ne!(planned, untouched, "le tour a été joué");
        assert_eq!(value(&state, &[illegal]), planned);
    }
}
