//! Événements des effets contre les autres joueurs (spec #206) : point de non-retour
//! (`blocks_undo`) et filtrage (`filter`). Tout y est public.

use super::*;
use crate::{FrontierReason, RivalStage};

/// Point de non-retour des événements du thème (voir `Event::blocks_undo`) : un tirage, une main
/// montrée, la défausse ou le choix d'un autre joueur ; pas une Blessure donnée ni une unité épuisée.
pub(super) fn blocks_undo(event: &Event) -> bool {
    match event {
        Event::CrystalLost { .. }
        | Event::HandRevealed { .. }
        | Event::CardDiscardedByOther { .. } => true,
        Event::RivalEffectStarted { effect } => matches!(effect.stage, RivalStage::Discards { .. }),
        Event::WoundGiven { .. }
        | Event::CardStolen { .. }
        | Event::UnitSpentByOther { .. }
        | Event::LostCrystalTaken { .. }
        | Event::InteractionDeclined { .. } => false,
        // Invariant : `Event::theme` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème des effets contre les autres joueurs"),
    }
}

/// Spec #201 : la sorte de frontière d'un événement bloquant du thème.
pub(super) fn frontier_reason(event: &Event) -> FrontierReason {
    match event {
        Event::CrystalLost { .. } => FrontierReason::Random,
        _ => FrontierReason::OtherPlayer,
    }
}

/// L'événement tel qu'un joueur le voit : public.
pub(super) fn filter(event: &Event) -> PlayerEvent {
    match event {
        Event::WoundGiven {
            from,
            to,
            source,
            payment,
        } => PlayerEvent::WoundGiven {
            from: *from,
            to: *to,
            source: *source,
            payment: *payment,
        },
        Event::CrystalLost {
            by,
            spell,
            player,
            color,
        } => PlayerEvent::CrystalLost {
            by: *by,
            spell: *spell,
            player: *player,
            color: *color,
        },
        Event::HandRevealed { by, player, cards } => PlayerEvent::HandRevealed {
            by: *by,
            player: *player,
            cards: cards.clone(),
        },
        Event::CardDiscardedByOther {
            by,
            spell,
            player,
            card,
        } => PlayerEvent::CardDiscardedByOther {
            by: *by,
            spell: *spell,
            player: *player,
            card: *card,
        },
        Event::CardStolen {
            spell,
            from,
            to,
            card,
            gained,
        } => PlayerEvent::CardStolen {
            spell: *spell,
            from: *from,
            to: *to,
            card: *card,
            gained: *gained,
        },
        Event::UnitSpentByOther {
            by,
            spell,
            owner,
            unit,
        } => PlayerEvent::UnitSpentByOther {
            by: *by,
            spell: *spell,
            owner: *owner,
            unit: *unit,
        },
        Event::RivalEffectStarted { effect } => PlayerEvent::RivalEffectStarted {
            effect: effect.clone(),
        },
        Event::LostCrystalTaken { player, color } => PlayerEvent::LostCrystalTaken {
            player: *player,
            color: *color,
        },
        Event::InteractionDeclined { player } => {
            PlayerEvent::InteractionDeclined { player: *player }
        }
        // Invariant : `Event::theme` n'envoie ici que les événements du thème.
        _ => unreachable!("événement hors du thème des effets contre les autres joueurs"),
    }
}
