//! `apply` : assaut coopératif de cité (spec #197).

use super::*;
use crate::CooperativeAssault;

/// `apply_event` pour les événements de ce thème.
pub(super) fn cooperative_event(state: &mut GameState, event: &Event) {
    if let Event::CooperativeAssaultProposed {
        initiator,
        city,
        shares,
    } = event
    {
        state.cooperative_refusal = None;
        state.cooperative_assault = Some(CooperativeAssault::proposed(*initiator, *city, shares));
    }
}
