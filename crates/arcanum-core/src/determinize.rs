//! Spec #302 : la déterminisation, un état plausible où tout ce que le joueur ne voit pas est tiré
//! de nouveau parmi ce qui reste possible (MKUE p. 3 ; p. 4, 2.c à 2.g).
//!
//! Le tirage part de la copie scellée du simulateur (ADR 0011) et remélange entre elles les choses
//! cachées. Chaque réserve est triée avant son tirage : le résultat ne dépend jamais de l'ordre vrai.

use std::collections::{BTreeMap, BTreeSet};

use rand::SeedableRng;
use rand::seq::SliceRandom;

use crate::engine::{cooperative_candidates, holds_a_deed};
use crate::state::PlayerState;
use crate::{
    AiSeat, CardId, CommonCard, CommonDeck, CooperativeAssault, CountrysideOrder, DeedDeck,
    EnemyColor, EnemyToken, GameRng, GameState, Hex, Map, PlacedRuin, PlayerId, RuinToken,
    Scenario, Seat, SimNode, TileDeck, TileId, TileKind, removed_tiles,
};

impl SimNode {
    /// Spec #302 : un état tiré par `seed`, où ce que voit le joueur est exact. Il ne contient plus
    /// aucun secret de la partie, donc le joueur peut le recevoir ; `seed` vient de lui, jamais du
    /// générateur de la partie.
    pub fn determinize(&self, seed: u64) -> GameState {
        determinize(self.state(), self.player(), seed)
    }
}

/// Remet dans `slots` les mêmes objets, tirés au hasard.
fn redraw<'a, T: Ord + Copy + 'a>(slots: impl IntoIterator<Item = &'a mut T>, rng: &mut GameRng) {
    let slots: Vec<&mut T> = slots.into_iter().collect();
    let mut pool: Vec<T> = slots.iter().map(|slot| **slot).collect();
    pool.sort_unstable();
    pool.shuffle(rng);
    for (slot, item) in slots.into_iter().zip(pool) {
        *slot = item;
    }
}

fn determinize(state: &GameState, viewer: PlayerId, seed: u64) -> GameState {
    let rng = &mut GameRng::seed_from_u64(seed);
    // MKUE p. 13, 2.d : pouvoir inviter un héros, ou non, dit au joueur s'il a en main une carte
    // autre qu'une Blessure. Le tirage garde ce fait (C9).
    let deeds: BTreeMap<usize, bool> = cooperative_candidates(state, viewer)
        .into_iter()
        .map(|player| (player.index(), holds_a_deed(state, player)))
        .collect();
    let mut state = state.clone();
    // Sans `..` : un champ ajouté plus tard ne compile qu'une fois classé visible ou caché.
    let GameState {
        // Caché, en tout ou partie.
        players,
        tile_deck,
        enemy_piles,
        enemy_tokens,
        common_decks,
        ruin_pile,
        ruins,
        dummy,
        seats,
        // Public, lu par le tirage.
        scenario,
        map,
        face_down,
        entered_mines: _,
        cooperative_assault,
        known_common,
        // Public.
        time_of_day: _,
        turn: _,
        round: _,
        round_over: _,
        source: _,
        enemy_discards: _,
        last_turn: _,
        game_end: _,
        offers: _,
        shields: _,
        ruin_discard: _,
        cities: _,
        common_skills: _,
        removed_tactics: _,
        tactic_choice: _,
        turn_order: _,
        active: _,
        round_announced: _,
        round_turns_due: _,
        last_turns_due: _,
        player_names: _,
        duel: _,
        team_removal: _,
        cooperative_refusal: _,
        rival_effect: _,
        shown_hands: _,
    } = &mut state;
    for (index, player) in players.iter_mut().enumerate() {
        let own = index == viewer.index();
        let holds = deeds.get(&index).copied();
        redraw_player(player, own, holds, rng);
    }
    if let Some(dummy) = dummy {
        redraw(&mut dummy.deck, rng);
        redraw(&mut dummy.skills, rng);
    }
    redraw_common_decks(common_decks, known_common, rng);
    redraw_tiles(tile_deck, map, scenario.as_ref(), rng);
    redraw_enemies(
        enemy_piles,
        enemy_tokens,
        face_down,
        cooperative_assault.as_ref(),
        rng,
    );
    redraw_ruins(ruins, ruin_pile, rng);
    for seat in seats {
        match seat {
            Seat::Ai(AiSeat { seed, level: _ }) => *seed = 0,
            Seat::Human => {}
        }
    }
    state
}

/// Le deck, les cartes sous Provisions et, pour un autre joueur, la main, confondus ; la pile de
/// compétences. `holds` : la main contient-elle une carte autre qu'une Blessure, si le joueur le sait.
fn redraw_player(player: &mut PlayerState, own: bool, holds: Option<bool>, rng: &mut GameRng) {
    // Sans `..`, comme pour `GameState`.
    let PlayerState {
        // Caché, en tout ou partie.
        deck,
        hand,
        tactic,
        skill_pile,
        // Public, lu par le tirage.
        known_cards,
        // Public.
        hero: _,
        round_order_flipped: _,
        round_order_flip: _,
        figure: _,
        play_area: _,
        move_points: _,
        influence_points: _,
        discard_pile: _,
        inventory: _,
        dice_taken: _,
        mana_tokens: _,
        extra_dice: _,
        black_any_dice: _,
        dice_set: _,
        movement_ended: _,
        enemies_to_fight: _,
        combat: _,
        fame: _,
        wounds_given: _,
        moved_or_fought: _,
        level: _,
        levels_gained: _,
        advanced_action_choices: _,
        reputation: _,
        interaction: _,
        units: _,
        healing: _,
        burning: _,
        artifact_rewards: _,
        drawn_artifacts: _,
        spell_rewards: _,
        spell_choices: _,
        unit_activated: _,
        plundered: _,
        units_recruited: _,
        assault: _,
        adventure: _,
        night_adventure: _,
        units_underground: _,
        crystal_rewards: _,
        crystal_choices: _,
        pouch_choices: _,
        reward_die: _,
        artifacts_to_keep: _,
        crystal_set_rewards: _,
        advanced_action_rewards: _,
        unit_rewards: _,
        unit_choices: _,
        revealed_ruins: _,
        turn_facts: _,
        previous_turn: _,
        turn_cards: _,
        turn_closing: _,
        spent_mana_tokens: _,
        modifiers: _,
        turn_path: _,
        mana_choice: _,
        maximal_effects: _,
        crystals_spent: _,
        any_color_dice: _,
        set_aside: _,
        extra_turn: _,
        extra_turn_pending: _,
        meditation: _,
        kept_die: _,
        played_elsewhere: _,
        spells_cast: _,
        units_fought: _,
        wounds_received_hand: _,
        wounds_received_discard: _,
        banner_reclaim: _,
        skills: _,
        skill_choice: _,
        skill_choices: _,
        lowest_advanced_action_only: _,
        motivation_block: _,
        interaction_influence: _,
        source_dice_forbidden: _,
        center_advantages: _,
        bonds_unit: _,
        opening_die_due: _,
        opening_die: _,
        opening_die_kept: _,
        tactic_follow_up: _,
        draw_stopped: _,
        sparing_pending: _,
        suffered: _,
        exploited: _,
        cursed: _,
    } = player;
    let is_deed = |card: &CardId| !card.card().is_wound();
    let known_deed = hand
        .iter()
        .any(|card| is_deed(card) && known_cards.contains(card));
    let mut cards = deck.cards().to_vec();
    let stored = tactic.iter_mut().flat_map(|tactic| &mut tactic.stored);
    let hidden = |card: &&mut CardId| !known_cards.contains(&**card);
    let mut outside: Vec<&mut CardId> = cards.iter_mut().chain(stored).filter(hidden).collect();
    let mut inside: Vec<&mut CardId> = hand.iter_mut().filter(|_| !own).filter(hidden).collect();
    let slots = outside.iter_mut().chain(&mut inside);
    redraw(slots.map(|card| &mut **card), rng);
    match holds {
        Some(true) if !known_deed && !inside.iter().any(|card| is_deed(card)) => {
            swap_kinds(inside, outside, true, 1, rng);
        }
        Some(false) => swap_kinds(inside, outside, false, usize::MAX, rng),
        _ => {}
    }
    *deck = DeedDeck::new(cards);
    redraw(skill_pile, rng);
}

/// Échange au plus `count` cartes de la main, tirées au hasard, contre des cartes d'ailleurs : des
/// Blessures contre d'autres cartes si `deeds`, l'inverse sinon.
fn swap_kinds(
    mut inside: Vec<&mut CardId>,
    mut outside: Vec<&mut CardId>,
    deeds: bool,
    count: usize,
    rng: &mut GameRng,
) {
    inside.retain(|card| card.card().is_wound() == deeds);
    outside.retain(|card| card.card().is_wound() != deeds);
    inside.shuffle(rng);
    outside.shuffle(rng);
    for (hand, other) in inside.into_iter().zip(outside).take(count) {
        std::mem::swap(hand, other);
    }
}

/// Les pioches communes : leur ordre seul, sauf les cartes remises dessous devant tous (Compendium,
/// *Miscellaneous* S18).
fn redraw_common_decks(
    decks: &mut BTreeMap<CommonDeck, Vec<CommonCard>>,
    known: &BTreeSet<CommonCard>,
    rng: &mut GameRng,
) {
    for pile in decks.values_mut() {
        redraw(pile.iter_mut().filter(|card| !known.contains(card)), rng);
    }
}

/// Les tuiles de la pioche, parmi toutes celles qui ne sont pas posées : mêmes dos, même nombre de
/// cités. L'ordre par numéro de la Première reconnaissance est public et ne bouge pas.
fn redraw_tiles(deck: &mut TileDeck, map: &Map, scenario: Option<&Scenario>, rng: &mut GameRng) {
    let by_number = scenario.is_some_and(|scenario| {
        scenario.tile_deck().countryside_order == CountrysideOrder::ByNumber
    });
    let mut unseen = removed_tiles(map, deck);
    unseen.extend(deck.tiles());
    unseen.sort_unstable();
    // Autant de tuiles de cette sorte que dans la pioche, tirées parmi celles qu'on n'a pas vues.
    let mut draw = |wanted: fn(&TileId) -> bool| {
        let mut pool: Vec<TileId> = unseen.iter().copied().filter(wanted).collect();
        pool.shuffle(rng);
        pool.truncate(deck.tiles().iter().filter(|tile| wanted(tile)).count());
        pool
    };
    let is_countryside = |tile: &TileId| tile.kind() == TileKind::Countryside;
    let mut countryside = draw(is_countryside);
    let mut core = draw(|tile| tile.kind() != TileKind::Countryside && tile.is_city());
    core.extend(draw(|tile| {
        tile.kind() != TileKind::Countryside && !tile.is_city()
    }));
    core.shuffle(rng);
    if by_number {
        let order = deck.tiles().iter().copied();
        countryside = order.filter(is_countryside).collect();
    }
    // La pioche a ses tuiles de campagne sur le dessus (MKUE p. 3).
    countryside.extend(core);
    *deck = TileDeck::new(countryside);
}

/// Les jetons de chaque pile et les défenseurs face cachée de la même couleur, confondus.
fn redraw_enemies(
    piles: &mut BTreeMap<EnemyColor, Vec<EnemyToken>>,
    tokens: &mut BTreeMap<Hex, Vec<EnemyToken>>,
    face_down: &BTreeSet<Hex>,
    assault: Option<&CooperativeAssault>,
    rng: &mut GameRng,
) {
    // MKUE p. 13 : les parts d'un assaut coopératif sont publiques.
    let shared: BTreeSet<EnemyToken> = assault
        .iter()
        .flat_map(|assault| &assault.shares)
        .flat_map(|share| share.enemies.iter().copied())
        .collect();
    for color in EnemyColor::ALL {
        let hidden = tokens
            .iter_mut()
            .filter(|(hex, _)| face_down.contains(hex))
            .flat_map(|(_, tokens)| tokens)
            .filter(|token| token.color() == color && !shared.contains(token));
        redraw(
            hidden.chain(piles.get_mut(&color).into_iter().flatten()),
            rng,
        );
    }
}

/// La pile de ruines et les ruines face cachée, confondues.
fn redraw_ruins(ruins: &mut BTreeMap<Hex, PlacedRuin>, pile: &mut [RuinToken], rng: &mut GameRng) {
    let hidden = ruins.values_mut().filter(|ruin| !ruin.face_up);
    redraw(hidden.map(|ruin| &mut ruin.token).chain(pile), rng);
}
