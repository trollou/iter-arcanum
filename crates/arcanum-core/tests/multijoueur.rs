//! Scénarios de la spec #191 : partie de 2 à 4 joueurs humains (Première reconnaissance).

use arcanum_core::{
    Achievement, Action, ActionError, BasicColor, CardId, CardPlay, CombatPhase, ConfigError,
    DeedCard, DummyHeroChoice, Enemy, EnemyColor, EnemyToken, Event, GameConfig, GameEndReason,
    GameRngs, GameState, Hero, Hex, ManaPayment, Offer, PlayerEvent, PlayerId, Scenario,
    SidewaysEffect, Standings, Tactic, TileId, TilePosition, TimeOfDay, apply, decide,
    filter_event, final_standings, legal_actions, new_game, pending_decision, view,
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

/// Les événements `expected` dans `events`, dans cet ordre, d'autres pouvant s'intercaler.
#[track_caller]
fn assert_events(events: &[Event], expected: &[Event]) {
    let mut rest = events.iter();
    for wanted in expected {
        assert!(
            rest.any(|event| event == wanted),
            "{wanted:?} absent de {events:?}"
        );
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

// C4 — MKUE p. 3 ; p. 16 (D2) : 11 jetons, moins les deux interactives, soit 9 ; sans l'option des
// interactions (spec #206, C2).
#[test]
fn each_player_has_nine_skills_without_interactive() {
    let (_, state) = start(&[Arythea, Tovak, Goldyx, Norowas]);
    for (player, hero) in [(A, Arythea), (B, Tovak), (C, Goldyx), (D, Norowas)] {
        let pile = state.skill_pile(player);
        assert_eq!(pile.len(), 9, "{hero:?}");
        assert!(pile.iter().all(|skill| skill.hero() == hero));
        assert!(pile.iter().all(|skill| {
            let definition = skill.definition();
            !definition.cooperative && !definition.competitive
        }));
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

/// État posé : le deck de `player` passé dans sa main.
fn empty_deck(state: &GameState, player: PlayerId) -> GameState {
    let deck = state.deck(player).to_vec();
    deck.into_iter().fold(state.clone(), |state, card| {
        apply(state, &Event::CardDrawn { player, card })
    })
}

/// État posé : ni main ni deck pour `player`, tout dans sa défausse.
fn no_cards(state: &GameState, player: PlayerId) -> GameState {
    let state = empty_deck(state, player);
    let hand = state.hand(player).to_vec();
    hand.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDiscarded { player, card })
    })
}

/// Le joueur dont c'est le tour, deck vide, annonce la fin de la manche.
fn announce(state: &GameState) -> GameState {
    act(
        &empty_deck(state, picker(state)),
        Action::AnnounceEndOfRound,
    )
}

// C11 — MKUE p. 6, 3 ; L5 (p. 4, 4.e). Ordre B, A, C : B annonce, A et C jouent un dernier tour.
#[test]
fn end_of_round_gives_each_other_player_one_last_turn() {
    let (_, state) = three_players_in_play();
    let state = announce(&state);
    assert_eq!(picker(&state), A);
    assert!(legal_actions(&state, B).is_empty());
    let state = end_turn(&state);
    assert_eq!(picker(&state), C);
    assert_eq!(state.round(), 1);
    let state = end_turn(&state);
    assert_eq!(state.round(), 2);
    assert!(state.game_end().is_none());
}

// C12 — MKUE p. 6, 3.d.
#[test]
fn player_without_cards_forfeits_after_announcement() {
    let (_, state) = three_players_in_play();
    let state = no_cards(&state, A);
    let events = events_of(&empty_deck(&state, B), &Action::AnnounceEndOfRound);
    assert_events(
        &events,
        &[
            Event::EndOfRoundAnnounced { player: B },
            Event::TurnForfeited { player: A },
        ],
    );
    assert!(matches!(
        events.last(),
        Some(Event::TurnStarted { player: C, .. })
    ));
}

// C13 — MKUE p. 18, *Scenario End* : B révèle une cité ; A, C puis B jouent un dernier tour.
#[test]
fn city_reveal_gives_everyone_one_last_turn() {
    let (_, state) = three_players_in_play();
    let state = apply(state, &Event::LastTurnAnnounced { player: B });
    let mut state = end_turn(&state);
    for player in [A, C, B] {
        assert_eq!(picker(&state), player);
        state = end_turn(&state);
    }
    assert_eq!(state.game_end(), Some(GameEndReason::CityRevealed));
    assert!(pending_decision(&state).is_none());
}

// C14 — MKUE p. 18 ; p. 4, 4.d : B annonce la fin de la manche, A révèle une cité pendant son
// dernier tour ; la manche finit après C, et la partie avec elle.
#[test]
fn round_end_during_last_turns_ends_game() {
    let (_, state) = three_players_in_play();
    let state = announce(&state);
    let state = apply(state, &Event::LastTurnAnnounced { player: A });
    let state = end_turn(&state);
    assert_eq!(picker(&state), C);
    let state = end_turn(&state);
    assert_eq!(state.game_end(), Some(GameEndReason::CityRevealed));
}

// C15 — MKUE p. 18 ; p. 4, 5.a.
#[test]
fn three_rounds_end_multiplayer_game() {
    let (_, state) = start(&[Arythea, Tovak]);
    let state = apply(
        state,
        &Event::RoundStarted {
            round: 3,
            time_of_day: TimeOfDay::Day,
        },
    );
    let state = choose(&state, &[EarlyBird, Planning]);
    let state = announce(&state);
    let state = end_turn(&state);
    assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
}

/// Finit la manche : le joueur dont c'est le tour annonce, les autres jouent leur dernier tour.
fn finish_round(state: &GameState) -> GameState {
    let round = state.round();
    let mut state = announce(state);
    while state.round() == round {
        state = end_turn(&state);
    }
    state
}

fn offered(state: &GameState) -> Vec<Tactic> {
    legal_actions(state, picker(state))
        .into_iter()
        .filter_map(|action| match action {
            Action::ChooseTactic { tactic } => Some(tactic),
            _ => None,
        })
        .collect()
}

// C8 — MKUE p. 4, 2.f et 3.d : à plusieurs, aucune tactique n'est retirée ; toutes reviennent à
// la manche suivante du même moment. C2 : la Source et l'offre d'unités gardent leur taille.
#[test]
fn untaken_tactic_returns_next_day() {
    let (_, state) = three_players_in_play();
    let state = finish_round(&state);
    assert_eq!(offered(&state).len(), 6);
    assert_eq!(state.source().len(), 5);
    let state = choose(&state, &[FromTheDusk, LongNight, ManaSearch]);
    let state = finish_round(&state);
    assert_eq!(state.time_of_day(), TimeOfDay::Day);
    assert_eq!(
        offered(&state),
        Tactic::of(TimeOfDay::Day).collect::<Vec<_>>()
    );
}

const VILLAGE: Hex = Hex::new(2, -3);
const PLAIN_NW: Hex = Hex::new(0, -1);
const PLAIN_SW: Hex = Hex::new(0, -2);
const PLAIN_SE: Hex = Hex::new(1, -2);
const FOREST_W: Hex = Hex::new(0, -3);
const GLADE: Hex = Hex::new(1, -3);

/// Deux joueurs, tactiques 4 (B) et 1 (A) : A joue le premier.
fn two_players_in_play() -> GameState {
    let (_, state) = start(&[Arythea, Tovak]);
    choose(&state, &[Planning, EarlyBird])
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
                play: CardPlay::Sideways(SidewaysEffect::Move),
            },
        )
    })
}

// C16 — MKUE p. 7, 8.a.
#[test]
fn move_through_other_player() {
    let state = placed(&two_players_in_play(), B, PLAIN_NW);
    let state = move_points(&state, 4);
    let state = act(&state, Action::MoveHero { to: PLAIN_NW });
    let state = act(&state, Action::MoveHero { to: PLAIN_SW });
    assert_eq!(state.figure(A), Some(PLAIN_SW));
}

// C17 — MKUE p. 7, 8.e ; p. 11, 2 ; Compendium, *Combat* S32 (c).
#[test]
fn stopping_on_other_player_forces_withdrawal() {
    let state = placed(&two_players_in_play(), B, VILLAGE);
    let state = placed(&state, A, PLAIN_SE);
    let state = move_points(&state, 2);
    let state = act(&state, Action::MoveHero { to: VILLAGE });
    assert!(!legal_actions(&state, A).contains(&Action::Interact));
    let end = legal_actions(&state, A)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    let events = events_of(&state, &end);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { player: A, .. }))
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(state.figure(A), Some(PLAIN_SE));
}

// C18, L8 — MKUE p. 7, 8.d.
#[test]
fn portal_holds_several_figures() {
    let state = two_players_in_play();
    assert_eq!(state.figure(B), Some(Hex::ORIGIN));
    let end = legal_actions(&state, A)
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    let events = events_of(&state, &end);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ForcedWithdrawal { .. }))
    );
}

// L6 — MKUE p. 12, 1, note ; Compendium S32 (a) : de la forêt voisine des orques à la clairière,
// voisine aussi, où est B.
#[test]
fn provoking_move_onto_player_refused() {
    let state = placed(&two_players_in_play(), B, GLADE);
    let state = placed(&state, A, FOREST_W);
    let state = move_points(&state, 3);
    assert_eq!(
        decide(
            &state,
            A,
            &Action::MoveHero { to: GLADE },
            &mut GameRngs::new(0)
        ),
        Err(ActionError::NotLegal)
    );
}

// C20 — MKUE p. 4 ; comme en solo (spec 020).
#[test]
fn source_die_returns_for_next_player() {
    let state = two_players_in_play();
    let with_die = legal_actions(&state, A).into_iter().find(|action| {
        matches!(
            action,
            Action::PlayCard {
                play: CardPlay::Strong {
                    mana: ManaPayment::Die(_),
                    ..
                },
                ..
            }
        )
    });
    let state = act(&state, with_die.expect("une carte payée par un dé"));
    assert_eq!(state.dice_taken(A).len(), 1);
    let state = end_turn(&state);
    assert_eq!(picker(&state), B);
    assert!(state.dice_taken(A).is_empty());
    assert_eq!(state.source().len(), 4);
}

/// Le joueur dont c'est le tour gagne le niveau 2 et finit son tour ; ses choix de fin de tour
/// sont faits par `pick` parmi les actions légales.
fn level_two(state: &GameState, pick: impl Fn(&[Action]) -> Action) -> GameState {
    let player = picker(state);
    let state = apply(state.clone(), &Event::FameGained { player, fame: 3 });
    let mut state = end_turn(&state);
    while picker(&state) == player {
        let legal = legal_actions(&state, player);
        state = act(&state, pick(&legal));
    }
    state
}

fn first(legal: &[Action]) -> Action {
    legal.first().cloned().expect("une action")
}

// C21 — MKUE p. 3.
#[test]
fn offers_are_shared() {
    let state = two_players_in_play();
    let offer = state.offer(Offer::AdvancedActions).to_vec();
    let state = level_two(&state, first);
    assert_eq!(picker(&state), B);
    let after = state.offer(Offer::AdvancedActions);
    assert_eq!(after.len(), 3);
    assert_ne!(after, offer.as_slice());
}

// C22 — MKUE p. 11 : la compétence laissée par A va dans l'offre commune, B la prend.
#[test]
fn common_skill_offer_shared() {
    let state = level_two(&two_players_in_play(), first);
    let common = state.common_skills().to_vec();
    assert_eq!(common.len(), 1);
    assert_eq!(common[0].hero(), Arythea);
    let state = level_two(&state, |legal| {
        legal
            .iter()
            .find(
                |action| matches!(action, Action::ChooseSkill { skill } if skill.hero() == Arythea),
            )
            .cloned()
            .unwrap_or_else(|| first(legal))
    });
    assert!(state.skills(B).iter().any(|owned| owned.skill == common[0]));
    assert!(!state.common_skills().contains(&common[0]));
}

/// La forteresse de la campagne 3 posée en 2A (voir `arene`), et la plaine voisine.
const KEEP: Hex = Hex::new(7, -5);
const NEAR_KEEP: Hex = Hex::new(6, -5);

fn crossbowmen() -> EnemyToken {
    EnemyToken::new(Enemy::Crossbowmen, 1)
}

/// État posé : la campagne 3 en 2A, sa forteresse conquise par B ; le dessus de la pile grise,
/// les Arbalétriers ; A, deck en main, à côté de la forteresse.
fn keep_of_b() -> GameState {
    let state = two_players_in_play();
    let events = [
        Event::TileRevealed {
            tile: TileId::Countryside(3),
            position: TilePosition::from_lattice(2, 0),
        },
        Event::SiteConquered {
            player: B,
            hex: KEEP,
        },
        Event::EnemyPileShuffled {
            color: EnemyColor::Grey,
            order: vec![crossbowmen()],
        },
    ];
    let state = events.iter().fold(state, apply);
    empty_deck(&placed(&state, A, NEAR_KEEP), A)
}

fn sideways_attack(state: &GameState, count: usize) -> GameState {
    let cards: Vec<_> = state.hand(A).iter().take(count).copied().collect();
    cards.into_iter().fold(state.clone(), |state, card| {
        act(
            &state,
            Action::PlayCard {
                card,
                play: CardPlay::Sideways(SidewaysEffect::Attack),
            },
        )
    })
}

// C19 — MKUE p. 8, 1.a ; carte *Keep*, *Other Player's Keeps*.
#[test]
fn assault_other_players_keep() {
    let state = move_points(&keep_of_b(), 3);
    let events = events_of(&state, &Action::MoveHero { to: KEEP });
    assert_events(
        &events,
        &[
            Event::DefenderPlaced {
                token: crossbowmen(),
                hex: KEEP,
            },
            Event::AssaultStarted {
                player: A,
                site: KEEP,
                from: NEAR_KEEP,
            },
            Event::ReputationChanged {
                player: A,
                change: -1,
            },
        ],
    );
    let state = events.iter().fold(state, apply);
    assert_eq!(state.keep_hand_bonus(A), 0);
    let state = act(&state, Action::StartCombat);
    let state = apply(
        state,
        &Event::CombatPhaseStarted {
            player: A,
            phase: CombatPhase::Attack,
        },
    );
    let state = act(
        &state,
        Action::DeclareAttack {
            targets: vec![crossbowmen()],
        },
    );
    let state = sideways_attack(&state, 4);
    let events = events_of(&state, &Action::ResolveAttack);
    assert_events(
        &events,
        &[Event::EnemiesDefeated {
            player: A,
            enemies: vec![crossbowmen()],
            fame: 2,
        }],
    );
    let state = events.iter().fold(state, apply);
    let state = act(&state, Action::EndCombat);
    assert_eq!(state.shields().get(&KEEP), Some(&A));
    assert_eq!(state.keep_hand_bonus(A), 1);
    assert_eq!(state.keep_hand_bonus(B), 0);
}

// L7 (D3) : B dans sa forteresse, A ne peut pas y entrer.
#[test]
fn entering_present_owners_keep_refused() {
    let state = placed(&keep_of_b(), B, KEEP);
    let state = move_points(&state, 3);
    assert_eq!(
        decide(
            &state,
            A,
            &Action::MoveHero { to: KEEP },
            &mut GameRngs::new(0)
        ),
        Err(ActionError::NotLegal)
    );
}

/// État posé pour le décompte à trois : Gloire, cristaux, Boucliers et Blessures.
fn scored(fame: [u32; 3]) -> GameState {
    let (_, state) = start(&[Arythea, Tovak, Goldyx]);
    let mut events = vec![
        Event::TileRevealed {
            tile: TileId::Countryside(3),
            position: TilePosition::from_lattice(2, 0),
        },
        Event::TileRevealed {
            tile: TileId::Countryside(4),
            position: TilePosition::from_lattice(0, 2),
        },
    ];
    for (player, fame) in [A, B, C].into_iter().zip(fame) {
        if fame > 0 {
            events.push(Event::FameGained { player, fame });
        }
    }
    // Le Collectionneur : 4 cristaux pour A (2 points), 2 pour B (1 point).
    for (player, count) in [(A, 4), (B, 2)] {
        for _ in 0..count {
            events.push(Event::CrystalGained {
                player,
                color: BasicColor::Blue,
            });
        }
    }
    // Le Conquérant : un Bouclier chacun pour B et C (forteresse, tour de mage).
    events.push(Event::SiteConquered {
        player: B,
        hex: KEEP,
    });
    events.push(Event::SiteConquered {
        player: C,
        hex: Hex::new(2, -6),
    });
    // La Victime : une Blessure pour C.
    events.push(Event::ForcedWithdrawal {
        player: C,
        path: vec![Hex::ORIGIN],
        wounds: vec![CardId::new(DeedCard::Wound, 1)],
    });
    events.iter().fold(state, apply)
}

fn titles(standings: &Standings, player: PlayerId) -> Vec<(Achievement, i64)> {
    standings
        .players
        .iter()
        .find(|standing| standing.player == player)
        .map(|standing| standing.titles.clone())
        .expect("score du joueur")
}

// C25 — MKUE p. 15, *Standard Achievements Scoring*.
#[test]
fn achievements_with_titles() {
    let standings = final_standings(&scored([0, 0, 0]));
    assert_eq!(titles(&standings, A), [(Achievement::Loot, 3)]);
    assert_eq!(titles(&standings, B), [(Achievement::Conqueror, 1)]);
    assert_eq!(
        titles(&standings, C),
        [(Achievement::Conqueror, 1), (Achievement::Beating, -3)]
    );
    let total = |player: PlayerId| {
        standings
            .players
            .iter()
            .find(|standing| standing.player == player)
            .map(|standing| standing.total)
    };
    // A : Collectionneur 2 + 3 ; B : Collectionneur 1, Conquérant 2 + 1 ; C : Conquérant 2 + 1,
    // Victime −2 − 3.
    assert_eq!(total(A), Some(5));
    assert_eq!(total(B), Some(4));
    assert_eq!(total(C), Some(-2));
}

// C26 — MKUE p. 18, *Scoring*.
#[test]
fn highest_fame_wins_ties_shared() {
    assert_eq!(final_standings(&scored([0, 0, 0])).winners, [A]);
    assert_eq!(final_standings(&scored([0, 1, 0])).winners, [A, B]);
}

// C23 : la vue de A n'a de cartes en main que les siennes ; de B, seulement leur nombre (le résumé
// d'un autre joueur n'a pas de champ pour sa main ni pour l'ordre de son deck).
#[test]
fn view_hides_other_hands() {
    let (_, state) = start(&[Arythea, Tovak]);
    let seen = view(&state, A);
    assert_eq!(seen.hand, state.hand(A));
    let b = seen
        .opponents
        .iter()
        .find(|opponent| opponent.player == B)
        .expect("B dans la vue de A");
    assert_eq!(b.hand_size, 5);
    assert_eq!(b.deck_size, 11);
    assert_eq!(b.discard.len(), 0);
}

// C23 : ce qui est sur la table pour chaque autre joueur, dans l'ordre du tour ; l'ordre du tour
// et le joueur dont c'est le tour.
#[test]
fn view_shows_opponents() {
    let (_, state) = three_players_in_play();
    let state = [
        Event::FameGained { player: B, fame: 4 },
        Event::CrystalGained {
            player: B,
            color: BasicColor::Green,
        },
    ]
    .iter()
    .fold(state, apply);
    let seen = view(&state, A);
    assert_eq!(seen.turn_order, [B, A, C]);
    assert_eq!(seen.current_player, Some(B));
    let others: Vec<PlayerId> = seen.opponents.iter().map(|other| other.player).collect();
    assert_eq!(others, [B, C]);
    let b = &seen.opponents[0];
    assert_eq!(b.hero, Some(Tovak));
    assert_eq!(b.figure, Some(Hex::ORIGIN));
    assert_eq!(b.fame, 4);
    assert_eq!(b.level, state.level(B));
    assert_eq!(b.reputation, state.reputation(B));
    assert_eq!(b.inventory.crystals(BasicColor::Green), 1);
    assert_eq!(b.units, state.units(B));
    assert_eq!(b.skills, state.skills(B));
    assert_eq!(b.tactic, Some(EarlyBird));
    assert_eq!(b.hand_size, state.hand(B).len());
    assert!(!b.last_turn_played);
    assert_eq!(seen.opponents[1].tactic, Some(GreatStart));
    assert_eq!(seen.final_scores, None);
}

// C23 : la fin de manche annoncée par le joueur dont c'est le tour, il a joué son dernier tour
// (MKUE p. 6, 3).
#[test]
fn view_shows_last_turn_played() {
    let (_, state) = three_players_in_play();
    let state = announce(&state);
    let state = end_turn(&state);
    let seen = view(&state, A);
    let played: Vec<bool> = seen
        .opponents
        .iter()
        .map(|other| other.last_turn_played)
        .collect();
    // B a annoncé ; C n'a pas encore joué son dernier tour.
    assert_eq!(played, [true, false]);
}

// C25, C26 : la partie finie, chacun voit le décompte de tous et les vainqueurs.
#[test]
fn view_gives_final_scores_at_end() {
    let (_, state) = start(&[Arythea, Tovak]);
    let state = apply(
        state,
        &Event::RoundStarted {
            round: 3,
            time_of_day: TimeOfDay::Day,
        },
    );
    let state = choose(&state, &[EarlyBird, Planning]);
    let state = end_turn(&announce(&state));
    assert!(state.game_end().is_some());
    assert_eq!(view(&state, B).final_scores, Some(final_standings(&state)));
}

// C24 : les cartes piochées par A ne se voient pas dans les événements filtrés pour B.
#[test]
fn filtered_events_hide_other_draws() {
    let (events, _) = start(&[Arythea, Tovak]);
    let drawn: Vec<Option<CardId>> = events
        .iter()
        .filter_map(|event| match filter_event(event, B) {
            PlayerEvent::CardDrawn { player: A, card } => Some(card),
            _ => None,
        })
        .collect();
    assert_eq!(drawn, [None; 5]);
}

// C24 : les cartes que A remet de sa main dans son deck (Méditation de minuit) ne se voient pas de
// B, seulement leur nombre.
#[test]
fn filtered_events_hide_cards_shuffled_from_other_hand() {
    let cards = vec![
        CardId::new(DeedCard::Wound, 1),
        CardId::new(DeedCard::Wound, 2),
    ];
    let event = Event::CardsShuffledIntoDeck {
        player: A,
        cards: cards.clone(),
    };
    assert_eq!(
        filter_event(&event, B),
        PlayerEvent::CardsShuffledIntoDeck {
            player: A,
            count: 2,
            cards: None
        }
    );
    assert_eq!(
        filter_event(&event, A),
        PlayerEvent::CardsShuffledIntoDeck {
            player: A,
            count: 2,
            cards: Some(cards)
        }
    );
}

// Spec #192 — écran partagé : noms des joueurs et annonce de la fin de manche dans la vue.

fn named(heroes: &[Hero], names: &[&str]) -> GameConfig {
    GameConfig {
        player_names: names.iter().map(|name| name.to_string()).collect(),
        seats: Vec::new(),
        ..reco(heroes)
    }
}

fn started(config: &GameConfig) -> GameState {
    new_game(config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

// Spec #192, C1 : chaque joueur voit les noms de tous, dans l'ordre des héros ; un nom absent
// reste vide (l'écran affiche « Joueur n »).
#[test]
fn view_carries_player_names() {
    let state = started(&named(&[Arythea, Tovak], &["Léa", "Sam"]));
    for player in [A, B] {
        assert_eq!(view(&state, player).player_names, ["Léa", "Sam"]);
    }
    let state = started(&named(&[Arythea, Tovak, Goldyx], &["Léa"]));
    assert_eq!(view(&state, C).player_names, ["Léa", "", ""]);
}

// Spec #192, C2 : les noms n'entrent dans aucun tirage.
#[test]
fn names_do_not_change_setup() {
    let with = named(&[Arythea, Tovak], &["Léa", "Sam"]);
    let without = reco(&[Arythea, Tovak]);
    let events = |config: &GameConfig| new_game(config, &mut config.rngs())[1..].to_vec();
    assert_eq!(events(&with), events(&without));
}

// Spec #192, C3 — MKUE p. 6, 3 : B annonce la fin de la manche, A le sait ; la manche suivante
// n'a plus d'annonce.
#[test]
fn view_names_round_announcer() {
    let (_, state) = three_players_in_play();
    assert_eq!(view(&state, A).round_announced_by, None);
    let state = announce(&state);
    assert_eq!(view(&state, A).round_announced_by, Some(B));
    assert_eq!(view(&state, C).round_announced_by, Some(B));
    let state = end_turn(&end_turn(&state));
    assert_eq!(state.round(), 2);
    assert_eq!(view(&state, A).round_announced_by, None);
}
