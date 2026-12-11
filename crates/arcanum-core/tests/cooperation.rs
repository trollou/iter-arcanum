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
use arcanum_core::{BasicColor, CardPlay, Columns, GameContent, Reputation, Tactic, TurnSeat};
use arcanum_core::legal_actions;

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

// --- Tactiques et ordre du tour ---

/// Le joueur dont c'est le tour joue des cartes de côté jusqu'à pouvoir finir son tour, et le
/// finit : les événements de la fin, et l'état après eux.
fn end_turn_events(state: &GameState) -> (Vec<Event>, GameState) {
    let mut state = state.clone();
    loop {
        let legal = legal_actions(&state, picker(&state));
        if let Some(end) = legal
            .iter()
            .find(|action| matches!(action, Action::EndTurn { .. }))
        {
            let events = events_of(&state, end);
            let after = events.iter().fold(state, apply);
            return (events, after);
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

fn end_turn(state: &GameState) -> GameState {
    end_turn_events(state).1
}

/// `player` prend `tactic`, et passe le choix qui suit Faux départ sans défausser.
fn take(state: &GameState, player: PlayerId, tactic: Tactic) -> GameState {
    assert_eq!(picker(state), player, "{tactic:?}");
    let state = act(state, Action::ChooseTactic { tactic });
    if tactic == Tactic::Rethink {
        act(&state, Action::RethinkDiscard { cards: Vec::new() })
    } else {
        state
    }
}

/// Coopération totale à 3, le fantôme avec `dummy` (posée) : Max, Sam puis Léa choisissent (même
/// Gloire, le plus bas dans l'ordre du tour d'abord) `max`, `sam` et `lea`.
fn ordered(dummy: Tactic, lea: Tactic, max: Tactic, sam: Tactic) -> (Vec<Event>, GameState) {
    let (_, state) = start(Scenario::full_cooperation(), 3);
    let state = apply(state, &Event::DummyTacticDrawn { tactic: dummy });
    let state = take(&state, MAX, max);
    let state = take(&state, SAM, sam);
    let events = events_of(&state, &Action::ChooseTactic { tactic: lea });
    let after = events.iter().fold(state, apply);
    (events, after)
}

/// C8 : le fantôme Planification (4), Léa Lève-tôt (1), Max Faux départ (2), Sam Départ
/// flamboyant (5).
fn c8() -> (Vec<Event>, GameState) {
    ordered(
        Tactic::Planning,
        Tactic::EarlyBird,
        Tactic::Rethink,
        Tactic::GreatStart,
    )
}

// C7 — MKUE p. 20, *Special Rules* ; Compendium, *Scenarios* Q8 : le fantôme tire d'abord.
#[test]
fn dummy_draws_its_tactic_first() {
    let (events, state) = start(Scenario::full_cooperation(), 3);
    let drawn = events
        .iter()
        .position(|event| matches!(event, Event::DummyTacticDrawn { .. }))
        .expect("le fantôme tire sa tactique à la mise en place");
    assert!(
        !events[..drawn]
            .iter()
            .any(|event| matches!(event, Event::TacticChosen { .. }))
    );
    let dummy = state
        .dummy()
        .and_then(|dummy| dummy.tactic())
        .expect("tactique du fantôme");
    // Même Gloire : le plus bas dans l'ordre du tour choisit d'abord (MKUE p. 4, 3.a).
    assert_eq!(picker(&state), MAX);
    let legal = legal_actions(&state, MAX);
    assert!(!legal.contains(&Action::ChooseTactic { tactic: dummy }));
    assert_eq!(
        legal
            .iter()
            .filter(|action| matches!(action, Action::ChooseTactic { .. }))
            .count(),
        5
    );
    // Le choix d'un joueur ne fait plus tirer le fantôme.
    let tactic = Tactic::of(arcanum_core::TimeOfDay::Day)
        .find(|&tactic| tactic != dummy && tactic != Tactic::Rethink)
        .expect("une tactique libre");
    let chosen = events_of(&state, &Action::ChooseTactic { tactic });
    assert!(
        !chosen
            .iter()
            .any(|event| matches!(event, Event::DummyTacticDrawn { .. }))
    );
}

// C8 — MKUE p. 4, 3.c ; p. 15 : le fantôme joue à sa place, entre Max et Sam.
#[test]
fn dummy_plays_at_its_place_in_turn_order() {
    let (events, state) = c8();
    assert!(events.contains(&Event::RoundOrderSet {
        order: vec![LEA, MAX, SAM],
    }));
    assert_eq!(
        state.turn_seats(),
        vec![
            TurnSeat::Player(LEA),
            TurnSeat::Player(MAX),
            TurnSeat::Dummy,
            TurnSeat::Player(SAM),
        ]
    );
    assert_eq!(picker(&state), LEA);
    let (events, state) = end_turn_events(&state);
    assert!(!events.iter().any(|event| matches!(event, Event::DummyTurnPlayed { .. })));
    assert_eq!(picker(&state), MAX);
    let (events, state) = end_turn_events(&state);
    let dummy = events
        .iter()
        .position(|event| matches!(event, Event::DummyTurnPlayed { .. }))
        .expect("le fantôme joue après Max");
    let sam = events
        .iter()
        .position(|event| matches!(event, Event::TurnStarted { player, .. } if *player == SAM))
        .expect("puis le tour de Sam");
    assert!(dummy < sam);
    assert_eq!(picker(&state), SAM);
    // Sam fini, Léa rejoue sans tour du fantôme entre eux.
    let (events, state) = end_turn_events(&state);
    assert!(!events.iter().any(|event| matches!(event, Event::DummyTurnPlayed { .. })));
    assert_eq!(picker(&state), LEA);
}

// C8 bis — MKUE p. 4, 3.c : la plus petite tactique au fantôme, il joue avant le premier joueur.
#[test]
fn dummy_with_lowest_tactic_plays_first() {
    let (events, state) = ordered(
        Tactic::EarlyBird,
        Tactic::Planning,
        Tactic::Rethink,
        Tactic::GreatStart,
    );
    assert_eq!(state.turn_seats()[0], TurnSeat::Dummy);
    let dummy = events
        .iter()
        .position(|event| matches!(event, Event::DummyTurnPlayed { .. }))
        .expect("le fantôme joue en premier");
    let max = events
        .iter()
        .position(|event| matches!(event, Event::TurnStarted { player, turn: 1 } if *player == MAX))
        .expect("puis Max");
    assert!(dummy < max);
}

// L5 — carte *The Right Moment* (« juste après celui-ci ») ; spec 061 : le tour de plus de Sam,
// dernier avant le fantôme (premier de l'ordre), passe avant le tour du fantôme.
#[test]
fn right_moment_turn_comes_before_dummy() {
    let (_, state) = ordered(
        Tactic::EarlyBird,
        Tactic::Planning,
        Tactic::Rethink,
        Tactic::TheRightMoment,
    );
    assert_eq!(picker(&state), MAX);
    let state = end_turn(&end_turn(&state));
    assert_eq!(picker(&state), SAM);
    let state = act(&state, Action::AnnounceRightMoment);
    let (events, state) = end_turn_events(&state);
    assert!(!events.iter().any(|event| matches!(event, Event::DummyTurnPlayed { .. })));
    assert_eq!(picker(&state), SAM);
    let (events, state) = end_turn_events(&state);
    assert!(events.iter().any(|event| matches!(event, Event::DummyTurnPlayed { .. })));
    assert_eq!(picker(&state), MAX);
}
