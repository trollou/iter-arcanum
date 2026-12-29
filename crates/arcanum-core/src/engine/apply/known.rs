//! Spec #302 (D2) : les places connues de tous, retenues ou oubliées par `apply`. La déterminisation
//! n'y touche pas. Une carte connue le reste en passant du deck à la main.

use super::*;

/// À appeler pour chaque événement. La Blessure donnée est retenue par `apply_wound_given` : elle
/// peut ne pas être posée, et la place ne se déduit jamais après coup (ce serait une fuite).
/// Un événement nouveau qui mélange un deck doit être ajouté ici.
pub(super) fn known_places(state: &mut GameState, event: &Event) {
    match event {
        // MKUE p. 5, *"Gain" Effects* 3 : posées ou prises devant tous.
        Event::SpellBought { player, card, .. }
        | Event::AdvancedActionBought { player, card, .. }
        | Event::AdvancedActionDrawnBlind { player, card, .. }
        | Event::ArtifactTaken { player, card }
        | Event::SteadyTempoKept { player, card, .. }
        | Event::CardReturnedToHand { player, card }
        | Event::WoundFromCard {
            player,
            wound: card,
            ..
        }
        | Event::CardStolen {
            to: player,
            gained: card,
            ..
        } => know(state, *player, &[*card]),
        Event::CardsPlacedOnDeck {
            player,
            order: cards,
            ..
        }
        | Event::CardsReturnedToHand { player, cards }
        | Event::HandRevealed { player, cards, .. }
        | Event::WoundsTaken {
            player,
            wounds: cards,
            ..
        }
        | Event::DuelWoundsTaken {
            player,
            wounds: cards,
        }
        | Event::ForcedWithdrawal {
            player,
            wounds: cards,
            ..
        } => know(state, *player, cards),
        Event::OfferCardGained { player, card, .. } => {
            if let Some(card) = card.deed() {
                know(state, *player, &[card]);
            }
        }
        // Spec #273 (MKUE p. 13, 2.c, note) : proposer de loin montre le sort, s'il est en main.
        Event::CooperativeAssaultProposed {
            initiator, city, ..
        } if !one_step_away(state, *initiator, *city) => {
            let spell = DeedCard::Spell(crate::Spell::UndergroundTravel);
            let shown: Vec<CardId> = state
                .hand(*initiator)
                .iter()
                .copied()
                .filter(|card| card.card() == spell)
                .collect();
            know(state, *initiator, &shown);
        }
        // Compendium, *Miscellaneous* S18 : sous une pioche jamais remélangée.
        Event::OfferCardReturned { card, .. } => {
            state.known_common.insert(*card);
        }
        Event::ArtifactReturned { card } => {
            state.known_common.insert(CommonCard::Deed(*card));
        }
        Event::DeckShuffled {
            player,
            order: cards,
        }
        | Event::DeckReshuffled {
            player,
            order: cards,
        }
        | Event::LongNightUsed { player, cards } => {
            if let Some(p) = state.player_mut(*player) {
                p.known_cards.retain(|card| !cards.contains(card));
            }
        }
        Event::CardSearched { player, .. } | Event::CardsShuffledIntoDeck { player, .. } => {
            if let Some(p) = state.player_mut(*player) {
                p.known_cards.clear();
            }
        }
        _ => {}
    }
}

fn know(state: &mut GameState, player: PlayerId, cards: &[CardId]) {
    if let Some(p) = state.player_mut(player) {
        p.known_cards.extend(cards);
    }
}
