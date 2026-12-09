//! Scénarios de la spec #193 : Conquête éclair et Conquête totale, de 2 à 4 joueurs. Tests à état
//! posé, comme `conquete_en_solitaire.rs` : la mise en place sur une graine fixe, le reste sur des
//! états construits événement par événement.

use arcanum_core::{
    Action, AdvancedActionSet, CardPlay, CityLevels, CityRule, CommonCard, ConfigError,
    CountrysideOrder, DummyHeroChoice, DummyRule, Event, FinalScoring, GameConfig, GameRngs,
    GameState, Hero, MapShape, Offer, PlayerId, Scenario, ScenarioEnd, ScenarioId, SpellSet,
    Tactic, TacticOrder, TacticRemoval, TacticRule, TileDeckRecipe, TileId, TileKind, apply,
    decide, legal_actions, new_game, pending_decision,
};
use arcanum_core::{Columns, Reputation};

use Hero::*;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);

const HEROES: [Hero; 4] = [Arythea, Tovak, Goldyx, Norowas];

fn config(scenario: Scenario, players: usize) -> GameConfig {
    GameConfig {
        heroes: HEROES[..players].to_vec(),
        ..GameConfig::solo(7, scenario, Arythea)
    }
}

/// Les événements de la mise en place et l'état qui en sort.
fn start(scenario: Scenario, players: usize) -> (Vec<Event>, GameState) {
    let config = config(scenario, players);
    let events = new_game(&config, &mut config.rngs());
    let state = events.iter().fold(GameState::default(), apply);
    (events, state)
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

/// Chacun prend la première tactique offerte sans choix à faire ensuite, dans l'ordre du choix.
fn choose_tactics(state: &GameState) -> GameState {
    let mut state = state.clone();
    while let Some(choice) = pending_decision(&state).and_then(|decision| {
        legal_actions(&state, decision.player)
            .into_iter()
            .find(|action| {
                matches!(
                    action,
                    Action::ChooseTactic {
                        tactic: Tactic::EarlyBird | Tactic::Planning | Tactic::GreatStart
                    }
                )
            })
    }) {
        state = act(&state, choice);
    }
    state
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

/// État posé : le deck de `player` passé dans sa main.
fn empty_deck(state: &GameState, player: PlayerId) -> GameState {
    let deck = state.deck(player).to_vec();
    deck.into_iter().fold(state.clone(), |state, card| {
        apply(state, &Event::CardDrawn { player, card })
    })
}

/// Le joueur dont c'est le tour, deck vide, annonce la fin de la manche.
fn announce(state: &GameState) -> GameState {
    act(
        &empty_deck(state, picker(state)),
        Action::AnnounceEndOfRound,
    )
}

/// Finit la manche : le joueur dont c'est le tour annonce, les autres jouent leur dernier tour.
fn finish_round(state: &GameState) -> GameState {
    let round = state.round();
    let mut state = announce(state);
    while state.round() == round && state.game_end().is_none() {
        state = end_turn(&state);
    }
    state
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

// --- Mise en place ---

// C1 — MKUE p. 19, *Blitz Conquest*.
#[test]
fn blitz_conquest_for_two_players() {
    assert_eq!(
        Scenario::of(ScenarioId::BlitzConquest),
        Scenario::blitz_conquest()
    );
    let (events, state) = start(Scenario::blitz_conquest(), 2);
    let scenario = played(&state);
    assert_eq!(scenario.id(), ScenarioId::BlitzConquest);
    assert_eq!(scenario.shape(), MapShape::StandardWedge);
    assert_eq!(
        scenario.tile_deck(),
        TileDeckRecipe {
            countryside: 6,
            countryside_order: CountrysideOrder::Random,
            core_city: 2,
            core_non_city: 1,
        }
    );
    assert_eq!(tile_counts(&events), (6, 2, 1));
    assert!(events.contains(&Event::TilePlaced {
        tile: TileId::StartingA,
        position: arcanum_core::TilePosition::ORIGIN,
    }));
    assert_eq!(scenario.rounds(), 4);
    assert_eq!(
        scenario.cities(),
        CityRule::Levels(CityLevels::new(&[3]).expect("niveaux valides"))
    );
    assert!(scenario.elite_units());
    assert_eq!(scenario.advanced_actions(), AdvancedActionSet::All);
    assert_eq!(scenario.spells(), SpellSet::WithoutCompetitive);
    assert_eq!(
        scenario.tactics(),
        TacticRule::Chosen {
            order: TacticOrder::LowestFame,
            removal: TacticRemoval::NoneRemoved,
        }
    );
    assert_eq!(scenario.dummy(), DummyRule::None);
    assert!(state.dummy().is_none());
    assert_eq!(scenario.scoring(), FinalScoring::CompetitiveConquest);
    assert_eq!(scenario.end(), ScenarioEnd::AllCitiesConquered);
}

// C2 — MKUE p. 19 ; p. 14.
#[test]
fn blitz_conquest_map_by_player_count() {
    let (events, state) = start(Scenario::blitz_conquest(), 3);
    assert_eq!(played(&state).shape(), MapShape::StandardWedge);
    assert_eq!(tile_counts(&events), (7, 3, 2));
    let (events, state) = start(Scenario::blitz_conquest(), 4);
    assert_eq!(played(&state).shape(), MapShape::Open(Columns::Four));
    assert_eq!(tile_counts(&events), (9, 4, 3));
    assert!(events.contains(&Event::TilePlaced {
        tile: TileId::StartingB,
        position: arcanum_core::TilePosition::ORIGIN,
    }));
    assert_eq!(revealed_tiles(&events), 3);
}

// C3 — MKUE p. 19, *Full Conquest*.
#[test]
fn full_conquest_map_by_player_count() {
    assert_eq!(
        Scenario::of(ScenarioId::FullConquest),
        Scenario::full_conquest()
    );
    for (players, countryside, shape) in [
        (2, 8, MapShape::StandardWedge),
        (3, 9, MapShape::StandardWedge),
        (4, 11, MapShape::Open(Columns::Five)),
    ] {
        let (events, state) = start(Scenario::full_conquest(), players);
        let scenario = played(&state);
        assert_eq!(scenario.id(), ScenarioId::FullConquest);
        assert_eq!(scenario.shape(), shape, "{players} joueurs");
        assert_eq!(
            tile_counts(&events),
            (countryside, players, players - 1),
            "{players} joueurs"
        );
        assert_eq!(scenario.rounds(), 6);
        assert_eq!(
            scenario.cities(),
            CityRule::Levels(CityLevels::new(&[4]).expect("niveaux valides"))
        );
        assert_eq!(scenario.scoring(), FinalScoring::CompetitiveConquest);
        assert_eq!(scenario.end(), ScenarioEnd::AllCitiesConquered);
        assert_eq!(scenario.dummy(), DummyRule::None);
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
                    offer: Offer::Units,
                    card: CommonCard::Unit(_),
                }
            )
        })
        .count()
}

/// Les unités de l'offre, sans l'action avancée d'un monastère (spec 041).
fn units_offered(state: &GameState) -> usize {
    state
        .offer(Offer::Units)
        .iter()
        .filter(|card| matches!(card, CommonCard::Unit(_)))
        .count()
}

// C4 — MKUE p. 19 ; FAQ p1 ; Compendium, *Setup* S1.
#[test]
fn blitz_adds_a_die_and_a_unit() {
    for (scenario, expected) in [
        (Scenario::blitz_conquest(), 6),
        (Scenario::full_conquest(), 5),
    ] {
        let (events, state) = start(scenario, 3);
        assert_eq!(source_dice(&events), Some(expected), "{:?}", scenario.id());
        assert_eq!(units_dealt(&events), expected, "{:?}", scenario.id());
        let state = finish_round(&choose_tactics(&state));
        assert_eq!(state.round(), 2);
        assert_eq!(state.source().len(), expected, "{:?}", scenario.id());
        assert_eq!(units_offered(&state), expected, "{:?}", scenario.id());
    }
}

// C5 — MKUE p. 19, *Special Rules* ; p. 3.
#[test]
fn blitz_starting_fame_and_reputation() {
    let (_, state) = start(Scenario::blitz_conquest(), 2);
    for player in [A, B] {
        assert_eq!(state.fame(player), 1);
        assert_eq!(state.level(player), 1);
        assert_eq!(state.reputation(player), Reputation::new(2));
        // Dans un village, +1 d'influence à l'interaction (`reputation.ron`).
        assert_eq!(state.reputation_bonus(player), Some(1));
    }
}

#[test]
fn full_conquest_starts_at_zero() {
    let (_, state) = start(Scenario::full_conquest(), 2);
    for player in [A, B] {
        assert_eq!(state.fame(player), 0);
        assert_eq!(state.reputation(player), Reputation::new(0));
    }
}

// L1 — MKUE p. 19 : de 2 à 4 joueurs.
#[test]
fn conquest_refuses_one_player() {
    for scenario in [Scenario::blitz_conquest(), Scenario::full_conquest()] {
        assert_eq!(
            config(scenario, 1).validate(),
            Err(ConfigError::NeedsSeveralPlayers)
        );
        for players in 2..=4 {
            assert_eq!(config(scenario, players).validate(), Ok(()));
        }
        // Pas de joueur fantôme à plusieurs.
        let dummy = GameConfig {
            dummy_hero: DummyHeroChoice::Hero(Goldyx),
            ..config(scenario, 2)
        };
        assert!(dummy.validate().is_err());
    }
    let _ = C;
}
