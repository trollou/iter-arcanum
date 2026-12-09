//! `apply` : combat entre joueurs (spec #194).

use super::*;

/// `apply_event` pour les événements de ce thème.
pub(super) fn duel_event(state: &mut GameState, event: &Event) {
    if let Event::DuelStarted {
        aggressor,
        defender,
        hex,
        from,
    } = *event
    {
        state.duel = Some(crate::Duel::new(aggressor, defender, hex, from));
        if let Some(p) = state.player_mut(aggressor) {
            // MKUE p. 7, 8.c : attaquer est l'action du tour et finit le déplacement.
            p.movement_ended = true;
            p.move_points = 0;
            p.influence_points = 0;
            p.moved_or_fought = true;
        }
    }
}
