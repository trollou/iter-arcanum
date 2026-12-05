//! Scénarios de la spec #191 : partie de 2 à 4 joueurs humains (Première reconnaissance).

use arcanum_core::{
    ConfigError, DeedCard, DummyHeroChoice, Event, GameConfig, GameState, Hero, Hex, Offer,
    PlayerId, Scenario, apply, new_game,
};

use Hero::*;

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
