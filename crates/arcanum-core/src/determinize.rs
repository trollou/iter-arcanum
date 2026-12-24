//! Maquette de la spec #302 : un état plausible où tout ce que `viewer` ne voit pas est tiré de
//! nouveau parmi ce qui reste possible. Jamais fusionnée telle quelle.

use std::collections::BTreeSet;

use rand::SeedableRng;
use rand::seq::SliceRandom;

use crate::engine::{cooperative_candidates, holds_a_deed};
use crate::{
    AiSeat, CardId, CommonCard, CommonDeck, CountrysideOrder, DeedDeck, EnemyColor, Event, GameRng,
    GameState, PlayerId, RuinToken, Seat, SimNode, TileDeck, TileId, TileKind, removed_tiles,
};

/// Remet dans `slots` les mêmes objets, tirés au hasard. Le tri d'abord : le résultat ne dépend
/// que de l'ensemble des objets et des places, jamais de l'ordre vrai (aucune fuite).
fn redraw<T: Ord + Copy>(slots: Vec<&mut T>, rng: &mut GameRng) {
    let mut pool: Vec<T> = slots.iter().map(|slot| **slot).collect();
    pool.sort_unstable();
    pool.shuffle(rng);
    for (slot, item) in slots.into_iter().zip(pool) {
        *slot = item;
    }
}

/// Un état où tout le caché de `viewer` est tiré par `seed`.
pub(crate) fn determinize(state: &GameState, viewer: PlayerId, seed: u64) -> GameState {
    let mut rng = GameRng::seed_from_u64(seed);
    let rng = &mut rng;
    // Le livret rend public qu'un partenaire est invitable (MKUE p. 13, 2.d) : le tirage le garde.
    let deeds: Vec<(PlayerId, bool)> = cooperative_candidates(state, viewer)
        .into_iter()
        .map(|id| (id, holds_a_deed(state, id)))
        .collect();
    let mut state = state.clone();
    redraw_players(&mut state, viewer, rng);
    for (player, holds) in deeds {
        keep_hand_kind(&mut state, player, holds, rng);
    }
    if let Some(dummy) = state.dummy.as_mut() {
        redraw(dummy.deck.iter_mut().collect(), rng);
        redraw(dummy.skills.iter_mut().collect(), rng);
    }
    let known = &state.known_common;
    for deck in CommonDeck::ALL {
        if let Some(pile) = state.common_decks.get_mut(&deck) {
            redraw(
                pile.iter_mut()
                    .filter(|card| !known.contains(card))
                    .collect(),
                rng,
            );
        }
    }
    redraw_tiles(&mut state, rng);
    redraw_enemies(&mut state, rng);
    let hidden_ruins = state.ruins.values_mut().filter(|ruin| !ruin.face_up);
    let slots: Vec<&mut RuinToken> = hidden_ruins
        .map(|ruin| &mut ruin.token)
        .chain(state.ruin_pile.iter_mut())
        .collect();
    redraw(slots, rng);
    for seat in &mut state.seats {
        if let Seat::Ai(AiSeat { seed, .. }) = seat {
            *seed = 0;
        }
    }
    state
}

/// Le deck et les cartes sous Provisions de chacun, plus la main des autres ; les piles de
/// compétences.
fn redraw_players(state: &mut GameState, viewer: PlayerId, rng: &mut GameRng) {
    for (index, p) in state.players.iter_mut().enumerate() {
        let own = index == viewer.index();
        let mut deck = p.deck.cards().to_vec();
        let known = &p.known_cards;
        let mut slots: Vec<&mut CardId> = Vec::new();
        slots.extend(deck.iter_mut());
        if let Some(tactic) = p.tactic.as_mut() {
            slots.extend(tactic.stored.iter_mut());
        }
        if !own {
            slots.extend(p.hand.iter_mut());
        }
        slots.retain(|card| !known.contains(card));
        redraw(slots, rng);
        p.deck = DeedDeck::new(deck);
        redraw(p.skill_pile.iter_mut().collect(), rng);
    }
}

/// Échange des cartes cachées entre la main et le reste, pour que la main contienne une carte autre
/// qu'une Blessure (`holds`) ou seulement des Blessures.
fn keep_hand_kind(state: &mut GameState, player: PlayerId, holds: bool, rng: &mut GameRng) {
    if holds && holds_a_deed(state, player) {
        return;
    }
    let Some(p) = state.player_mut(player) else {
        return;
    };
    let known = &p.known_cards;
    let mut deck = p.deck.cards().to_vec();
    let mut outside: Vec<&mut CardId> = deck
        .iter_mut()
        .chain(p.tactic.iter_mut().flat_map(|t| t.stored.iter_mut()))
        .filter(|card| !known.contains(card) && card.card().is_wound() != holds)
        .collect();
    outside.shuffle(rng);
    let mut inside: Vec<&mut CardId> = p
        .hand
        .iter_mut()
        .filter(|card| !known.contains(card) && card.card().is_wound() == holds)
        .collect();
    inside.shuffle(rng);
    let count = if holds { 1 } else { inside.len() };
    for (hand, other) in inside.into_iter().zip(outside).take(count) {
        std::mem::swap(hand, other);
    }
    p.deck = DeedDeck::new(deck);
}

/// Les tuiles de la pioche, parmi celles qui ne sont pas posées ; mêmes dos, même nombre de cités.
fn redraw_tiles(state: &mut GameState, rng: &mut GameRng) {
    let by_number = state.scenario.is_some_and(|scenario| {
        scenario.tile_deck().countryside_order == CountrysideOrder::ByNumber
    });
    let mut tiles = state.tile_deck.tiles().to_vec();
    let mut unseen = removed_tiles(&state.map, &state.tile_deck);
    unseen.extend(&tiles);
    unseen.sort_unstable();
    let draw = |wanted: &dyn Fn(TileId) -> bool, count: usize, rng: &mut GameRng| {
        let mut pool: Vec<TileId> = unseen.iter().copied().filter(|t| wanted(*t)).collect();
        pool.shuffle(rng);
        pool.truncate(count);
        pool
    };
    let is_country = |tile: TileId| tile.kind() == TileKind::Countryside;
    let is_city = |tile: TileId| tile.kind() == TileKind::Core && tile.is_city();
    let is_plain = |tile: TileId| tile.kind() == TileKind::Core && !tile.is_city();
    let count = |wanted: &dyn Fn(TileId) -> bool| tiles.iter().filter(|t| wanted(**t)).count();
    let (country, cities, plain) = (count(&is_country), count(&is_city), count(&is_plain));
    let country = if by_number {
        tiles.iter().copied().filter(|t| is_country(*t)).collect()
    } else {
        draw(&is_country, country, rng)
    };
    let mut core = draw(&is_city, cities, rng);
    core.extend(draw(&is_plain, plain, rng));
    core.shuffle(rng);
    tiles = country;
    tiles.extend(core);
    state.tile_deck = TileDeck::new(tiles);
}

/// Les jetons de chaque pile et les défenseurs face cachée de la même couleur.
fn redraw_enemies(state: &mut GameState, rng: &mut GameRng) {
    // Un jeton déjà attribué à une part d'assaut coopératif est public.
    let shared: BTreeSet<_> = state
        .cooperative_assault
        .iter()
        .flat_map(|assault| {
            assault
                .shares
                .iter()
                .flat_map(|share| share.enemies.clone())
        })
        .collect();
    for color in EnemyColor::ALL {
        let face_down = &state.face_down;
        let slots = state
            .enemy_tokens
            .iter_mut()
            .filter(|(hex, _)| face_down.contains(hex))
            .flat_map(|(_, tokens)| tokens.iter_mut())
            .filter(|token| token.color() == color && !shared.contains(token))
            .chain(state.enemy_piles.get_mut(&color).into_iter().flatten())
            .collect();
        redraw(slots, rng);
    }
}

/// Les places devenues publiques ou oubliées (appelé par `apply` après chaque événement).
pub(crate) fn track_known(state: &mut GameState, event: &Event) {
    let (player, placed): (PlayerId, &[CardId]) = match event {
        Event::CardsPlacedOnDeck { player, order, .. } => (*player, order),
        Event::CardsReturnedToHand { player, cards }
        | Event::HandRevealed { player, cards, .. } => (*player, cards),
        Event::CardStolen { to, gained, .. } => (*to, std::slice::from_ref(gained)),
        Event::SteadyTempoKept { player, card, .. }
        | Event::SpellBought { player, card, .. }
        | Event::AdvancedActionBought { player, card, .. }
        | Event::AdvancedActionDrawnBlind { player, card, .. }
        | Event::ArtifactTaken { player, card }
        | Event::WoundFromCard {
            player,
            wound: card,
            ..
        }
        | Event::CardReturnedToHand { player, card } => (*player, std::slice::from_ref(card)),
        Event::WoundsTaken { player, wounds, .. }
        | Event::DuelWoundsTaken { player, wounds }
        | Event::ForcedWithdrawal { player, wounds, .. } => (*player, wounds),
        Event::OfferCardGained { player, card, .. } => {
            if let (Some(card), Some(p)) = (card.deed(), state.player_mut(*player)) {
                p.known_cards.insert(card);
            }
            return;
        }
        Event::OfferCardReturned { card, .. } => {
            state.known_common.insert(*card);
            return;
        }
        Event::ArtifactReturned { card } => {
            state.known_common.insert(CommonCard::Deed(*card));
            return;
        }
        Event::DeckShuffled { player, order } | Event::DeckReshuffled { player, order } => {
            if let Some(p) = state.player_mut(*player) {
                p.known_cards.retain(|card| !order.contains(card));
            }
            return;
        }
        Event::LongNightUsed { player, cards } => {
            if let Some(p) = state.player_mut(*player) {
                p.known_cards.retain(|card| !cards.contains(card));
            }
            return;
        }
        Event::CardSearched { player, .. } | Event::CardsShuffledIntoDeck { player, .. } => {
            if let Some(p) = state.player_mut(*player) {
                p.known_cards.clear();
            }
            return;
        }
        _ => return,
    };
    if let Some(p) = state.player_mut(player) {
        p.known_cards.extend(placed.iter().copied());
    }
}

impl SimNode {
    /// Spec #302 : cet état, son caché tiré par `seed`.
    pub fn determinize(&self, seed: u64) -> GameState {
        determinize(self.state(), self.player(), seed)
    }
}
