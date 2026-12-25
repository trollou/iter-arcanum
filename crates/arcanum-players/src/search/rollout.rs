use arcanum_core::{Action, GameState, Interrupt};

use crate::heuristic::AiParams;

/// Les coups du joueur dont `state` attend la décision, d'après sa seule vue (C16).
pub fn policy_moves(state: &GameState, params: &AiParams, interrupt: &Interrupt) -> Vec<Action> {
    let _ = (state, params, interrupt);
    todo!()
}
