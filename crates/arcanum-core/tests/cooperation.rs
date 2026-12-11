//! Scénarios de la spec #198 : Coopération totale et Coopération éclair, à 2 ou 3 joueurs avec le
//! joueur fantôme. Tests à état posé, comme `conquetes.rs` : la mise en place sur une graine fixe,
//! le reste sur des états construits événement par événement.
//!
//! Joueurs des exemples : Léa (Arythea, `LEA`), Sam (Tovak, `SAM`), Max (Goldyx, `MAX`) ; le
//! fantôme est Norowas.

use arcanum_core::{
    Action, AdvancedActionSet, CityLevels, CityRule, ConfigError, CountrysideOrder,
    DummyHeroChoice, DummyRule, Event, FinalScoring, GameConfig, GameRngs, GameState, Hero,
    MapShape, PlayerId, Scenario, ScenarioEnd, ScenarioId, SpellSet, TacticOrder, TacticRemoval,
    TacticRule, TileDeckRecipe, TileId, TileKind, apply, decide, new_game, pending_decision,
};
use arcanum_core::{BasicColor, Columns, GameContent, Reputation};

use Hero::*;

const LEA: PlayerId = PlayerId(0);
const SAM: PlayerId = PlayerId(1);
const MAX: PlayerId = PlayerId(2);

const HEROES: [Hero; 3] = [Arythea, Tovak, Goldyx];

fn config(scenario: Scenario, players: usize, seed: u64) -> GameConfig {
    GameConfig {
        heroes: HEROES[..players].to_vec(),
        ..GameConfig::solo(seed, scenario, Arythea)
    }
}

/// Les événements de la mise en place et l'état qui en sort.
fn start_with(config: &GameConfig) -> (Vec<Event>, GameState) {
    let events = new_game(config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    (events, state)
}

fn start(scenario: Scenario, players: usize) -> (Vec<Event>, GameState) {
    start_with(&config(scenario, players, 7))
}

/// Le joueur qui doit choisir.
#[allow(dead_code)]
fn picker(state: &GameState) -> PlayerId {
    pending_decision(state).expect("une décision attend").player
}

#[allow(dead_code)]
fn events_of(state: &GameState, action: &Action) -> Vec<Event> {
    decide(state, picker(state), action, &mut GameRngs::new(0))
        .unwrap_or_else(|error| panic!("{action:?} doit être légale : {error:?}"))
}

#[allow(dead_code)]
fn act(state: &GameState, action: Action) -> GameState {
    events_of(state, &action).iter().fold(state.clone(), apply)
}

fn tile_deck(events: &[Event]) -> Vec<TileId> {
    events
        .iter()
        .find_map(|event| match event {
            Event::TileDeckFormed { order } => Some(order.clone()),
            _ => None,
        })
        .expect("pioche de tuiles formée")
}

/// Tuiles de campagne, royaume de cité et royaume sans cité de la pioche de la mise en place.
fn tile_counts(events: &[Event]) -> (usize, usize, usize) {
    let tiles = tile_deck(events);
    let count = |wanted: fn(&TileId) -> bool| tiles.iter().filter(|tile| wanted(tile)).count();
    (
        count(|tile| tile.kind() == TileKind::Countryside),
        count(|tile| tile.kind() == TileKind::Core && tile.is_city()),
        count(|tile| tile.kind() == TileKind::Core && !tile.is_city()),
    )
}

fn revealed_tiles(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::TileRevealed { .. }))
        .count()
}

/// Le scénario tel que la partie le joue (après `for_players`).
fn played(state: &GameState) -> Scenario {
    *state.scenario().expect("un scénario")
}

fn levels(levels: &[u8]) -> CityRule {
    CityRule::Levels(CityLevels::new(levels).expect("niveaux valides"))
}

// --- Mise en place ---

// C1 — MKUE p. 20, *Full Cooperation* ; p. 14, *Fully Open Map*.
#[test]
fn full_cooperation_for_two_players() {
    assert_eq!(
        Scenario::of(ScenarioId::FullCooperation),
        Scenario::full_cooperation()
    );
    let (events, state) = start(Scenario::full_cooperation(), 2);
    let scenario = played(&state);
    assert_eq!(scenario.id(), ScenarioId::FullCooperation);
    assert_eq!(scenario.shape(), MapShape::Open(Columns::Five));
    assert_eq!(
        scenario.tile_deck(),
        TileDeckRecipe {
            countryside: 8,
            countryside_order: CountrysideOrder::Random,
            core_city: 3,
            core_non_city: 2,
        }
    );
    assert_eq!(tile_counts(&events), (8, 3, 2));
    assert!(events.contains(&Event::TilePlaced {
        tile: TileId::StartingB,
        position: arcanum_core::TilePosition::ORIGIN,
    }));
    assert_eq!(revealed_tiles(&events), 3);
    assert_eq!(scenario.rounds(), 6);
    assert_eq!(scenario.cities(), levels(&[5, 5, 8]));
    assert!(scenario.elite_units());
    assert_eq!(scenario.advanced_actions(), AdvancedActionSet::All);
    assert_eq!(scenario.spells(), SpellSet::WithoutCompetitive);
    assert_eq!(
        scenario.tactics(),
        TacticRule::Chosen {
            order: TacticOrder::DummyFirst,
            removal: TacticRemoval::OneByTeam,
        }
    );
    assert_eq!(scenario.dummy(), DummyRule::Standard);
    assert!(state.dummy().is_some());
    assert!(scenario.team());
    assert!(!scenario.player_combat());
    assert_eq!(scenario.scoring(), FinalScoring::Cooperative);
    assert_eq!(scenario.end(), ScenarioEnd::AllCitiesConquered);
}

// C2 — MKUE p. 20.
#[test]
fn full_cooperation_for_three_players() {
    let (events, state) = start(Scenario::full_cooperation(), 3);
    let scenario = played(&state);
    assert_eq!(scenario.shape(), MapShape::Open(Columns::Five));
    assert_eq!(tile_counts(&events), (10, 4, 3));
    assert_eq!(scenario.cities(), levels(&[5, 5, 5, 11]));
    assert_eq!(scenario.rounds(), 6);
}

// C3 — MKUE p. 20, *Blitz Cooperation*.
#[test]
fn blitz_cooperation_map_by_player_count() {
    assert_eq!(
        Scenario::of(ScenarioId::BlitzCooperation),
        Scenario::blitz_cooperation()
    );
    for (players, counts, cities) in [(2, (7, 2, 1), &[5, 8][..]), (3, (8, 3, 2), &[5, 8, 11])] {
        let (events, state) = start(Scenario::blitz_cooperation(), players);
        let scenario = played(&state);
        assert_eq!(scenario.id(), ScenarioId::BlitzCooperation);
        assert_eq!(scenario.shape(), MapShape::Open(Columns::Five));
        assert_eq!(tile_counts(&events), counts, "{players} joueurs");
        assert_eq!(scenario.cities(), levels(cities), "{players} joueurs");
        assert_eq!(scenario.rounds(), 4);
        assert_eq!(scenario.scoring(), FinalScoring::Cooperative);
        assert!(scenario.team());
    }
}

fn source_dice(events: &[Event]) -> Option<usize> {
    events.iter().find_map(|event| match event {
        Event::SourceRolled { dice } => Some(dice.len()),
        _ => None,
    })
}

fn units_dealt(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::OfferCardDealt {
                    offer: arcanum_core::Offer::Units,
                    card: arcanum_core::CommonCard::Unit(_),
                }
            )
        })
        .count()
}

// C4 — MKUE p. 20 ; p. 15, *Note* ; FAQ p1 : le fantôme ne compte ni pour les dés ni pour l'offre.
#[test]
fn cooperation_dice_units_and_starting_values() {
    let (events, state) = start(Scenario::blitz_cooperation(), 2);
    assert_eq!(source_dice(&events), Some(5));
    assert_eq!(units_dealt(&events), 5);
    for player in [LEA, SAM] {
        assert_eq!(state.fame(player), 1);
        assert_eq!(state.reputation(player), Reputation::new(2));
    }
    let (events, state) = start(Scenario::full_cooperation(), 2);
    assert_eq!(source_dice(&events), Some(4));
    assert_eq!(units_dealt(&events), 4);
    for player in [LEA, SAM] {
        assert_eq!(state.fame(player), 0);
        assert_eq!(state.reputation(player), Reputation::new(0));
    }
}

// C5 — MKUE p. 15, *At the start of the game*.
#[test]
fn dummy_hero_is_a_free_hero() {
    let mut seen = Vec::new();
    for seed in 0..12 {
        let (_, state) = start_with(&config(Scenario::full_cooperation(), 2, seed));
        let dummy = state.dummy().expect("un fantôme");
        assert!(matches!(dummy.hero(), Goldyx | Norowas), "graine {seed}");
        let crystals = GameContent::embedded().dummy_crystals(dummy.hero());
        for color in BasicColor::ALL {
            let expected = crystals.iter().filter(|&&held| held == color).count();
            assert_eq!(usize::from(dummy.crystals(color)), expected);
        }
        assert_eq!(dummy.deck().len(), 16);
        seen.push(dummy.hero());
    }
    assert!(seen.contains(&Goldyx) && seen.contains(&Norowas));
    let (_, state) = start(Scenario::full_cooperation(), 3);
    assert_eq!(state.dummy().map(|dummy| dummy.hero()), Some(Norowas));
    // D5 : le héros choisi dans les Options parmi les héros libres.
    let chosen = GameConfig {
        dummy_hero: DummyHeroChoice::Hero(Norowas),
        ..config(Scenario::full_cooperation(), 2, 3)
    };
    assert_eq!(chosen.validate(), Ok(()));
    let (_, state) = start_with(&chosen);
    assert_eq!(state.dummy().map(|dummy| dummy.hero()), Some(Norowas));
}

// C6 — Compendium, *Dummy Player* S1 ; D2.
#[test]
fn cooperative_dummy_has_no_skills() {
    let (_, state) = start(Scenario::full_cooperation(), 3);
    assert!(state.dummy().expect("un fantôme").skills().is_empty());
    for player in [LEA, SAM, MAX] {
        assert_eq!(state.skill_pile(player).len(), 9);
    }
}

// L1 — MKUE p. 20, *Players: 2 or 3* ; D1.
#[test]
fn cooperation_refuses_one_or_four_players() {
    for scenario in [Scenario::full_cooperation(), Scenario::blitz_cooperation()] {
        for players in [1, 4] {
            let config = GameConfig {
                heroes: [Arythea, Tovak, Goldyx, Norowas][..players].to_vec(),
                ..config(scenario, 1, 7)
            };
            assert_eq!(
                config.validate(),
                Err(ConfigError::CooperativePlayerCount),
                "{players} joueurs"
            );
        }
        for players in 2..=3 {
            assert_eq!(config(scenario, players, 7).validate(), Ok(()));
        }
    }
}

// L2 — spec 061 : le héros du fantôme ne peut être celui d'un joueur.
#[test]
fn cooperation_refuses_a_player_hero_for_the_dummy() {
    let taken = GameConfig {
        dummy_hero: DummyHeroChoice::Hero(Tovak),
        ..config(Scenario::full_cooperation(), 2, 7)
    };
    assert_eq!(taken.validate(), Err(ConfigError::DummyHeroIsPlayerHero));
}
