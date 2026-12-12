//! Scénarios de la spec #198 : Coopération totale et Coopération éclair, à 2 ou 3 joueurs avec le
//! joueur fantôme. Tests à état posé, comme `conquetes.rs` : la mise en place sur une graine fixe,
//! le reste sur des états construits événement par événement.
//!
//! Joueurs des exemples : Léa (Arythea, `LEA`), Sam (Tovak, `SAM`), Max (Goldyx, `MAX`) ; le
//! fantôme est Norowas.

use arcanum_core::{
    Achievement, AdvancedAction, CardId, CityState, ConquestLine, DeedCard, GameEndReason,
    Standings, TacticSlot, TeamScore, final_standings,
};
use arcanum_core::{
    Action, AdvancedActionSet, CityLevels, CityRule, ConfigError, CountrysideOrder,
    DummyHeroChoice, DummyRule, Event, FinalScoring, GameConfig, GameRngs, GameState, Hero,
    MapShape, PlayerId, Scenario, ScenarioEnd, ScenarioId, SpellSet, TacticOrder, TacticRemoval,
    TacticRule, TileDeckRecipe, TileId, TileKind, apply, decide, new_game, pending_decision,
};
use arcanum_core::{BasicColor, CardPlay, Columns, GameContent, Reputation, Tactic, TurnSeat};
use arcanum_core::{Feature, Hex, Site, TilePosition, legal_actions};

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
        // Une carte de côté, sinon le choix d'une tactique avant le tour (Provisions…).
        let next = legal
            .iter()
            .find(|action| {
                matches!(
                    action,
                    Action::PlayCard {
                        play: CardPlay::Sideways(_),
                        ..
                    }
                )
            })
            .or_else(|| {
                legal.iter().find(|action| {
                    matches!(
                        action,
                        Action::SparingPower { .. } | Action::DeclineLongNight
                    )
                })
            })
            .unwrap_or_else(|| panic!("une carte à jouer de côté : {legal:?}"))
            .clone();
        state = act(&state, next);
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
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::DummyTurnPlayed { .. }))
    );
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
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::DummyTurnPlayed { .. }))
    );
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
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::DummyTurnPlayed { .. }))
    );
    assert_eq!(picker(&state), SAM);
    let (events, state) = end_turn_events(&state);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::DummyTurnPlayed { .. }))
    );
    assert_eq!(picker(&state), MAX);
}

// --- Retrait de tactique par l'équipe ---

/// Chacun prend la première tactique offerte, dans l'ordre du choix, et fait le choix qui la
/// suit au plus simple (Faux départ sans défausse, le premier dé, la première carte).
fn choose_tactics(state: &GameState) -> GameState {
    let mut state = state.clone();
    while let Some(choice) = pending_decision(&state).and_then(|decision| {
        legal_actions(&state, decision.player)
            .into_iter()
            .find(|action| match action {
                Action::RethinkDiscard { cards } => cards.is_empty(),
                Action::ChooseTactic { .. }
                | Action::StealDie { .. }
                | Action::PrepareCard { .. } => true,
                _ => false,
            })
    }) {
        state = act(&state, choice);
    }
    state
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

/// Finit la manche : le joueur dont c'est le tour annonce, les autres jouent leur dernier tour ;
/// s'arrête au retrait en attente, à la manche suivante ou à la fin de la partie.
fn finish_round(state: &GameState) -> GameState {
    let round = state.round();
    let mut state = announce(state);
    while state.round() == round && state.game_end().is_none() && !state.is_round_over() {
        state = end_turn(&state);
    }
    state
}

fn remove(tactic: Tactic) -> Action {
    Action::RemoveTactic { tactic }
}

// C9 — MKUE p. 20, *Special Rules* ; Compendium, *Scenarios* Q8 ; D3.
#[test]
fn round_end_waits_for_team_removal() {
    let state = finish_round(&c8().1);
    assert!(state.is_round_over());
    assert_eq!(state.round(), 1);
    let mut candidates = state.team_removal().to_vec();
    candidates.sort();
    assert_eq!(
        candidates,
        [Tactic::EarlyBird, Tactic::Rethink, Tactic::GreatStart]
    );
    // D3 : la plus faible Gloire, à égalité le plus bas dans l'ordre du tour (Léa, Max, Sam).
    assert_eq!(picker(&state), SAM);
    // L4 : rien d'autre n'est légal.
    let mut legal = legal_actions(&state, SAM);
    legal.sort_by_key(|action| format!("{action:?}"));
    let mut expected = vec![
        remove(Tactic::EarlyBird),
        remove(Tactic::Rethink),
        remove(Tactic::GreatStart),
    ];
    expected.sort_by_key(|action| format!("{action:?}"));
    assert_eq!(legal, expected);
    assert!(
        decide(
            &state,
            LEA,
            &remove(Tactic::EarlyBird),
            &mut GameRngs::new(0)
        )
        .is_err()
    );
    let events = events_of(&state, &remove(Tactic::EarlyBird));
    let removed = events
        .iter()
        .position(|event| {
            *event
                == Event::TacticRemovedByTeam {
                    tactic: Tactic::EarlyBird,
                }
        })
        .expect("le retrait");
    let started = events
        .iter()
        .position(|event| matches!(event, Event::RoundStarted { round: 2, .. }))
        .expect("puis la nouvelle manche");
    assert!(removed < started);
    // MKUE p. 20 : le fantôme tire sa tactique avant les choix de la nouvelle manche.
    assert!(
        events[started..]
            .iter()
            .any(|event| matches!(event, Event::DummyTacticDrawn { .. }))
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(state.round(), 2);
    assert_eq!(state.removed_tactics(), [Tactic::EarlyBird]);
    assert!(state.team_removal().is_empty());
}

// C10 — Compendium, *Scenarios* Q8 : ni celle du fantôme, ni une tactique prise par personne.
#[test]
fn team_removes_only_a_player_tactic() {
    let state = finish_round(&c8().1);
    let legal = legal_actions(&state, SAM);
    assert!(!legal.contains(&remove(Tactic::Planning)));
    assert!(!legal.contains(&remove(Tactic::TheRightMoment)));
    assert!(
        decide(
            &state,
            SAM,
            &remove(Tactic::Planning),
            &mut GameRngs::new(0)
        )
        .is_err()
    );
}

/// Finit la manche et retire la première tactique proposée, s'il y a un retrait.
fn next_round(state: &GameState) -> GameState {
    let state = finish_round(state);
    match state.team_removal().first() {
        Some(&tactic) => act(&state, remove(tactic)),
        None => state,
    }
}

// C11 — MKUE p. 20 : la tactique retirée ne revient pas ; celle du fantôme si.
#[test]
fn removed_tactic_stays_out() {
    let state = act(&finish_round(&c8().1), remove(Tactic::EarlyBird));
    let state = next_round(&choose_tactics(&state));
    assert_eq!(state.round(), 3);
    assert_eq!(state.time_of_day(), arcanum_core::TimeOfDay::Day);
    let dummy = state.dummy().and_then(|dummy| dummy.tactic());
    assert_ne!(dummy, Some(Tactic::EarlyBird));
    let offered: Vec<Tactic> = legal_actions(&state, picker(&state))
        .into_iter()
        .filter_map(|action| match action {
            Action::ChooseTactic { tactic } => Some(tactic),
            _ => None,
        })
        .collect();
    assert!(!offered.contains(&Tactic::EarlyBird));
    for tactic in [Tactic::Planning, Tactic::Rethink, Tactic::GreatStart] {
        assert!(
            offered.contains(&tactic) || dummy == Some(tactic),
            "{tactic:?} proposée ou au fantôme"
        );
    }
    assert!(!state.removed_tactics().contains(&Tactic::Planning));
}

/// Coopération posée à la manche `round`, de Jour ou de Nuit selon sa parité.
fn at_round(scenario: Scenario, round: u32) -> GameState {
    let (_, state) = start(scenario, 2);
    let time_of_day = if round % 2 == 1 {
        arcanum_core::TimeOfDay::Day
    } else {
        arcanum_core::TimeOfDay::Night
    };
    apply(state, &Event::RoundStarted { round, time_of_day })
}

// C12 — MKUE p. 20 : *This does not matter on the last day and the last night*.
#[test]
fn no_team_removal_on_last_day_and_night() {
    for (scenario, round) in [
        (Scenario::full_cooperation(), 4),
        (Scenario::blitz_cooperation(), 2),
    ] {
        let state = finish_round(&choose_tactics(&at_round(scenario, round)));
        assert!(!state.team_removal().is_empty(), "manche {round}");
    }
    for (scenario, round) in [
        (Scenario::full_cooperation(), 5),
        (Scenario::blitz_cooperation(), 3),
    ] {
        let state = finish_round(&choose_tactics(&at_round(scenario, round)));
        assert!(state.team_removal().is_empty(), "manche {round}");
        assert_eq!(state.round(), round + 1);
        let state = finish_round(&choose_tactics(&state));
        assert!(state.team_removal().is_empty(), "manche {}", round + 1);
        assert_eq!(
            state.game_end(),
            Some(arcanum_core::GameEndReason::LastRound)
        );
    }
}

// C13 — MKUE p. 20 : à 3, il reste toujours une tactique pour chacun, fantôme compris.
#[test]
fn enough_tactics_for_three_and_the_dummy() {
    let (_, mut state) = start(Scenario::full_cooperation(), 3);
    for round in 1..=6 {
        state = choose_tactics(&state);
        for player in [LEA, SAM, MAX] {
            assert!(state.tactic(player).is_some(), "manche {round}");
        }
        assert!(
            state.dummy().and_then(|dummy| dummy.tactic()).is_some(),
            "manche {round}"
        );
        state = next_round(&state);
    }
    assert_eq!(
        state.game_end(),
        Some(arcanum_core::GameEndReason::LastRound)
    );
    assert_eq!(state.removed_tactics().len(), 4);
}

// --- Fin de la manche ---

/// Les joueurs dont un tour commence dans ces événements, dans l'ordre.
fn turns_started(events: &[Event]) -> Vec<PlayerId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TurnStarted { player, .. } => Some(*player),
            _ => None,
        })
        .collect()
}

fn dummy_turns(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::DummyTurnPlayed { .. }))
        .count()
}

// C14 — MKUE p. 6, 3 ; spec 061 : Max annonce, le fantôme joue son dernier tour, puis Sam et Léa.
#[test]
fn player_announcement_gives_dummy_a_last_turn() {
    let state = end_turn(&c8().1);
    assert_eq!(picker(&state), MAX);
    let state = empty_deck(&state, MAX);
    let events = events_of(&state, &Action::AnnounceEndOfRound);
    assert_eq!(dummy_turns(&events), 1);
    assert_eq!(turns_started(&events), [SAM]);
    let mut state = events.iter().fold(state, apply);
    let mut all = Vec::new();
    while !state.is_round_over() {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    assert_eq!(dummy_turns(&all), 0);
    assert_eq!(turns_started(&all), [LEA]);
    assert!(all.contains(&Event::RoundEnded { round: 1 }));
}

/// C8, le deck du fantôme vidé par un tour posé.
fn dummy_deck_empty(state: &GameState) -> GameState {
    let cards = state.dummy().expect("un fantôme").deck().to_vec();
    apply(state.clone(), &Event::DummyTurnPlayed { cards })
}

// C15, L3 — MKUE p. 15, *When it is the Dummy player's turn* : deck vide, il annonce ; chaque
// joueur joue encore un tour, le fantôme plus aucun.
#[test]
fn dummy_announcement_gives_everyone_a_last_turn() {
    let state = dummy_deck_empty(&end_turn(&c8().1));
    let (events, state) = end_turn_events(&state);
    assert!(events.contains(&Event::DummyAnnouncedEndOfRound));
    assert_eq!(turns_started(&events), [SAM]);
    // Annoncée par le fantôme : un joueur ne l'annonce plus.
    let announcing = empty_deck(&state, SAM);
    assert!(!legal_actions(&announcing, SAM).contains(&Action::AnnounceEndOfRound));
    let mut state = state;
    let mut all = Vec::new();
    while !state.is_round_over() {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    assert_eq!(turns_started(&all), [LEA, MAX]);
    assert_eq!(dummy_turns(&all), 0);
    assert!(all.contains(&Event::RoundEnded { round: 1 }));
}

// C16 — spec #192 : la vue dit que le fantôme a annoncé et qui a joué son dernier tour.
#[test]
fn view_shows_dummy_announcement() {
    let state = dummy_deck_empty(&end_turn(&c8().1));
    let state = end_turn(&state);
    let seen = arcanum_core::view(&state, SAM);
    assert!(seen.dummy.as_ref().is_some_and(|dummy| dummy.announced));
    assert_eq!(seen.round_announced_by, None);
    let others = |seen: &arcanum_core::PlayerView, player| {
        seen.opponents
            .iter()
            .find(|opponent| opponent.player == player)
            .expect("un autre joueur")
            .last_turn_played
    };
    assert!(!others(&seen, LEA) && !others(&seen, MAX));
    let state = end_turn(&state);
    let seen = arcanum_core::view(&state, LEA);
    assert!(others(&seen, SAM));
    assert!(!others(&seen, MAX));
}

// --- Règles d'équipe ---

/// État posé : la figurine de `player` sur `to`.
fn placed(state: &GameState, player: PlayerId, to: Hex) -> GameState {
    let from = state.figure(player).expect("figurine");
    apply(
        state.clone(),
        &Event::HeroMoved {
            player,
            from,
            to,
            cost: 0,
        },
    )
}

/// Le joueur dont c'est le tour joue `count` cartes de côté pour le déplacement.
fn move_points(state: &GameState, count: usize) -> GameState {
    let player = picker(state);
    let cards: Vec<_> = state.hand(player).iter().take(count).copied().collect();
    cards.into_iter().fold(state.clone(), |state, card| {
        act(
            &state,
            Action::PlayCard {
                card,
                play: CardPlay::Sideways(arcanum_core::SidewaysEffect::Move),
            },
        )
    })
}

/// La forteresse de la campagne 3 posée en 2A, et sa plaine voisine (comme `arene`).
const KEEP_POSITION: TilePosition = TilePosition::from_lattice(2, 0);
const KEEP: Hex = Hex::new(7, -5);
const NEAR_KEEP: Hex = Hex::new(6, -5);
/// L'emplacement d'une autre forteresse, celle de la campagne 9.
const FAR_KEEP_POSITION: TilePosition = TilePosition::from_lattice(0, 2);

fn keep_in(state: &GameState, position: TilePosition) -> Hex {
    position
        .hexes()
        .into_iter()
        .find(|&hex| {
            state.map().space(hex).and_then(|space| space.feature)
                == Some(Feature::Site(Site::Keep))
        })
        .expect("une forteresse sur la tuile")
}

/// Coopération totale à 3, tactiques choisies, d'une graine qui n'a révélé ni la campagne 3 ni
/// la 9 ; elles sont posées en 2A et en 0-2, la forteresse de la 3 à Léa.
fn keeps() -> GameState {
    let config = (7..)
        .map(|seed| config(Scenario::full_cooperation(), 3, seed))
        .find(|config| {
            let events = new_game(config, &mut config.rngs());
            !tile_deck(&events)[..3]
                .iter()
                .any(|tile| matches!(tile, TileId::Countryside(3 | 9)))
        })
        .expect("une graine");
    let (_, state) = start_with(&config);
    let state = choose_tactics(&state);
    let events = [
        Event::TileRevealed {
            tile: TileId::Countryside(3),
            position: KEEP_POSITION,
        },
        Event::TileRevealed {
            tile: TileId::Countryside(9),
            position: FAR_KEEP_POSITION,
        },
        Event::SiteConquered {
            player: LEA,
            hex: KEEP,
        },
    ];
    events.iter().fold(state, apply)
}

/// `keeps`, le joueur dont c'est le tour (pas Léa) à côté de la forteresse de Léa, et Léa loin.
fn next_to_lea_keep() -> (PlayerId, GameState) {
    let mut state = keeps();
    while picker(&state) == LEA {
        state = end_turn(&state);
    }
    let player = picker(&state);
    let state = placed(&state, player, NEAR_KEEP);
    (player, empty_deck(&state, player))
}

// C17 — MKUE p. 15, *Team Rules* ; comme spec #191 : pas de combat, la retraite forcée.
#[test]
fn ally_on_same_space_withdraws() {
    let (_, state) = start(Scenario::full_cooperation(), 2);
    let state = choose_tactics(&state);
    let first = picker(&state);
    let other = if first == LEA { SAM } else { LEA };
    let state = move_points(&state, 2);
    let target = legal_actions(&state, first)
        .into_iter()
        .find_map(|action| match action {
            Action::MoveHero { to }
                if state
                    .map()
                    .space(to)
                    .is_some_and(|space| space.feature.is_none()) =>
            {
                Some(to)
            }
            _ => None,
        })
        .expect("une case sans site à portée");
    let state = placed(&state, other, target);
    let state = act(&state, Action::MoveHero { to: target });
    assert!(
        !legal_actions(&state, first)
            .iter()
            .any(|action| matches!(action, Action::AttackPlayer { .. }))
    );
    let end = legal_actions(&state, first)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    assert!(
        events_of(&state, &end).iter().any(
            |event| matches!(event, Event::ForcedWithdrawal { player, .. } if *player == first)
        )
    );
}

// C18 — Compendium, *Scenarios* S9 ; carte *Keep* : la forteresse vide d'un allié s'ouvre à lui.
#[test]
fn ally_enters_and_recruits_in_allied_keep() {
    let (player, state) = next_to_lea_keep();
    let state = move_points(&state, 3);
    let events = events_of(&state, &Action::MoveHero { to: KEEP });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::HeroMoved { to: KEEP, .. }))
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::AssaultStarted { .. }
            | Event::ReputationChanged { .. }
            | Event::DefenderPlaced { .. }
    )));
    let state = events.iter().fold(state, apply);
    assert!(state.combat(player).is_none());
    assert!(legal_actions(&state, player).contains(&Action::Interact));
}

// C19 — spec #191, D3 : Léa dans sa forteresse, l'allié n'y entre pas.
#[test]
fn allied_keep_with_ally_refused() {
    let (player, state) = next_to_lea_keep();
    let state = placed(&state, LEA, KEEP);
    let state = move_points(&state, 3);
    assert!(
        decide(
            &state,
            player,
            &Action::MoveHero { to: KEEP },
            &mut GameRngs::new(0)
        )
        .is_err()
    );
}

// C20 — MKUE p. 15, *Team Rules* ; Compendium, *Scenarios* S9 : à côté de la forteresse d'un
// allié, +1 par forteresse qu'on possède soi-même.
#[test]
fn allied_keep_hand_bonus_counts_own_keeps() {
    let state = keeps();
    let far = keep_in(&state, FAR_KEEP_POSITION);
    let state = apply(
        state,
        &Event::SiteConquered {
            player: SAM,
            hex: far,
        },
    );
    let state = placed(&placed(&state, SAM, NEAR_KEEP), MAX, NEAR_KEEP);
    assert_eq!(state.keep_hand_bonus(SAM), 1);
    assert_eq!(state.keep_hand_bonus(MAX), 0);
    // Léa, loin de toute forteresse : rien ; à côté de la sienne : +1.
    assert_eq!(state.keep_hand_bonus(LEA), 0);
    let state = placed(&state, LEA, NEAR_KEEP);
    assert_eq!(state.keep_hand_bonus(LEA), 1);
}

// --- Fin du scénario ---

/// C8, au tour de Max : il conquiert la dernière cité (posé : l'annonce que produit la conquête,
/// `conquest_last_turn`, déjà testée par les specs 064 et #193).
fn last_city_by_max() -> GameState {
    let state = end_turn(&c8().1);
    assert_eq!(picker(&state), MAX);
    apply(state, &Event::LastTurnAnnounced { player: MAX })
}

// C22, L3 — MKUE p. 20, *Scenario End* : tous sauf le fantôme jouent un dernier tour, à partir du
// suivant, le conquérant en dernier.
#[test]
fn last_city_gives_last_turns_without_dummy() {
    let mut state = last_city_by_max();
    let mut all = Vec::new();
    while state.game_end().is_none() {
        let (events, after) = end_turn_events(&state);
        all.extend(events);
        state = after;
    }
    assert_eq!(turns_started(&all), [SAM, LEA, MAX]);
    assert_eq!(dummy_turns(&all), 0);
    assert_eq!(
        state.game_end(),
        Some(arcanum_core::GameEndReason::AllCitiesConquered)
    );
}

// C23 — Compendium, *Scenarios* O30 : la manche finit pendant ces derniers tours, la partie aussi.
#[test]
fn round_end_during_cooperation_last_turns_ends_game() {
    let state = end_turn(&last_city_by_max());
    assert_eq!(picker(&state), SAM);
    let mut state = announce(&state);
    while state.game_end().is_none() {
        assert!(state.team_removal().is_empty());
        state = end_turn(&state);
    }
    assert_eq!(
        state.game_end(),
        Some(arcanum_core::GameEndReason::AllCitiesConquered)
    );
    assert!(state.team_removal().is_empty());
}

// C24 — MKUE p. 4, 5.a : la 4e manche de Coopération éclair finie, une cité non conquise.
#[test]
fn blitz_cooperation_ends_after_four_rounds() {
    let state = finish_round(&choose_tactics(&at_round(Scenario::blitz_cooperation(), 4)));
    assert_eq!(
        state.game_end(),
        Some(arcanum_core::GameEndReason::LastRound)
    );
    assert!(state.team_removal().is_empty());
}

// --- Décompte ---

/// Cités posées hors du plateau de jeu.
const CITY_HEXES: [Hex; 3] = [Hex::new(30, -30), Hex::new(32, -32), Hex::new(34, -34)];

/// Une cité conquise par `leader`, un Bouclier à lui.
fn conquered_city(hex: Hex, leader: PlayerId) -> Vec<Event> {
    vec![
        Event::CityPlaced {
            hex,
            color: BasicColor::Green,
            level: 5,
        },
        Event::CityShieldPlaced {
            player: leader,
            hex,
            enemy: arcanum_core::EnemyToken::new(arcanum_core::Enemy::Guardsmen, 1),
        },
        Event::CityConquered {
            hex,
            leader: CityState::leader_of(&[leader]).expect("un Bouclier"),
        },
    ]
}

/// Le deck de `player` remplacé par le sien plus `advanced` actions avancées et `wounds`
/// Blessures.
fn deck_with(state: &GameState, player: PlayerId, advanced: usize, wounds: u16) -> Event {
    let mut order = state.deck(player).to_vec();
    order.extend(state.hand(player).iter().copied());
    order.extend(
        AdvancedAction::ALL
            .iter()
            .take(advanced)
            .map(|&card| CardId::new(DeedCard::Advanced(card), 1)),
    );
    order.extend((1..=wounds).map(|copy| CardId::new(DeedCard::Wound, copy)));
    Event::DeckShuffled { player, order }
}

/// C25 posé : Coopération totale à 2 ; Léa 40 Gloire, Sam 33 ; Le Savant Léa 6, Sam 9 ; La
/// Victime Léa 2 Blessures, Sam 4 ; les cités de `leaders` conquises ; deck du fantôme à 5
/// cartes ; partie finie à la manche `round` pour `reason`, fin de manche non annoncée.
fn team_game(leaders: &[PlayerId], round: u32, reason: GameEndReason) -> GameState {
    let (_, state) = start(Scenario::full_cooperation(), 2);
    let deck = state.dummy().expect("un fantôme").deck()[5..].to_vec();
    let mut events = vec![
        Event::FameGained {
            player: LEA,
            fame: 40,
        },
        Event::FameGained {
            player: SAM,
            fame: 33,
        },
        deck_with(&state, LEA, 6, 2),
        deck_with(&state, SAM, 9, 4),
        Event::DummyTurnPlayed { cards: deck },
    ];
    for (&hex, &leader) in CITY_HEXES.iter().zip(leaders) {
        events.extend(conquered_city(hex, leader));
    }
    events.push(Event::RoundStarted {
        round,
        time_of_day: arcanum_core::TimeOfDay::Day,
    });
    events.push(Event::GameEnded { reason });
    events.iter().fold(state, apply)
}

fn accomplished(leaders: &[PlayerId]) -> GameState {
    team_game(leaders, 5, GameEndReason::AllCitiesConquered)
}

fn team(standings: &Standings) -> &TeamScore {
    standings.team.as_ref().expect("un score d'équipe")
}

fn retained(team: &TeamScore, achievement: Achievement) -> (i64, PlayerId) {
    team.achievements
        .iter()
        .find(|retained| retained.achievement == achievement)
        .map(|retained| (retained.points, retained.player))
        .expect("le Haut Fait")
}

// C25, L7 — MKUE p. 20, *Scoring* ; carte de score, *Co-op and Solo Scenarios*.
#[test]
fn team_score_full_example() {
    let standings = final_standings(&accomplished(&[LEA, LEA, SAM]));
    let team = team(&standings);
    assert_eq!((team.base_fame, team.base_player), (33, SAM));
    assert_eq!(retained(team, Achievement::Knowledge), (9, SAM));
    assert_eq!(retained(team, Achievement::Beating), (-8, SAM));
    // L7 : à égalité, le premier dans l'ordre du tour.
    assert_eq!(retained(team, Achievement::Loot), (0, LEA));
    assert_eq!(team.achievements.len(), 6);
    let conquest = team.conquest;
    assert_eq!(conquest.points(ConquestLine::Cities), 30);
    assert_eq!(conquest.points(ConquestLine::AllCities), 15);
    assert_eq!(conquest.points(ConquestLine::EveryoneLeader), 10);
    assert_eq!(conquest.points(ConquestLine::UnplayedRounds), 30);
    assert_eq!(conquest.points(ConquestLine::DummyDeck), 5);
    assert_eq!(conquest.points(ConquestLine::RoundNotAnnounced), 5);
    assert_eq!(conquest.lines(), ConquestLine::ALL);
    assert_eq!(team.total, 129);
    assert!(team.success);
}

// C26 — MKUE p. 20 : pas de titres.
#[test]
fn team_score_has_no_titles() {
    let standings = final_standings(&accomplished(&[LEA, LEA, SAM]));
    for standing in &standings.players {
        assert!(standing.titles.is_empty());
        assert_eq!(standing.city_title, None);
        assert_eq!(standing.total, standing.score.total());
    }
}

// C27 — carte de score : le +10 demande que chaque joueur soit Seigneur d'une cité.
#[test]
fn everyone_leader_needs_each_player() {
    let standings = final_standings(&accomplished(&[LEA, LEA, LEA]));
    let team = team(&standings);
    assert_eq!(team.conquest.everyone_leader, Some(false));
    assert_eq!(team.conquest.points(ConquestLine::EveryoneLeader), 0);
    assert_eq!(team.total, 119);
}

// C28 — spec 064, Q2 ; D4 : mission échouée, les cités et « chaque joueur Seigneur » seulement.
#[test]
fn failed_cooperation_scores_cities_only() {
    let state = team_game(&[LEA, SAM], 6, GameEndReason::LastRound);
    let standings = final_standings(&state);
    let team = team(&standings);
    let conquest = team.conquest;
    assert_eq!(conquest.points(ConquestLine::Cities), 20);
    assert_eq!(conquest.points(ConquestLine::EveryoneLeader), 10);
    for line in [
        ConquestLine::AllCities,
        ConquestLine::UnplayedRounds,
        ConquestLine::DummyDeck,
        ConquestLine::RoundNotAnnounced,
    ] {
        assert_eq!(conquest.points(line), 0, "{line:?}");
    }
    assert_eq!(team.total, 33 + 9 - 8 + 20 + 10);
    assert!(!team.success);
}

// C29 — MKUE p. 20 : *you are all victorious*, ou aucun.
#[test]
fn cooperation_standings_are_shared() {
    let standings = final_standings(&accomplished(&[LEA, LEA, SAM]));
    assert_eq!(standings.winners, [LEA, SAM]);
    assert_eq!(standings.players.len(), 2);
    let standings = final_standings(&team_game(&[LEA, SAM], 6, GameEndReason::LastRound));
    assert!(standings.winners.is_empty());
}

// L6 — spec #193, D2 : la Gloire de ligne compte dans la Gloire de base.
#[test]
fn blitz_line_fame_counts_in_base_fame() {
    let (_, state) = start(Scenario::blitz_cooperation(), 2);
    let events = [
        Event::FameGained {
            player: LEA,
            fame: 5,
        },
        Event::LineFameGained {
            player: SAM,
            fame: 1,
        },
        Event::GameEnded {
            reason: GameEndReason::LastRound,
        },
    ];
    let state = events.iter().fold(state, apply);
    let standings = final_standings(&state);
    let team = team(&standings);
    assert_eq!((team.base_fame, team.base_player), (2, SAM));
}

// --- Vue ---

// C30 — spec #191 : le score d'équipe dans la vue de chacun ; le fantôme et sa tactique ; le
// retrait en attente.
#[test]
fn view_shows_team_score_and_dummy() {
    let state = accomplished(&[LEA, LEA, SAM]);
    for player in [LEA, SAM] {
        let seen = arcanum_core::view(&state, player);
        let standings = seen.final_scores.expect("décompte à plusieurs");
        assert_eq!(team(&standings).total, 129);
        assert!(seen.dummy.is_some());
    }
    let (_, state) = start(Scenario::full_cooperation(), 3);
    let dummy = state
        .dummy()
        .and_then(|dummy| dummy.tactic())
        .expect("tactique du fantôme");
    let seen = arcanum_core::view(&state, picker(&state));
    assert!(seen.tactic_choice.contains(&(dummy, TacticSlot::Dummy)));
    assert_eq!(seen.dummy.and_then(|dummy| dummy.tactic), Some(dummy));
    let state = finish_round(&c8().1);
    let seen = arcanum_core::view(&state, LEA);
    let mut pending = seen.team_removal.clone();
    pending.sort();
    assert_eq!(
        pending,
        [Tactic::EarlyBird, Tactic::Rethink, Tactic::GreatStart]
    );
}
