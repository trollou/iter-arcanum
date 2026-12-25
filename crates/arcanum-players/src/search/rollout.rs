//! Spec #303 : une simulation, et leur répartition entre les fils d'une recherche.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use arcanum_core::{
    Action, GameRngs, GameState, Interrupt, PlayerId, Simulator, pending_decision, simulate, view,
};

use crate::heuristic::{AiParams, Ruling, plan_moves, rule, turn_end_note};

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
    /// Le juge : les poids de Normal, quelle que soit la stratégie.
    pub judge: &'a AiParams,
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
        for _ in 0..MAX_STEPS {
            if self.interrupt.raised() {
                break;
            }
            let Some(decision) = pending_decision(&state) else {
                break;
            };
            let player = decision.player;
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
            match simulate(&state, player, &action, &mut rngs) {
                Ok(next) => state = next,
                // L2 : ce que la suite supposait n'est pas vrai de ce tirage, un plan neuf la remplace.
                Err(_) => {
                    queue.clear();
                    continue;
                }
            }
            if player == self.me && matches!(action, Action::EndTurn { .. }) {
                turns += 1;
                if turns >= self.horizon {
                    break;
                }
            }
        }
        turn_end_note(&view(&state, self.me), self.judge)
    }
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
