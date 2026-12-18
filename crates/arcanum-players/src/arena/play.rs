//! Spec #299 : jouer les parties d'une série, les contrôler et écrire leurs traces.

use arcanum_core::{Action, GameConfig, GameState};

use super::{ArenaConfig, ArenaReport, GameOutcome};

/// Joue la série et rend son rapport ; les traces sont écrites au fil des parties.
pub fn run(config: &ArenaConfig) -> ArenaReport {
    let _ = config;
    todo!()
}

/// `NoLegalAction` si une décision attend un joueur qui n'a aucune action légale (C9).
pub fn check_legal_actions(legal: &[Action]) -> Option<GameOutcome> {
    let _ = legal;
    todo!()
}

/// `ReplayMismatch` si l'état rejoué depuis le journal diffère de celui de la partie (C9, C11).
pub fn check_replay(replayed: &GameState, played: &GameState) -> Option<GameOutcome> {
    let _ = (replayed, played);
    todo!()
}

/// La configuration de la partie k : graine `seed + k`, sièges graines par `ai_seed`, héros fixés
/// ou tirés par la graine de partie (D3).
pub fn game_config(config: &ArenaConfig, game: u64) -> GameConfig {
    let _ = (config, game);
    todo!()
}
