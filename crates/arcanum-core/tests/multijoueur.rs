//! Scénarios de la spec #191 : partie de 2 à 4 joueurs humains (Première reconnaissance).

use arcanum_core::{
    Action, ActionError, CardPlay, ConfigError, DeedCard, DummyHeroChoice, Event, GameConfig,
    GameRngs, GameState, Hero, Hex, Offer, PlayerId, Scenario, Tactic, apply, decide,
    legal_actions, new_game, pending_decision,
};

use Hero::*;
use Tactic::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);

/// Les événements de la mise en place et l'état qui en sort.
fn start(heroes: &[Hero]) -> (Vec<Event>, GameState) {
    let config = reco(heroes);
    let events = new_game(&config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    (events, state)
}

fn reco(heroes: &[Hero]) -> GameConfig {
    GameConfig {
        heroes: heroes.to_vec(),
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Arythea)
    }
}

/// Le joueur qui doit choisir.
fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(0))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

fn act(state: &GameState, action: Action) -> GameState {
    events_of(state, &action).iter().fold(state.clone(), apply)
}

/// Le joueur qui doit choisir finit son tour : la première fin de tour légale, après des cartes
/// jouées de côté tant qu'il n'y en a pas.
fn end_turn(state: &GameState) -> GameState {
    let mut state = state.clone();
    loop {
        let legal = legal_actions(&state, picker(&state));
        if let Some(end) = legal
            .iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
        {
            return act(&state, end.clone());
        }
        let sideways = legal
            .into_iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(_),
                        ..
                    }
                )
            })
            .expect("une carte à jouer de côté");
        state = act(&state, sideways);
    }
}

/// Les tactiques prises dans l'ordre donné, par celui qui doit choisir.
fn choose(state: &GameState, tactics: &[Tactic]) -> GameState {
    tactics.iter().fold(state.clone(), |state, &tactic| {
        act(&state, Action::ChooseTactic { tactic })
    })
}

// L1 : 0 ou plus de 4 héros, un héros pris deux fois, un joueur fantôme à plusieurs, Conquête en
// solitaire ou bac à sable à plusieurs (D4).
#[test]
fn invalid_multiplayer_configs_refused() {
    assert_eq!(reco(&[]).validate(), Err(ConfigError::PlayerCount));
    let five = GameConfig {
        heroes: vec![Arythea, Tovak, Goldyx, Norowas, Arythea],
        ..reco(&[])
    };
    assert_eq!(five.validate(), Err(ConfigError::PlayerCount));
    assert_eq!(
        reco(&[Arythea, Arythea]).validate(),
        Err(ConfigError::DuplicateHero)
    );
    let dummy = GameConfig {
        dummy_hero: DummyHeroChoice::Hero(Goldyx),
        ..reco(&[Arythea, Tovak])
    };
    assert_eq!(dummy.validate(), Err(ConfigError::DummyWithSeveralPlayers));
    for scenario in [Scenario::solo_conquest(), Scenario::sandbox()] {
        let config = GameConfig {
            scenario,
            ..reco(&[Arythea, Tovak])
        };
        assert_eq!(config.validate(), Err(ConfigError::SoloScenario));
    }
    assert_eq!(reco(&[Arythea, Tovak, Goldyx, Norowas]).validate(), Ok(()));
    assert_eq!(reco(&[Tovak]).validate(), Ok(()));
}

// C1 — MKUE p. 3.
#[test]
fn two_players_each_get_own_deck_and_hand() {
    let (_, state) = start(&[Arythea, Tovak]);
    for (player, hero) in [(A, Arythea), (B, Tovak)] {
        assert_eq!(state.hero(player), Some(hero));
        assert_eq!(state.hand(player).len(), 5);
        assert_eq!(state.hand(player).len() + state.deck(player).len(), 16);
        let mut cards: Vec<DeedCard> = state
            .hand(player)
            .iter()
            .chain(state.deck(player))
            .map(|card| card.card())
            .collect();
        let mut expected: Vec<DeedCard> = hero
            .starting_deck()
            .iter()
            .map(|card| card.card())
            .collect();
        cards.sort();
        expected.sort();
        assert_eq!(cards, expected);
        assert_eq!(state.figure(player), Some(Hex::ORIGIN));
    }
    assert_eq!(state.turn_order(), [A, B]);
    assert!(state.dummy().is_none());
}

// C2 — MKUE p. 3 ; p. 4, 2.c.
#[test]
fn source_and_unit_offer_grow_with_players() {
    for heroes in [
        &[Arythea, Tovak][..],
        &[Arythea, Tovak, Goldyx],
        &[Arythea, Tovak, Goldyx, Norowas],
    ] {
        let (_, state) = start(heroes);
        let units = state
            .offer(Offer::Units)
            .iter()
            .filter(|card| card.unit().is_some())
            .count();
        assert_eq!(state.source().len(), heroes.len() + 2, "{heroes:?}");
        assert_eq!(units, heroes.len() + 2, "{heroes:?}");
    }
}

// C3 — MKUE p. 18.
#[test]
fn first_reconnaissance_size_follows_player_count() {
    for (heroes, countryside) in [
        (&[Arythea, Tovak][..], 8),
        (&[Arythea, Tovak, Goldyx], 9),
        (&[Arythea, Tovak, Goldyx, Norowas], 11),
    ] {
        let (events, state) = start(heroes);
        let deck = events
            .iter()
            .find_map(|event| match event {
                Event::TileDeckFormed { order } => Some(order.len()),
                _ => None,
            })
            .expect("pioche de tuiles");
        assert_eq!(deck, countryside + 3, "{heroes:?}");
        assert_eq!(state.scenario().map(|s| s.rounds()), Some(3));
    }
}

// C4 — MKUE p. 3 ; p. 16 (D2) : 11 jetons, moins les deux interactives (la compétitive n'est pas
// dans le contenu), soit 9.
#[test]
fn each_player_has_nine_skills_without_interactive() {
    let (_, state) = start(&[Arythea, Tovak, Goldyx, Norowas]);
    for (player, hero) in [(A, Arythea), (B, Tovak), (C, Goldyx), (D, Norowas)] {
        let pile = state.skill_pile(player);
        assert_eq!(pile.len(), 9, "{hero:?}");
        assert!(pile.iter().all(|skill| skill.hero() == hero));
        assert!(pile.iter().all(|skill| !skill.definition().cooperative));
    }
}

// C5 — MKUE p. 4, 3.a : Gloire égale, le dernier à avoir choisi son héros choisit le premier.
#[test]
fn first_round_last_hero_picks_tactic_first() {
    let (_, state) = start(&[Arythea, Tovak, Goldyx]);
    assert_eq!(picker(&state), C);
    let state = choose(&state, &[EarlyBird]);
    assert_eq!(picker(&state), B);
    let state = choose(&state, &[Planning]);
    assert_eq!(picker(&state), A);
}

// C6 — MKUE p. 4, 3.a : la plus faible Gloire d'abord, l'égalité au plus bas dans l'ordre du tour.
#[test]
fn lowest_fame_picks_tactic_first() {
    let (_, state) = start(&[Arythea, Tovak, Goldyx]);
    let state = apply(state, &Event::FameGained { player: B, fame: 3 });
    assert_eq!(picker(&state), C);
    let state = choose(&state, &[EarlyBird]);
    assert_eq!(picker(&state), A);
    let state = choose(&state, &[Planning]);
    assert_eq!(picker(&state), B);
}

/// Trois joueurs, tactiques 5 (C), 1 (B), 4 (A) : l'ordre du tour devient B, A, C.
fn three_players_in_play() -> (Vec<Event>, GameState) {
    let (_, state) = start(&[Arythea, Tovak, Goldyx]);
    let state = choose(&state, &[GreatStart, EarlyBird]);
    let events = events_of(&state, &Action::ChooseTactic { tactic: Planning });
    let after = events.iter().fold(state, apply);
    (events, after)
}

// C7 — MKUE p. 4, 3.c.
#[test]
fn round_order_follows_tactic_numbers() {
    let (events, state) = three_players_in_play();
    let order = vec![B, A, C];
    assert!(events.contains(&Event::RoundOrderSet {
        order: order.clone()
    }));
    assert_eq!(
        events.last(),
        Some(&Event::TurnStarted { player: B, turn: 1 })
    );
    assert_eq!(state.turn_order(), order);
    assert_eq!(picker(&state), B);
}

// C9 — MKUE p. 4, 4.a.
#[test]
fn turns_follow_round_order_and_wrap() {
    let (_, state) = three_players_in_play();
    let state = end_turn(&state);
    assert_eq!(picker(&state), A);
    let state = end_turn(&state);
    assert_eq!(picker(&state), C);
    let state = end_turn(&state);
    assert_eq!(picker(&state), B);
}

// C10 — carte *The Right Moment* (Jour 6).
#[test]
fn right_moment_gives_extra_turn_then_order_resumes() {
    let (_, state) = start(&[Arythea, Tovak]);
    let state = choose(&state, &[TheRightMoment, EarlyBird]);
    assert_eq!(state.turn_order(), [A, B]);
    let state = end_turn(&state);
    assert_eq!(picker(&state), B);
    let state = act(&state, Action::AnnounceRightMoment);
    let state = end_turn(&state);
    assert_eq!(picker(&state), B);
    let state = end_turn(&state);
    assert_eq!(picker(&state), A);
}

// L3.
#[test]
fn action_out_of_turn_refused() {
    let (_, state) = three_players_in_play();
    let action = legal_actions(&state, B)
        .into_iter()
        .next()
        .expect("B a une action");
    assert_eq!(
        decide(&state, A, &action, &mut GameRngs::new(0)),
        Err(ActionError::WrongPlayer { player: A })
    );
    assert!(legal_actions(&state, A).is_empty());
}

// L4.
#[test]
fn tactic_out_of_order_refused() {
    let (_, state) = start(&[Arythea, Tovak, Goldyx]);
    assert_eq!(
        decide(
            &state,
            A,
            &Action::ChooseTactic { tactic: EarlyBird },
            &mut GameRngs::new(0)
        ),
        Err(ActionError::WrongPlayer { player: A })
    );
}
