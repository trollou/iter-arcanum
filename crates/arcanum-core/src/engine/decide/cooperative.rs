//! `decide` : assaut coopératif de cité (spec #197).

use super::*;

/// Les événements d'une action de ce thème, déjà validée.
pub(super) fn cooperative_actions(
    _state: &GameState,
    player: PlayerId,
    action: &Action,
    _rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    match action {
        // MKUE p. 13, 3 : la proposition, publique ; la décision passe au premier invité.
        Action::ProposeCooperativeAssault { city, shares } => {
            Ok(vec![Event::CooperativeAssaultProposed {
                initiator: player,
                city: *city,
                shares: shares.clone(),
            }])
        }
        _ => Err(ActionError::NotLegal),
    }
}
