//! `decide` : assaut coopératif de cité (spec #197).

use super::*;

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn cooperative_actions(
    _state: &GameState,
    _player: PlayerId,
    _action: &Action,
    _rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    Err(ActionError::NotLegal)
}
