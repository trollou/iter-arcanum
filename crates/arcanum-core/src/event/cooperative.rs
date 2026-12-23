//! Événements de l'assaut coopératif de cité (spec #197) : point de non-retour (`blocks_undo`)
//! et filtrage (`filter`). Tout y est public.

use super::*;
use crate::FrontierReason;

/// Point de non-retour des événements du thème (voir `Event::blocks_undo`) : chaque fois que la
/// décision passe à un autre joueur, et au tirage des parts (spec #197, L9).
pub(super) fn blocks_undo(event: &Event) -> bool {
    match event {
        Event::CooperativeAssaultProposed { .. }
        | Event::CooperativeAssaultAnswered { .. }
        | Event::CooperativeAssaultStarted { .. }
        | Event::CooperativeAssaultTurn { .. }
        | Event::CooperativeAssaultCombatsEnded => true,
        Event::CooperativeAssaultGivenUp { .. } => false,
        // Invariant : `Event::theme` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème de l'assaut coopératif"),
    }
}

/// Spec #201 : la sorte de frontière d'un événement bloquant du thème : les invités répondent.
pub(super) fn frontier_reason(_event: &Event) -> FrontierReason {
    FrontierReason::OtherPlayer
}

/// L'événement tel qu'un joueur le voit : public.
pub(super) fn filter(event: &Event) -> PlayerEvent {
    match event {
        Event::CooperativeAssaultProposed {
            initiator,
            city,
            shares,
        } => PlayerEvent::CooperativeAssaultProposed {
            initiator: *initiator,
            city: *city,
            shares: shares.clone(),
        },
        Event::CooperativeAssaultAnswered { player, accept } => {
            PlayerEvent::CooperativeAssaultAnswered {
                player: *player,
                accept: *accept,
            }
        }
        Event::CooperativeAssaultStarted { shares } => PlayerEvent::CooperativeAssaultStarted {
            shares: shares.clone(),
        },
        Event::CooperativeAssaultTurn { player } => {
            PlayerEvent::CooperativeAssaultTurn { player: *player }
        }
        Event::CooperativeAssaultGivenUp { player } => {
            PlayerEvent::CooperativeAssaultGivenUp { player: *player }
        }
        Event::CooperativeAssaultCombatsEnded => PlayerEvent::CooperativeAssaultCombatsEnded,
        // Invariant : `Event::theme` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème de l'assaut coopératif"),
    }
}
