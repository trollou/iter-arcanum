//! Événements du combat entre joueurs (spec #194) : point de non-retour (`blocks_undo`) et
//! filtrage (`filter`). Tout y est public.

use super::*;
use crate::FrontierReason;

/// Point de non-retour des événements du thème (voir `Event::blocks_undo`) : chaque fois que la
/// décision passe à l'autre joueur (MKUE p. 5, 2 : *another player reacting*).
pub(super) fn blocks_undo(event: &Event) -> bool {
    match event {
        Event::DuelStarted { .. }
        | Event::DuelAttended { .. }
        | Event::DuelAttackDeclared { .. }
        | Event::DuelPassed { .. }
        | Event::DuelBlockDeclared { .. }
        | Event::DuelDamageEnded { .. }
        | Event::DuelPhaseEnded
        | Event::DuelEnded { .. }
        | Event::RoundOrderTokenFlippedBack { .. } => true,
        Event::RoundOrderTokenFlipped { .. }
        | Event::DuelDamageAssigned { .. }
        | Event::DuelWoundsTaken { .. }
        | Event::ArtifactStolen { .. }
        | Event::PlayerPushedBack { .. }
        | Event::DuelUnitAffected { .. }
        | Event::DuelContributionCancelled { .. }
        | Event::DuelUnitMarked { .. }
        | Event::DuelFortificationsLifted { .. } => false,
        // Invariant : `Event::theme` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème duel"),
    }
}

/// Spec #201 : la sorte de frontière d'un événement bloquant du thème : l'autre joueur réagit.
pub(super) fn frontier_reason(_event: &Event) -> FrontierReason {
    FrontierReason::OtherPlayer
}

/// L'événement tel que `viewer` a le droit de le voir (voir `filter_event`) : public.
pub(super) fn filter(event: &Event, _viewer: PlayerId) -> PlayerEvent {
    if let Event::DuelWoundsTaken { player, wounds } = event {
        return PlayerEvent::DuelWoundsTaken {
            player: *player,
            wounds: wounds.clone(),
        };
    }
    match *event {
        Event::DuelStarted {
            aggressor,
            defender,
            hex,
            from,
        } => PlayerEvent::DuelStarted {
            aggressor,
            defender,
            hex,
            from,
        },
        Event::DuelAttended { player, full } => PlayerEvent::DuelAttended { player, full },
        Event::RoundOrderTokenFlipped { player } => PlayerEvent::RoundOrderTokenFlipped { player },
        Event::DuelAttackDeclared { attacker, points } => {
            PlayerEvent::DuelAttackDeclared { attacker, points }
        }
        Event::DuelPassed { player } => PlayerEvent::DuelPassed { player },
        Event::DuelPhaseEnded => PlayerEvent::DuelPhaseEnded,
        Event::DuelBlockDeclared {
            blocker,
            total,
            reduction,
            damage,
        } => PlayerEvent::DuelBlockDeclared {
            blocker,
            total,
            reduction,
            damage,
        },
        Event::DuelDamageAssigned { target, cost } => {
            PlayerEvent::DuelDamageAssigned { target, cost }
        }
        Event::ArtifactStolen { from, to, card } => PlayerEvent::ArtifactStolen { from, to, card },
        Event::PlayerPushedBack { player, to } => PlayerEvent::PlayerPushedBack { player, to },
        Event::DuelDamageEnded { lost } => PlayerEvent::DuelDamageEnded { lost },
        Event::DuelEnded { winner } => PlayerEvent::DuelEnded { winner },
        Event::RoundOrderTokenFlippedBack { player } => {
            PlayerEvent::RoundOrderTokenFlippedBack { player }
        }
        Event::DuelUnitAffected {
            player,
            unit,
            change,
            source,
        } => PlayerEvent::DuelUnitAffected {
            player,
            unit,
            change,
            source,
        },
        Event::DuelContributionCancelled {
            player,
            unit,
            points,
            source,
        } => PlayerEvent::DuelContributionCancelled {
            player,
            unit,
            points,
            source,
        },
        Event::DuelUnitMarked {
            player,
            unit,
            source,
        } => PlayerEvent::DuelUnitMarked {
            player,
            unit,
            source,
        },
        Event::DuelFortificationsLifted { player } => {
            PlayerEvent::DuelFortificationsLifted { player }
        }
        // Invariant : `filter_event` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème duel"),
    }
}
