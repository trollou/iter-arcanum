//! Décision des actions de cartes : jouer, poser sur le deck, apprendre, soigner.

use super::*;

/// Les événements d'une action de ce thème, déjà validée par `decide`.
pub(super) fn card_actions(
    state: &GameState,
    player: PlayerId,
    action: &Action,
    rngs: &mut GameRngs,
) -> Result<Vec<Event>, ActionError> {
    match action {
        Action::PlayCard { card, play } => {
            let mut events = play_card_events(state, player, card, play, rngs)?;
            // Spec #206 : ce que le sort fait aux autres joueurs.
            events.extend(rival_spell_events(
                state, player, *card, play, &events, rngs,
            ));
            Ok(events)
        }
        // Spec 042 : la carte, puis l'unité rendue disponible.
        Action::PlayCardOnUnit { card, play, target } => {
            let mut events = play_card_events(state, player, card, play, rngs)?;
            events.push(Event::UnitReadied {
                player,
                unit: *target,
            });
            Ok(events)
        }
        // Spec #6 : la répétition, puis les suivantes perdues si plus aucun enchaînement n'est
        // possible (Q1) : la cible détruite.
        Action::PlayRepetition { play, unit } => {
            let mut events = repetition_play_events(state, player, play, *unit, rngs)?;
            let ended = events.iter().any(|event| {
                matches!(
                    event,
                    Event::CardDestroyed {
                        from: DestroyedFrom::PlayArea,
                        ..
                    }
                )
            });
            let after = events.iter().fold(state.clone(), apply);
            if let Some(maximal) = after.maximal_effect(player)
                && !ended
                && !chain_possible(after, player)
            {
                events.push(Event::RepetitionsLost {
                    player,
                    count: maximal.total - maximal.played() - maximal.lost,
                });
                events.push(Event::CardDestroyed {
                    player,
                    card: maximal.target,
                    from: DestroyedFrom::PlayArea,
                });
            }
            Ok(events)
        }
        Action::PlaceOnDeck { top, order } => Ok(vec![Event::CardsPlacedOnDeck {
            player,
            top: *top,
            order: order.clone(),
        }]),
        Action::LearnAdvancedAction { card } => {
            let p = state.player(player).ok_or(ActionError::NotLegal)?;
            let (cost, to) = learning_discount(p).ok_or(ActionError::NotLegal)?;
            let offer = Offer::AdvancedActions;
            let mut events = vec![
                Event::AdvancedActionLearned {
                    player,
                    card: *card,
                    cost,
                },
                Event::OfferCardGained {
                    player,
                    offer,
                    card: CommonCard::Deed(*card),
                    to,
                },
            ];
            let top = state.common_deck(CommonDeck::AdvancedActions).first();
            events.extend(top.map(|&card| Event::OfferCardDealt { offer, card }));
            Ok(events)
        }
        Action::SpendHealing { on } => {
            if !healing_actions(state, player).contains(action) {
                return Err(ActionError::NotLegal);
            }
            let p = state.player(player).ok_or(ActionError::NotLegal)?;
            Ok(vec![match on {
                // MKUE p. 11, 3.c : la première Blessure de la main (identiques).
                HealingTarget::Wound => Event::WoundsHealed {
                    player,
                    wounds: p
                        .hand
                        .iter()
                        .copied()
                        .filter(|card| card.card().is_wound())
                        .take(1)
                        .collect(),
                },
                // FAQ p3 : une Blessure à la fois, pour le niveau de l'unité.
                HealingTarget::Unit(unit) => Event::UnitHealed {
                    player,
                    unit: *unit,
                    cost: unit.unit.definition().level,
                },
            }])
        }
        // L'aiguillage de `decide` n'envoie ici que les actions de ce thème.
        _ => Err(ActionError::NotLegal),
    }
}
