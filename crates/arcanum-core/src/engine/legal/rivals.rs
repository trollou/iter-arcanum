//! Actions légales des effets contre les autres joueurs (spec #206) : les réponses attendues, le
//! cristal de Source gelée, les cibles du Rituel de souffrance.

use super::*;
use crate::{RivalEffect, RivalStage};

/// Les réponses de `player` à l'effet en attente ; aucune s'il ne lui revient pas de répondre.
pub(super) fn rival_effect_actions(
    state: &GameState,
    player: PlayerId,
    effect: &RivalEffect,
) -> Vec<Action> {
    if effect.decider() != player {
        return Vec::new();
    }
    let mut actions: Vec<Action> = match &effect.stage {
        // Spec #206 (D2) : la victime choisit, et ne peut pas refuser.
        RivalStage::Discards { color, .. } => {
            return rival_discards(state, player, *color)
                .into_iter()
                .map(|card| Action::DiscardForRival { card })
                .collect();
        }
        RivalStage::Steal { cards } => cards
            .iter()
            .map(|&(from, card)| Action::StealCard { from, card })
            .collect(),
        RivalStage::LostCrystals { colors } => colors
            .iter()
            .map(|&color| Action::TakeLostCrystal { color })
            .collect(),
        RivalStage::Units {
            max_level,
            opponents,
        } => opponents
            .first()
            .into_iter()
            .flat_map(|&owner| {
                spendable_units(state, owner, *max_level)
                    .map(move |unit| Action::SpendRivalUnit { owner, unit })
            })
            .collect(),
    };
    actions.push(Action::DeclineInteraction);
    actions
}

/// Les cartes que `player` peut défausser à Lecture d'esprit (Compendium, *Mind Read* S3) : actions et
/// sorts de `color`, une par carte différente, dans l'ordre de la main.
pub(in crate::engine) fn rival_discards(
    state: &GameState,
    player: PlayerId,
    color: BasicColor,
) -> Vec<CardId> {
    let mut cards: Vec<CardId> = Vec::new();
    for &held in state.hand(player) {
        let card = held.card();
        let matches = !card.is_artifact()
            && card
                .definition()
                .is_some_and(|definition| definition.color == color);
        if matches && !cards.iter().any(|other| other.card() == card) {
            cards.push(held);
        }
    }
    cards
}

/// Les unités de `owner` que Flux d'énergie peut épuiser : disponibles, de niveau `max_level` au
/// plus, même blessées (Compendium, *Energy Flow* S2).
pub(in crate::engine) fn spendable_units(
    state: &GameState,
    owner: PlayerId,
    max_level: u8,
) -> impl Iterator<Item = UnitCard> {
    state
        .units(owner)
        .iter()
        .filter(move |owned| owned.ready && owned.card.unit.definition().level <= max_level)
        .map(|owned| owned.card)
}

/// Le cristal de Source gelée, au tour suivant de son propriétaire : une couleur de base que montre un
/// dé encore dans la Source (Compendium, *Source Freeze* S3) ; vide sinon.
pub(super) fn frozen_crystal_actions(state: &GameState, player: PlayerId) -> Vec<Action> {
    let Some(p) = state.player(player) else {
        return Vec::new();
    };
    let waiting = p
        .center_advantages
        .iter()
        .any(|advantage| advantage.skill == Skill::SourceFreeze && advantage.active);
    if !waiting || state.active != player {
        return Vec::new();
    }
    let shown = |color: BasicColor| {
        (0u8..)
            .zip(&state.source)
            .any(|(die, face)| *face == ManaColor::Basic(color) && die_free(state, p, die))
    };
    BasicColor::ALL
        .into_iter()
        .filter(|&color| shown(color))
        .map(|color| Action::TakeFrozenCrystal { color })
        .collect()
}

/// Les héros les plus proches de `p`, à vol d'oiseau (Rituel de souffrance), tous à égalité.
pub(super) fn closest_heroes(state: &GameState, p: &PlayerState) -> Vec<PlayerId> {
    let Some(figure) = p.figure else {
        return Vec::new();
    };
    let distances: Vec<(PlayerId, u32)> = (0u8..)
        .map(PlayerId)
        .zip(&state.players)
        .filter(|(_, other)| !std::ptr::eq(*other, p))
        .filter_map(|(player, other)| Some((player, figure.distance(other.figure?))))
        .collect();
    let closest = distances.iter().map(|&(_, distance)| distance).min();
    distances
        .into_iter()
        .filter(|&(_, distance)| Some(distance) == closest)
        .map(|(player, _)| player)
        .collect()
}
