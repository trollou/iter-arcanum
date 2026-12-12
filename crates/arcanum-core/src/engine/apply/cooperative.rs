//! `apply` : assaut coopératif de cité (spec #197).

use super::*;
use crate::{CooperativeAssault, CooperativeStage};

/// `apply_event` pour les événements de ce thème.
pub(super) fn cooperative_event(state: &mut GameState, event: &Event) {
    match event {
        Event::CooperativeAssaultProposed {
            initiator,
            city,
            shares,
        } => {
            state.cooperative_refusal = None;
            state.cooperative_assault =
                Some(CooperativeAssault::proposed(*initiator, *city, shares));
        }
        // MKUE p. 13, 3.c : au premier refus, la proposition tombe.
        Event::CooperativeAssaultAnswered { player, accept } => {
            if *accept {
                if let Some(assault) = state.cooperative_assault.as_mut() {
                    assault.accepted.push(*player);
                }
            } else {
                state.cooperative_assault = None;
                state.cooperative_refusal = Some(*player);
            }
        }
        Event::CooperativeAssaultStarted { shares } => {
            if let Some(assault) = state.cooperative_assault.as_mut() {
                for (player, enemies) in shares {
                    if let Some(share) = assault.shares.iter_mut().find(|s| s.player == *player) {
                        share.enemies.clone_from(enemies);
                    }
                }
                assault.stage = CooperativeStage::Assaults;
                assault.current = 0;
            }
        }
        _ => {}
    }
}
