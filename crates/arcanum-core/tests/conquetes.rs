//! Scénarios de la spec #193 : Conquête éclair et Conquête totale, de 2 à 4 joueurs. Tests à état
//! posé, comme `conquete_en_solitaire.rs` : la mise en place sur une graine fixe, le reste sur des
//! états construits événement par événement.

use arcanum_core::{Achievement, CityPoints, Standings, final_score, final_standings, view};
use arcanum_core::{
    Action, AdvancedActionSet, CardPlay, CityLevels, CityRule, CommonCard, ConfigError,
    CountrysideOrder, DummyHeroChoice, DummyRule, Event, FinalScoring, GameConfig, GameRngs,
    GameState, Hero, MapShape, Offer, PlayerId, Scenario, ScenarioEnd, ScenarioId, SpellSet,
    Tactic, TacticOrder, TacticRemoval, TacticRule, TileDeckRecipe, TileId, TileKind, apply,
    decide, legal_actions, new_game, pending_decision,
};
use arcanum_core::{BasicAction, Columns, GameContent, Reputation};
use arcanum_core::{
    BasicColor, CityState, CombatPhase, EnemyColor, EnemyToken, GameEndReason, Hex, LastTurn,
};

mod arene;
use arene::{
    CITY, CITY_POSITION, NEAR_CITY, ORCS_2, SOLO, Sandbox, VILLAGE, WHITE_DIE, card, challenge,
    declare, done, foe, guardsmen, play, progress, prowlers, runner, strong,
};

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
}

// --- Gloire de ligne (Conquête éclair) ---

/// Bac à sable à un joueur dans `scenario` (Conquête éclair : 1 Gloire de départ), Gloire posée
/// `fame` en plus et niveau `level` : les Rôdeurs (gloire 2) attendent près du village, Célérité
/// renforcée en main pour les vaincre à distance.
fn line_arena(scenario: Scenario, fame: u32, level: u8) -> Vec<Event> {
    let hand = [
        card(BasicAction::Swiftness, 1),
        card(BasicAction::March, 1),
        card(BasicAction::Rage, 1),
    ];
    let mut events = Sandbox {
        scenario,
        figure: Some(VILLAGE),
        hand: hand.to_vec(),
        placed: vec![(prowlers(), ORCS_2)],
        ..Sandbox::default()
    }
    .events();
    events.extend(progress(fame, level));
    events
}

/// Les Rôdeurs défiés et vaincus : les événements de la résolution de l'attaque.
fn defeat_prowlers(state: &GameState) -> (Vec<Event>, GameState) {
    let state = done(state, challenge(ORCS_2));
    let state = done(&state, Action::StartCombat);
    let state = done(&state, declare(&[foe(&state, ORCS_2)]));
    let state = done(&state, strong(card(BasicAction::Swiftness, 1), WHITE_DIE));
    let events = arene::events_of(&state, &Action::ResolveAttack);
    let state = events.iter().fold(state, apply);
    (events, state)
}

fn line_fame_events(events: &[Event]) -> Vec<(PlayerId, u32)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::LineFameGained { player, fame } => Some((*player, *fame)),
            _ => None,
        })
        .collect()
}

// C6 — MKUE p. 19, *Special Rules* ; p. 11, 6. Les Rôdeurs (gloire 2) plutôt que les Gardes :
// 7 + 2 = 9 franchit la ligne 8, + 1 = 10 ; le niveau 3 vient en fin de tour.
#[test]
fn blitz_line_gives_one_fame() {
    let state = line_arena(Scenario::blitz_conquest(), 6, 2)
        .iter()
        .fold(GameState::default(), apply);
    assert_eq!(state.fame(SOLO), 7);
    let (events, state) = defeat_prowlers(&state);
    let defeated = events
        .iter()
        .position(|event| matches!(event, Event::EnemiesDefeated { fame: 2, .. }))
        .expect("Rôdeurs vaincus");
    assert_eq!(
        events.get(defeated + 1),
        Some(&Event::LineFameGained {
            player: SOLO,
            fame: 1
        })
    );
    assert_eq!(state.fame(SOLO), 10);
    // Le passage de niveau reste en fin de tour.
    assert_eq!(state.level(SOLO), 2);
    let state = done(&state, Action::EndCombat);
    let end = legal_actions(&state, SOLO)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    let state = done(&state, end);
    assert_eq!(state.level(SOLO), 3);
}

// C7, C8, C9, L2 — MKUE p. 19 ; `levels.ron` : 3, 8, 15, 24… ; D2.
#[test]
fn blitz_two_lines_give_two_fame() {
    let track = GameContent::embedded().fame_track();
    assert_eq!(track.line_fame(2, 8), 2);
}

#[test]
fn blitz_reaching_a_threshold_crosses_its_line() {
    let track = GameContent::embedded().fame_track();
    assert_eq!(track.line_fame(5, 8), 1);
    assert_eq!(track.line_fame(5, 7), 0);
}

#[test]
fn blitz_line_fame_can_cross_a_line() {
    let track = GameContent::embedded().fame_track();
    // 14 franchit 8 : 15, qui franchit 15 : 16.
    assert_eq!(track.line_fame(7, 14), 2);
}

#[test]
fn no_line_after_the_last_level() {
    let track = GameContent::embedded().fame_track();
    assert_eq!(track.line_fame(95, 99), 1);
    assert_eq!(track.line_fame(99, 130), 0);
}

// C10 — MKUE p. 19 : la règle est propre à Conquête éclair.
#[test]
fn full_conquest_has_no_line_fame() {
    let state = line_arena(Scenario::full_conquest(), 7, 2)
        .iter()
        .fold(GameState::default(), apply);
    let (events, state) = defeat_prowlers(&state);
    assert!(line_fame_events(&events).is_empty());
    assert_eq!(state.fame(SOLO), 9);
}

// C11 — spec 024 : la Gloire de ligne se défait avec le combat qui l'a donnée.
#[test]
fn line_fame_follows_its_fame_on_undo() {
    let (mut runner, puppet) = runner(line_arena(Scenario::blitz_conquest(), 6, 2));
    for action in [
        challenge(ORCS_2),
        declare(&[prowlers()]),
        strong(card(BasicAction::Swiftness, 1), WHITE_DIE),
        Action::ResolveAttack,
    ] {
        play(&mut runner, &puppet, action);
    }
    assert_eq!(runner.state().fame(SOLO), 10);
    assert_eq!(runner.undo(), Ok(()));
    assert_eq!(runner.state().fame(SOLO), 7);
}

// --- Cités à plusieurs ---

/// Les autres cités du scénario, posées hors du plateau de jeu : seul leur état compte.
/// Les défenseurs d'une cité bleue de niveau 4 (`cities.ron`).
const BLUE_GARRISON: [EnemyColor; 3] = [EnemyColor::Violet, EnemyColor::Violet, EnemyColor::White];

const OTHER_CITIES: [Hex; 3] = [Hex::new(30, -30), Hex::new(32, -32), Hex::new(34, -34)];

/// Conquête totale à `players`, tactiques choisies : la cité bleue (royaume 6) posée en A + B,
/// un défenseur du dessus de chaque pile de `defenders` dessus face visible, les Boucliers `shields` dans l'ordre ; conquise par son
/// Seigneur si `conquered` ; `others_conquered` autres cités conquises par le premier Bouclier.
fn city_game(
    players: usize,
    defenders: &[EnemyColor],
    shields: &[PlayerId],
    conquered: bool,
    others_conquered: usize,
) -> GameState {
    let scenario = Scenario::full_conquest();
    city_game_of(
        scenario,
        players,
        defenders,
        shields,
        conquered,
        others_conquered,
    )
}

/// `city_game` dans un autre scénario.
fn city_game_of(
    scenario: Scenario,
    players: usize,
    defenders: &[EnemyColor],
    shields: &[PlayerId],
    conquered: bool,
    others_conquered: usize,
) -> GameState {
    let (_, state) = start(scenario, players);
    let state = choose_tactics(&state);
    let mut events = vec![
        Event::TileRevealed {
            tile: TileId::Core(6),
            position: CITY_POSITION,
        },
        Event::CityPlaced {
            hex: CITY,
            color: BasicColor::Blue,
            level: 4,
        },
    ];
    let mut state = events
        .drain(..)
        .fold(state, |state, event| apply(state, &event));
    for &color in defenders {
        let token = state.enemy_pile(color)[0];
        state = apply(state, &Event::DefenderPlaced { token, hex: CITY });
        events.push(Event::EnemyTokenRevealed { hex: CITY, token });
    }
    events.extend(shields.iter().map(|&player| Event::CityShieldPlaced {
        player,
        hex: CITY,
        enemy: guardsmen(),
    }));
    if conquered {
        events.push(Event::CityConquered {
            hex: CITY,
            leader: CityState::leader_of(shields).expect("un Bouclier"),
        });
    }
    for &hex in &OTHER_CITIES[..others_conquered] {
        events.push(Event::CityPlaced {
            hex,
            color: BasicColor::Green,
            level: 4,
        });
        events.push(Event::CityConquered {
            hex,
            leader: shields.first().copied().unwrap_or(A),
        });
    }
    events.iter().fold(state, apply)
}

/// L'autre joueur, à deux.
fn other(player: PlayerId) -> PlayerId {
    if player == A { B } else { A }
}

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

/// Le joueur dont c'est le tour entre dans la cité depuis sa voisine.
fn enter_city(state: &GameState) -> GameState {
    let state = placed(state, picker(state), NEAR_CITY);
    let state = move_points(&state, 3);
    act(&state, Action::MoveHero { to: CITY })
}

/// Le joueur dont c'est le tour donne l'assaut à la cité, vainc tous ses défenseurs restants et
/// finit le combat : les événements de la fin du combat, et l'état après eux.
fn assault_all(state: &GameState) -> (Vec<Event>, GameState) {
    let player = picker(state);
    let state = act(&enter_city(state), Action::StartCombat);
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player,
            phase: CombatPhase::Attack,
        },
    );
    let defenders = state.enemy_tokens_at(CITY).to_vec();
    let state = defenders.into_iter().fold(state, |state, token| {
        apply(
            state,
            &Event::EnemiesDefeated {
                player,
                enemies: vec![token],
                // Sans Gloire : pas de niveau ni de choix de compétence en fin de tour.
                fame: 0,
            },
        )
    });
    let events = events_of(&state, &Action::EndCombat);
    let state = events.iter().fold(state, apply);
    (events, state)
}

fn shields_placed(events: &[Event], player: PlayerId) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::CityShieldPlaced { player: p, .. } if *p == player))
        .count()
}

// C12, L5 — MKUE p. 10, *City Assaults* 2.a ; Compendium, *Cities* S23. L'autre a vaincu un
// défenseur et s'est retiré (1 Bouclier) ; le joueur affronte les deux restants.
#[test]
fn city_leader_is_most_shields() {
    let (_, state) = start(Scenario::full_conquest(), 2);
    let first = picker(&choose_tactics(&state));
    let state = city_game(2, &BLUE_GARRISON[1..], &[other(first)], false, 0);
    assert_eq!(picker(&state), first);
    let remaining = state.enemy_tokens_at(CITY).to_vec();
    assert_eq!(remaining.len(), 2);
    let entered = act(&enter_city(&state), Action::StartCombat);
    let fighting: Vec<EnemyToken> = entered
        .combat(first)
        .expect("combat")
        .enemies
        .iter()
        .map(|enemy| enemy.token)
        .collect();
    assert_eq!(fighting, remaining);
    let (events, state) = assault_all(&state);
    assert_eq!(shields_placed(&events, first), 2);
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: first
    }));
    assert_eq!(
        state.city(CITY).map(|city| city.shields.clone()),
        Some(vec![other(first), first, first])
    );
}

// C13 — MKUE p. 10, 2.a : à égalité, le premier Bouclier posé.
#[test]
fn city_leader_tie_goes_to_first_shield() {
    let (_, state) = start(Scenario::full_conquest(), 2);
    let first = picker(&choose_tactics(&state));
    let state = city_game(2, &BLUE_GARRISON[2..], &[other(first)], false, 0);
    let (events, _) = assault_all(&state);
    assert!(events.contains(&Event::CityConquered {
        hex: CITY,
        leader: other(first)
    }));
}

/// La cité conquise, son Seigneur l'autre joueur debout dessus, `shields` Boucliers en plus pour
/// le joueur dont c'est le tour.
fn shared_city(shields: usize) -> (PlayerId, GameState) {
    let (_, state) = start(Scenario::full_conquest(), 2);
    let first = picker(&choose_tactics(&state));
    let mut owners = vec![other(first); 2];
    owners.extend(std::iter::repeat_n(first, shields));
    let state = city_game(2, &[], &owners, true, 0);
    (first, placed(&state, other(first), CITY))
}

// C14 — MKUE p. 7, 8.d : plusieurs figurines sur une cité conquise.
#[test]
fn conquered_city_hosts_several_heroes() {
    let (first, state) = shared_city(0);
    let state = enter_city(&state);
    assert_eq!(state.figure(first), Some(CITY));
    assert!(legal_actions(&state, first).contains(&Action::Interact));
    let end = legal_actions(&state, first)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    let events = events_of(&state, &end);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { .. })),
        "{events:?}"
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(state.figure(first), Some(CITY));
}

fn interaction_shields(state: &GameState) -> Option<u8> {
    if !legal_actions(state, picker(state)).contains(&Action::Interact) {
        return None;
    }
    events_of(state, &Action::Interact)
        .iter()
        .find_map(|event| match event {
            Event::InteractionStarted { city_shields, .. } => Some(*city_shields),
            _ => None,
        })
}

// C15 — Compendium, *Cities* S19, S21.
#[test]
fn any_player_interacts_in_a_conquered_city() {
    let (_, state) = shared_city(0);
    assert_eq!(interaction_shields(&enter_city(&state)), Some(0));
    let (_, state) = shared_city(1);
    assert_eq!(interaction_shields(&enter_city(&state)), Some(1));
}

// C16 — carte de cité ; spec 062.
#[test]
fn city_hand_bonus_per_player() {
    let (first, state) = shared_city(1);
    let state = placed(&state, first, NEAR_CITY);
    assert_eq!(state.city_hand_bonus(other(first)), 2);
    assert_eq!(state.city_hand_bonus(first), 1);
    let (first, state) = shared_city(0);
    let state = placed(&state, first, NEAR_CITY);
    assert_eq!(state.city_hand_bonus(first), 0);
}

// L4 — spec #191 : hors cité conquise et portail, la retraite forcée reste. Spec #194 : quand le
// combat entre joueurs n'est pas permis, ici le jeton d'ordre du tour de l'autre retourné (C32).
#[test]
fn ending_on_another_player_outside_a_city_withdraws() {
    let (_, state) = start(Scenario::blitz_conquest(), 2);
    let state = choose_tactics(&state);
    let first = picker(&state);
    let plain = Hex::new(1, 0);
    let state = placed(&state, other(first), plain);
    let state = apply(
        state,
        &Event::RoundOrderTokenFlipped {
            player: other(first),
        },
    );
    let state = move_points(&state, 2);
    let state = act(&state, Action::MoveHero { to: plain });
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

// --- Fin du scénario ---

// C17 — MKUE p. 19, *Scenario End* : la dernière cité conquise, chacun joue un dernier tour, le
// conquérant compris, à partir du suivant.
#[test]
fn last_city_gives_everyone_one_last_turn() {
    let (_, state) = start(Scenario::full_conquest(), 3);
    let first = picker(&choose_tactics(&state));
    let state = city_game(3, &BLUE_GARRISON[2..], &[], false, 2);
    assert_eq!(picker(&state), first);
    let (events, state) = assault_all(&state);
    assert!(events.contains(&Event::LastTurnAnnounced { player: first }));
    let mut state = end_turn(&state);
    let mut last_turns = Vec::new();
    while state.game_end().is_none() {
        last_turns.push(picker(&state));
        state = end_turn(&state);
    }
    assert_eq!(last_turns.len(), 3);
    assert_eq!(last_turns.last(), Some(&first));
    assert_eq!(state.game_end(), Some(GameEndReason::AllCitiesConquered));
}

// Spec #439, C22 — MKUE p. 22, *The Winner* : *One to Return* ne finit qu'avec sa dernière manche.
#[test]
fn conquering_every_city_does_not_end_the_game() {
    let scenario = Scenario::one_to_return();
    let state = city_game_of(scenario, 2, &BLUE_GARRISON[2..], &[], false, 0);
    let (events, mut state) = assault_all(&state);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::CityConquered { .. }))
    );
    assert_eq!(state.last_turn(), LastTurn::NotAnnounced);
    for _ in 0..4 {
        state = end_turn(&state);
        assert_eq!(state.game_end(), None);
    }
}

// C18 — MKUE p. 19 : la manche finit pendant ces derniers tours, la partie avec elle.
#[test]
fn round_end_during_conquest_last_turns_ends_game() {
    let state = city_game(3, &BLUE_GARRISON[2..], &[], false, 2);
    let (_, state) = assault_all(&state);
    let state = end_turn(&state);
    let state = announce(&state);
    let state = end_turn(&state);
    let state = if state.game_end().is_none() {
        end_turn(&state)
    } else {
        state
    };
    assert_eq!(state.game_end(), Some(GameEndReason::AllCitiesConquered));
}

// C19 — MKUE p. 4, 5.a : la 4e manche finie, une cité non conquise.
#[test]
fn blitz_ends_after_four_rounds() {
    let (_, state) = start(Scenario::blitz_conquest(), 2);
    let state = apply(
        state,
        &Event::RoundStarted {
            // De jour pour les tactiques sans effet de `choose_tactics` ; seule la limite compte.
            round: 4,
            time_of_day: arcanum_core::TimeOfDay::Day,
        },
    );
    let state = finish_round(&choose_tactics(&state));
    assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
}

// --- Décompte ---

/// Une cité posée hors du plateau de jeu, ses Boucliers `shields` dans l'ordre, conquise si
/// `conquered` (Seigneur : le plus de Boucliers, à égalité le premier).
fn other_city(hex: Hex, shields: &[PlayerId], conquered: bool) -> Vec<Event> {
    let mut events = vec![Event::CityPlaced {
        hex,
        color: BasicColor::Green,
        level: 4,
    }];
    events.extend(shields.iter().map(|&player| Event::CityShieldPlaced {
        player,
        hex,
        enemy: guardsmen(),
    }));
    if conquered {
        events.push(Event::CityConquered {
            hex,
            leader: CityState::leader_of(shields).expect("un Bouclier"),
        });
    }
    events
}

/// Conquête totale à 3, partie finie : la cité bleue conquise (Boucliers A, A, B ; Seigneur A),
/// une deuxième, `second`, et la troisième révélée, non conquise, un Bouclier de B.
fn scored(second: (&[PlayerId], bool)) -> GameState {
    let state = city_game(3, &[], &[A, A, B], true, 0);
    let mut events = other_city(OTHER_CITIES[0], second.0, second.1);
    events.extend(other_city(OTHER_CITIES[1], &[B], false));
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    events.iter().fold(state, apply)
}

fn standing(standings: &Standings, player: PlayerId) -> &arcanum_core::PlayerStanding {
    standings
        .players
        .iter()
        .find(|standing| standing.player == player)
        .expect("score du joueur")
}

// C20 — carte de score, *Conquest Scenarios* ; Compendium, *Final Scoring* S2.
#[test]
fn city_points_leader_and_contributors() {
    let state = scored((&[A, A, A], true));
    let points = |player| final_score(&state, player).cities;
    assert_eq!(
        points(A),
        Some(CityPoints {
            leader: 2,
            contributor: 0
        })
    );
    assert_eq!(
        points(B),
        Some(CityPoints {
            leader: 0,
            contributor: 1
        })
    );
    assert_eq!(points(C), Some(CityPoints::default()));
    assert_eq!(points(A).map(|cities| cities.points()), Some(14));
    assert_eq!(points(B).map(|cities| cities.points()), Some(4));
}

// C21 — MKUE p. 19, *Scoring* ; D3.
#[test]
fn greatest_city_conqueror_bonus() {
    let standings = final_standings(&scored((&[A, A, A], true)));
    assert_eq!(standing(&standings, A).city_title, Some(5));
    assert_eq!(standing(&standings, B).city_title, None);
    // B Seigneur de la deuxième, contributeur de la bleue : 11 contre 11.
    let standings = final_standings(&scored((&[B, B, A], true)));
    assert_eq!(standing(&standings, A).city_title, Some(2));
    assert_eq!(standing(&standings, B).city_title, Some(2));
    assert_eq!(standing(&standings, C).city_title, None);
    // Aucune cité conquise : personne.
    let (_, state) = start(Scenario::full_conquest(), 3);
    let state = apply(
        state,
        &Event::GameEnded {
            reason: GameEndReason::LastRound,
        },
    );
    let standings = final_standings(&state);
    assert!(
        standings
            .players
            .iter()
            .all(|standing| standing.city_title.is_none())
    );
}

// C22 — MKUE p. 15 : Le Conquérant ne compte que forteresses, tours et monastères.
#[test]
fn city_shields_stay_out_of_the_conqueror() {
    let state = scored((&[A, A, A], true));
    assert_eq!(final_score(&state, A).shields, 0);
    assert_eq!(final_score(&state, A).points(Achievement::Conqueror), 0);
}

// C23 — MKUE p. 19 ; spec #191.
#[test]
fn competitive_conquest_total_and_outcome() {
    let state = scored((&[A, A, A], true));
    let standings = final_standings(&state);
    let a = standing(&standings, A);
    let achievements: i64 = Achievement::ALL
        .into_iter()
        .map(|achievement| a.score.points(achievement))
        .sum();
    let titles: i64 = a.titles.iter().map(|(_, bonus)| bonus).sum();
    assert_eq!(
        a.total,
        i64::from(a.score.fame) + achievements + titles + 14 + 5
    );
    assert_eq!(standings.winners, [A]);
    // Deux cités sur trois : mission échouée.
    assert_eq!(standings.all_cities_conquered, Some(false));
    let state = city_game(3, &[], &[A, A, B], true, 0);
    let mut all = other_city(OTHER_CITIES[0], &[A], true);
    all.extend(other_city(OTHER_CITIES[1], &[C], true));
    all.push(Event::GameEnded {
        reason: GameEndReason::AllCitiesConquered,
    });
    let state = all.iter().fold(state, apply);
    assert_eq!(final_standings(&state).all_cities_conquered, Some(true));
}

// L3 — D2 : les points du décompte final ne donnent pas de Gloire de ligne.
#[test]
fn final_scoring_gives_no_line_fame() {
    let (_, state) = start(Scenario::blitz_conquest(), 2);
    let state = choose_tactics(&state);
    // 14 Gloire : le Seigneur de la cité (7) et le Conquérant de cités (5) franchiraient 15 et 24.
    let state = apply(
        state,
        &Event::FameGained {
            player: A,
            fame: 13,
        },
    );
    let mut events = other_city(OTHER_CITIES[0], &[A], true);
    events.push(Event::GameEnded {
        reason: GameEndReason::LastRound,
    });
    let state = events.iter().fold(state, apply);
    assert_eq!(state.fame(A), 14);
    let standings = final_standings(&state);
    let a = standing(&standings, A);
    assert_eq!(a.score.fame, 14);
    assert_eq!(a.city_title, Some(5));
    let titles: i64 = a.titles.iter().map(|(_, bonus)| bonus).sum();
    let achievements: i64 = Achievement::ALL
        .into_iter()
        .map(|achievement| a.score.points(achievement))
        .sum();
    assert_eq!(a.total, 14 + achievements + titles + 7 + 5);
}

// --- Vue ---

// C24 — spec #191 : le décompte de tous dans la vue de chacun ; la progression commune.
#[test]
fn view_shows_city_points_for_everyone() {
    let state = scored((&[A, A, A], true));
    let seen = view(&state, B);
    let standings = seen.final_scores.expect("décompte à plusieurs");
    assert_eq!(
        standing(&standings, A).score.cities,
        Some(CityPoints {
            leader: 2,
            contributor: 0
        })
    );
    assert_eq!(standing(&standings, A).city_title, Some(5));
    assert_eq!(standings.all_cities_conquered, Some(false));
    for player in [A, B, C] {
        let progress = view(&state, player).conquest.expect("progression");
        assert_eq!((progress.conquered, progress.cities), (2, 3));
    }
}

// Issue #421 — Compendium, *End of Turn* S8 : le bonus de cité d'un autre joueur est dans la vue.
#[test]
fn opponent_view_carries_city_hand_bonus() {
    let (first, state) = shared_city(1);
    let state = enter_city(&state);
    let bonus = state.city_hand_bonus(first);
    assert!(bonus > 0);
    let viewer = state
        .turn_order()
        .iter()
        .copied()
        .find(|&player| player != first)
        .expect("un autre joueur");
    let opponent = arcanum_core::view(&state, viewer)
        .opponents
        .into_iter()
        .find(|opponent| opponent.player == first)
        .expect("dans la vue");
    assert_eq!(opponent.city_hand_bonus, bonus);
}
