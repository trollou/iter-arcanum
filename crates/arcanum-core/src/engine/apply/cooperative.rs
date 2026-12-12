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
        // MKUE p. 13, 6.b : le tour de l'invité commence maintenant.
        Event::CooperativeAssaultTurn { player } => {
            if let Some(assault) = state.cooperative_assault.as_mut() {
                assault.current += 1;
            }
            if let Some(p) = state.player_mut(*player) {
                start_turn(p);
            }
        }
        // MKUE p. 13, 8 : les fins de tour, dans l'ordre des assauts.
        Event::CooperativeAssaultCombatsEnded => {
            if let Some(assault) = state.cooperative_assault.as_mut() {
                assault.stage = CooperativeStage::TurnEnds;
                assault.turn_ends = assault.participants().collect();
            }
        }
        // D2 : l'assaut reste son action du tour.
        Event::CooperativeAssaultGivenUp { player } => {
            if let Some(assault) = state.cooperative_assault.as_mut() {
                assault.given_up.push(*player);
            }
            if let Some(p) = state.player_mut(*player) {
                p.movement_ended = true;
                p.move_points = 0;
                p.influence_points = 0;
            }
        }
        _ => {}
    }
}

/// Spec #197 : la fin de tour de `player` faite ; l'assaut fini au tour suivant (ou à la fin de la
/// manche, de la partie).
pub(super) fn cooperative_turn_events(state: &mut GameState, event: &Event) {
    let Some(assault) = state.cooperative_assault.as_mut() else {
        return;
    };
    match event {
        Event::TurnEnded { player } => assault.turn_ends.retain(|id| id != player),
        Event::TurnStarted { .. }
        | Event::ExtraTurnStarted { .. }
        | Event::RoundEnded { .. }
        | Event::GameEnded { .. }
            if assault.stage == CooperativeStage::TurnEnds && assault.turn_ends.is_empty() =>
        {
            state.cooperative_assault = None;
        }
        _ => {}
    }
}
