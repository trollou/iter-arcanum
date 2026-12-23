//! Décision des effets contre les autres joueurs (spec #206).

use super::*;

/// Les événements d'une action de ce thème, déjà validée par `decide`.
pub(super) fn rival_actions(
    _state: &GameState,
    _player: PlayerId,
    _action: &Action,
) -> Result<Vec<Event>, ActionError> {
    Err(ActionError::NotLegal)
}
