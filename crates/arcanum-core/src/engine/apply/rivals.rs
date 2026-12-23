//! `apply` : les effets contre les autres joueurs (spec #206).

use super::*;

/// `apply_event` pour les événements de ce thème ; les autres ne changent rien ici.
pub(super) fn rival_event(_state: &mut GameState, _event: &Event) {}
