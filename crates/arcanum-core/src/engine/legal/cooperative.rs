//! Actions légales de l'assaut coopératif de cité (spec #197, MKUE p. 13).

use super::*;
use crate::CooperativeAssaultOffer;

/// Spec #197 (C2) : ce que `player` peut proposer, pour sa vue.
pub(crate) fn cooperative_assault_offer(
    _state: &GameState,
    _player: PlayerId,
) -> Option<CooperativeAssaultOffer> {
    None
}

/// Spec #197 (C1) : les propositions légales de `player`.
pub(super) fn proposal_actions(_state: &GameState, _player: PlayerId) -> Vec<Action> {
    Vec::new()
}
