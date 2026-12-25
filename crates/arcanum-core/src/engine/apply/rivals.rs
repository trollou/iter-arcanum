//! `apply` : les effets contre les autres joueurs (spec #206).

use super::*;
use crate::{RivalEffect, RivalSource, RivalStage, ShownHand, Suffered, SufferedKind};

/// `apply_event` pour les événements de ce thème ; les autres ne changent rien ici.
pub(super) fn rival_event(state: &mut GameState, event: &Event) {
    match event {
        Event::WoundGiven {
            from,
            to,
            source,
            payment,
        } => apply_wound_given(state, *from, *to, *source, *payment),
        Event::CrystalLost {
            by,
            spell,
            player,
            color,
        } => {
            if let Some(p) = state.player_mut(*player) {
                p.inventory.remove(*color);
            }
            suffer(
                state,
                *player,
                *by,
                *spell,
                SufferedKind::CrystalLost(*color),
            );
        }
        Event::HandRevealed { by, player, cards } => {
            state.shown_hands.push(ShownHand {
                player: *player,
                by: *by,
                cards: cards.clone(),
            });
            victim_answered(state, *player, None);
        }
        Event::CardDiscardedByOther {
            by,
            spell,
            player,
            card,
        } => {
            if let Some(p) = state.player_mut(*player)
                && take_from_hand(&mut p.hand, *card)
            {
                p.discard_pile.push(*card);
            }
            suffer(
                state,
                *player,
                *by,
                *spell,
                SufferedKind::CardDiscarded(*card),
            );
            victim_answered(state, *player, Some(*card));
        }
        Event::CardStolen {
            spell,
            from,
            to,
            card,
            gained,
        } => {
            if let Some(p) = state.player_mut(*from) {
                p.discard_pile.retain(|held| held != card);
            }
            if let Some(p) = state.player_mut(*to) {
                p.hand.push(*gained);
            }
            suffer(state, *from, *to, *spell, SufferedKind::CardStolen(*card));
            state.rival_effect = None;
        }
        Event::UnitSpentByOther {
            by,
            spell,
            owner,
            unit,
        } => {
            if let Some(owned) = state
                .player_mut(*owner)
                .and_then(|p| p.units.iter_mut().find(|owned| owned.card == *unit))
            {
                owned.ready = false;
            }
            suffer(state, *owner, *by, *spell, SufferedKind::UnitSpent(*unit));
            next_opponent(state);
        }
        Event::RivalEffectStarted { effect } => state.rival_effect = Some(effect.clone()),
        Event::LostCrystalTaken { .. } => state.rival_effect = None,
        Event::InteractionDeclined { .. } => next_opponent(state),
        _ => {}
    }
}

/// La Blessure donnée, en main, sans jet ni parade ; reçue pendant un combat du joueur, elle compte
/// pour l'assommer (MKUE p. 9, 5.c). Celle d'un paiement déjà puni ne change rien.
fn apply_wound_given(
    state: &mut GameState,
    from: PlayerId,
    to: PlayerId,
    source: RivalSource,
    payment: Option<ManaColor>,
) {
    if let Some(color) = payment
        && !state.mana_punishments(to, color).contains(&(from, source))
    {
        return;
    }
    let Some(p) = state.player_mut(to) else {
        return;
    };
    p.wounds_given = p.wounds_given.saturating_add(1);
    let wound = CardId::new(DeedCard::Wound, p.wounds_given);
    p.hand.push(wound);
    // Spec #302 : posée devant tous, sa place est connue.
    p.known_cards.insert(wound);
    p.wounds_received_hand += 1;
    if let Some(combat) = p.combat.as_mut().filter(|combat| !combat.ended) {
        combat.wounds_to_hand += 1;
    }
    match (payment, source) {
        (Some(color), RivalSource::Skill(_)) => p.exploited.push((from, color)),
        (Some(_), RivalSource::Card(_)) => p.cursed.push(from),
        (None, _) => p.suffered.push(Suffered {
            by: from,
            source,
            kind: SufferedKind::Wound,
        }),
    }
}

/// Ce que le sort `spell` de `by` fait subir à `player`.
fn suffer(
    state: &mut GameState,
    player: PlayerId,
    by: PlayerId,
    spell: CardId,
    kind: SufferedKind,
) {
    if let Some(p) = state.player_mut(player) {
        p.suffered.push(Suffered {
            by,
            source: RivalSource::Card(spell),
            kind,
        });
    }
}

/// La victime `player` a montré sa main ou défaussé `card` : à la suivante ; après la dernière, le
/// vol d'une action défaussée (Vol d'esprit), s'il y en a une.
fn victim_answered(state: &mut GameState, player: PlayerId, card: Option<CardId>) {
    let Some(RivalEffect {
        stage:
            RivalStage::Discards {
                victims,
                discarded,
                steal,
                ..
            },
        ..
    }) = state.rival_effect.as_mut()
    else {
        return;
    };
    victims.retain(|victim| *victim != player);
    discarded.extend(card.map(|card| (player, card)));
    if !victims.is_empty() {
        return;
    }
    // Compendium, *Mind Read* S1 : une action, de base ou avancée, jamais un sort.
    let cards: Vec<(PlayerId, CardId)> = discarded
        .iter()
        .copied()
        .filter(|(_, card)| *steal && !card.card().is_spell())
        .collect();
    if cards.is_empty() {
        state.rival_effect = None;
    } else if let Some(effect) = state.rival_effect.as_mut() {
        effect.stage = RivalStage::Steal { cards };
    }
}

/// Flux d'énergie : l'adversaire suivant ; toute autre décision finit.
fn next_opponent(state: &mut GameState) {
    let finished = match state.rival_effect.as_mut().map(|effect| &mut effect.stage) {
        Some(RivalStage::Units { opponents, .. }) if opponents.len() > 1 => {
            opponents.remove(0);
            false
        }
        _ => true,
    };
    if finished {
        state.rival_effect = None;
    }
}
