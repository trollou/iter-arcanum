//! `decide` : combat entre joueurs (spec #194).

use super::*;

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn duel_actions(
    _state: &GameState,
    _player: PlayerId,
    _action: &Action,
    _rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    Ok(Vec::new())
}
