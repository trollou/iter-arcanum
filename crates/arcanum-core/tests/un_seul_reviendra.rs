//! Scénarios de la spec #439 : *One to Return*, le portail qui se ferme. Tests à état posé (ADR 0006) :
//! Arythea (A), Norowas (B) et Goldyx (C) dans l'ordre du tour ; figurines et manche posées par des
//! événements, jamais ce qu'un cas vérifie.

mod duel;
mod rivaux;

use arcanum_core::{
    Action, CityLevels, CityRule, CommonCard, ConfigError, DuelTarget, DummyRule, Event,
    FinalScoring, GameEndReason, GameState, Hex, ManaColor, MapShape, Offer, PlayerCount, PlayerId,
    PortalState, Scenario, ScenarioEnd, ScenarioError, ScenarioId, Skill, TacticOrder,
    TacticRemoval, TacticRule, TileDeckRecipe, TimeOfDay, Unit, UnitCard, apply, final_standings,
    view,
};
use duel::{KEEP, NEAR_KEEP, PLAIN, PORTAL, attack_b, move_points};
use rivaux::*;

const FOREST: Hex = Hex::new(1, -1);

fn one_to_return() -> Scenario {
    Scenario::one_to_return()
}

fn epic() -> Scenario {
    one_to_return().with_epic_version()
}

/// La manche `round` du scénario, A le premier à jouer, tous encore sur le portail.
fn at_round(scenario: Scenario, players: usize, round: u32) -> GameState {
    (2..=round).fold(with_tactics(set_up(scenario, players)), |state, next| {
        let time_of_day = if next % 2 == 0 {
            TimeOfDay::Night
        } else {
            TimeOfDay::Day
        };
        with_tactics(after(
            &state,
            &[
                Event::RoundEnded { round: next - 1 },
                Event::RoundStarted {
                    round: next,
                    time_of_day,
                },
            ],
        ))
    })
}

/// Manche `round` à deux, A et B sur ces cases.
fn two_at(round: u32, a: Hex, b: Hex) -> GameState {
    let state = at_round(one_to_return(), 2, round);
    placed(&placed(&state, A, a), B, b)
}

/// Le joueur dont c'est le tour, deck vidé dans sa main, annonce la fin de la manche au début d'un
/// tour : il a fini le précédent sur la case où il est posé (issue #533).
fn announce(state: &GameState) -> (Vec<Event>, GameState) {
    let player = picker(state);
    let deck = state.deck(player).to_vec();
    let state = apply(state.clone(), &Event::TurnEnded { player });
    let state = deck.into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player, card })
    });
    let events = events_of(&state, &Action::AnnounceEndOfRound);
    let state = after(&state, &events);
    (events, state)
}

/// Le joueur dont c'est le tour annonce la fin de la manche, les autres la finissent : les événements
/// de la décision qui la ferme, et l'état après eux.
fn close_round(state: &GameState) -> (Vec<Event>, GameState) {
    let round = state.round();
    let (mut events, mut state) = announce(state);
    while state.round() == round && !state.is_round_over() {
        (events, state) = pass_events(&state);
    }
    (events, state)
}

/// Les éliminés de `events`, dans l'ordre.
fn eliminated(events: &[Event]) -> Vec<PlayerId> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::HeroEliminated { player } => Some(*player),
            _ => None,
        })
        .collect()
}

fn withdraws(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::ForcedWithdrawal { .. }))
}

fn can_end_turn(state: &GameState) -> bool {
    legal(state)
        .iter()
        .any(|action| matches!(action, Action::EndTurn { .. }))
}

fn recipe(scenario: &Scenario) -> (u8, u8, u8) {
    let TileDeckRecipe {
        countryside,
        core_city,
        core_non_city,
        ..
    } = scenario.tile_deck();
    (countryside, core_city, core_non_city)
}

fn levels(level: u8) -> CityRule {
    CityRule::Levels(CityLevels::new(&[level]).expect("un niveau permis"))
}

// --- Scénario ---

// C1 — MKUE p. 22, *One to Return* ; p. 14 ; p. 4, 2.f et 3.
#[test]
fn one_to_return_setup_by_player_count() {
    assert_eq!(Scenario::of(ScenarioId::OneToReturn), one_to_return());
    for (players, tiles) in [(2, (7, 1, 1)), (3, (8, 2, 2)), (4, (10, 3, 3))] {
        let state = set_up(one_to_return(), players);
        let scenario = *state.scenario().expect("un scénario");
        assert_eq!(scenario.id(), ScenarioId::OneToReturn);
        assert_eq!(scenario.shape(), MapShape::StandardWedge, "à {players}");
        assert_eq!(recipe(&scenario), tiles, "à {players}");
        assert_eq!(scenario.rounds(), 4);
        assert_eq!(scenario.cities(), levels(3));
        assert_eq!(scenario.dummy(), DummyRule::None);
        assert_eq!(
            scenario.tactics(),
            TacticRule::Chosen {
                order: TacticOrder::LowestFame,
                removal: TacticRemoval::NoneRemoved,
            }
        );
        assert_eq!(scenario.scoring(), FinalScoring::OnPortal);
        assert_eq!(scenario.end(), ScenarioEnd::RoundLimit);
        // Rien des avantages de départ de la Conquête éclair.
        assert_eq!(state.source().len(), players + 2);
        assert_eq!((state.fame(A), state.reputation(A).value()), (0, 0));
        assert!(!scenario.epic_version());
    }
}

// C2 — MKUE p. 22, *Variants*.
#[test]
fn epic_version_adds_a_tile_of_each_kind() {
    for (players, tiles) in [(2, (8, 2, 2)), (3, (9, 3, 3)), (4, (11, 4, 4))] {
        let scenario = *set_up(epic(), players).scenario().expect("un scénario");
        assert!(scenario.epic_version());
        // Cochée deux fois, une seule tuile de plus.
        assert_eq!(scenario.with_epic_version(), scenario);
        assert_eq!(recipe(&scenario), tiles, "à {players}");
        assert_eq!(scenario.rounds(), 6);
        assert_eq!(scenario.cities(), levels(4));
        assert_eq!(scenario.shape(), MapShape::StandardWedge);
    }
    // Un autre scénario n'a pas de version épique.
    let blitz = Scenario::blitz_conquest();
    assert_eq!(blitz.with_epic_version(), blitz);
}

// C3 — MKUE p. 22 : de 2 à 4 joueurs.
#[test]
fn one_to_return_needs_two_players() {
    assert_eq!(one_to_return().players(), PlayerCount::Several);
    for scenario in [one_to_return(), epic()] {
        assert_eq!(
            config(scenario, 1).validate(),
            Err(ConfigError::NeedsSeveralPlayers)
        );
        for players in 2..=4 {
            assert_eq!(config(scenario, players).validate(), Ok(()));
        }
    }
}

// C4 — specs #438, #274 et #206.
#[test]
fn one_to_return_keeps_the_other_options() {
    for (scenario, level, rounds) in [(one_to_return(), 4, 4), (epic(), 5, 6)] {
        let played = scenario
            .with_city_level_change(1)
            .with_random_cities()
            .with_cooperative_assault()
            .with_interactions()
            .for_players(3);
        assert_eq!(
            played.city_levels(),
            vec![level; played.tile_deck().core_city.into()]
        );
        assert_eq!(played.cities(), levels(level));
        assert_eq!(played.rounds(), rounds);
        assert!(played.random_cities());
        assert!(played.cooperative_assault_allowed());
        assert!(played.interactions());
        assert!(played.player_combat());
        let plain = scenario.for_players(3);
        assert!(!plain.cooperative_assault_allowed() && !plain.interactions());
    }
}

// C41 — MKUE p. 18, *Megapolis* ; spec #502.
#[test]
fn one_to_return_allows_a_megapolis_up_to_three_cities() {
    for (scenario, players, allowed) in [
        (one_to_return(), 2, true),
        (one_to_return(), 3, true),
        (one_to_return(), 4, true),
        (epic(), 2, true),
        (epic(), 3, true),
        (epic(), 4, false),
    ] {
        let sized = scenario.for_players(players);
        assert_eq!(sized.allows_megapolis(), allowed, "à {players}");
        let megapolis = sized.with_megapolis(6);
        if allowed {
            let cities = usize::from(sized.tile_deck().core_city);
            let megapolis = megapolis.expect("une Mégapole permise");
            assert_eq!(megapolis.city_levels().len(), cities - 1, "à {players}");
        } else {
            assert_eq!(megapolis, Err(ScenarioError::MegapolisNotAllowed));
        }
    }
}

// --- Portail et élimination ---

// C5 — MKUE p. 7, 8.d : ouvert, le portail accueille plusieurs figurines.
#[test]
fn open_portal_holds_several_figures() {
    let state = at_round(one_to_return(), 2, 1);
    assert_eq!(
        (state.figure(A), state.figure(B)),
        (Some(PORTAL), Some(PORTAL))
    );
    assert!(!legal(&state).contains(&attack_b()));
    assert!(!withdraws(&pass_events(&state).0));
}

// C6 — MKUE p. 22, *Special Rules*.
#[test]
fn hero_on_the_portal_at_end_of_day_one_is_eliminated() {
    let state = at_round(one_to_return(), 3, 1);
    let state = placed(&placed(&state, A, PLAIN), C, FOREST);
    let (events, state) = close_round(&state);
    let ended = events
        .iter()
        .position(|event| *event == Event::RoundEnded { round: 1 })
        .expect("la manche finit");
    assert_eq!(events[ended + 1], Event::HeroEliminated { player: B });
    assert_eq!(eliminated(&events), [B]);
    assert!(state.is_eliminated(B));
    assert!(!state.is_eliminated(A) && !state.is_eliminated(C));
    assert_eq!(state.figure(B), None);
    assert_eq!(state.round(), 2);
    assert_eq!(state.turn_order(), [A, C]);
    // Ni dé ni unité de moins.
    assert_eq!(state.source().len(), 5);
    let units = state.offer(Offer::Units).iter();
    assert_eq!(
        units
            .filter(|card| matches!(card, CommonCard::Unit(_)))
            .count(),
        5
    );
    let mut state = state;
    let mut choosing = Vec::new();
    while let Some(tactic) = legal(&state)
        .into_iter()
        .find(|action| matches!(action, Action::ChooseTactic { .. }))
    {
        choosing.push(picker(&state));
        state = act(&state, tactic);
    }
    choosing.sort();
    assert_eq!(choosing, [A, C]);
    let mut turns = Vec::new();
    for _ in 0..4 {
        turns.push(picker(&state));
        state = pass(&state);
    }
    assert_eq!((turns[0], turns[1]), (turns[2], turns[3]));
    turns.sort();
    assert_eq!(turns, [A, A, C, C]);
    // Public, dans la vue de chacun.
    let seen = view(&state, A);
    assert!(!seen.eliminated);
    let gone: Vec<(PlayerId, bool)> = seen
        .opponents
        .iter()
        .map(|other| (other.player, other.eliminated))
        .collect();
    assert_eq!(gone, [(C, false), (B, true)]);
    assert!(view(&state, B).eliminated);
}

// C7 — MKUE p. 22 ; D2 : un seul survivant joue jusqu'au bout.
#[test]
fn last_survivor_keeps_playing() {
    for (last, winners) in [(PORTAL, vec![A]), (PLAIN, vec![])] {
        let state = placed(&at_round(one_to_return(), 3, 1), A, PLAIN);
        let (events, mut state) = close_round(&state);
        assert_eq!(eliminated(&events), [B, C]);
        assert_eq!(state.turn_order(), [A]);
        for round in 2..=4 {
            assert_eq!((state.round(), state.game_end()), (round, None));
            state = with_tactics(state);
            state = pass(&state);
            assert_eq!(picker(&state), A);
            if round == 4 {
                state = placed(&state, A, last);
            }
            state = close_round(&state).1;
        }
        assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
        assert_eq!(final_standings(&state).winners, winners);
        // Les éliminés restent dans la fenêtre de fin.
        let scores = view(&state, A).final_scores.expect("un décompte");
        assert_eq!(scores.players.len(), 3);
        assert_eq!(scores.winners, winners);
    }
}

// C8 — spec #439 : tous éliminés.
#[test]
fn everyone_eliminated_ends_the_game() {
    let (events, state) = close_round(&at_round(one_to_return(), 2, 1));
    assert_eq!(
        events[events.len() - 4..],
        [
            Event::RoundEnded { round: 1 },
            Event::HeroEliminated { player: A },
            Event::HeroEliminated { player: B },
            Event::GameEnded {
                reason: GameEndReason::EveryoneEliminated
            },
        ]
    );
    assert!(arcanum_core::pending_decision(&state).is_none());
    assert_eq!(final_standings(&state).winners, []);
}

// C9 — MKUE p. 22 : celui qui a annoncé la fin de la manche aussi.
#[test]
fn announcing_player_can_be_eliminated() {
    let state = placed(&at_round(one_to_return(), 2, 1), B, PLAIN);
    assert_eq!(picker(&state), A);
    let (events, state) = close_round(&state);
    assert_eq!(eliminated(&events), [A]);
    assert_eq!((state.round(), picker(&state)), (2, B));
}

/// La Bannière de protection de `player`, assignée à ses Paysans.
/// Assignée avant ce tour, qui commence (issue #533 : l'assigner empêcherait d'annoncer).
fn with_banner(state: &GameState, player: PlayerId) -> GameState {
    let peasants = UnitCard::new(Unit::Peasants, 1);
    let card = duel::banner();
    after(
        &recruited(state, player, peasants),
        &[
            Event::CardDrawn { player, card },
            Event::BannerAssigned {
                player,
                card,
                unit: peasants,
            },
            Event::TurnStarted {
                player: picker(state),
                turn: state.turn(),
            },
        ],
    )
}

// C10 — spec 055 : pas de bannière à reprendre pour un éliminé, ni à cette manche ni aux suivantes.
#[test]
fn eliminated_player_has_no_decision_left() {
    let state = placed(&at_round(one_to_return(), 2, 1), A, PLAIN);
    let (_, state) = close_round(&with_banner(&state, B));
    assert_eq!((state.round(), state.is_round_over()), (2, false));
    assert_eq!(picker(&state), A);
    let (_, state) = close_round(&with_tactics(state));
    assert_eq!((state.round(), state.is_round_over()), (3, false));
    assert_eq!(picker(&state), A);
    // Un survivant reprend encore la sienne.
    let state = placed(&at_round(one_to_return(), 2, 1), A, PLAIN);
    let (events, state) = close_round(&with_banner(&state, A));
    assert_eq!(eliminated(&events), [B]);
    assert_eq!((state.is_round_over(), picker(&state)), (true, A));
    let state = act(
        &state,
        Action::ReclaimBanners {
            banners: vec![duel::banner()],
        },
    );
    assert_eq!((state.round(), picker(&state)), (2, A));
}

/// État posé : la compétence `skill` de B au centre.
fn in_center(state: &GameState, skill: Skill, color: Option<ManaColor>) -> GameState {
    after(
        state,
        &[
            Event::SkillGained { player: B, skill },
            Event::SkillPlacedInCenter {
                player: B,
                skill,
                color,
            },
        ],
    )
}

// C11 — spec #206 : la nouvelle manche vide le centre.
#[test]
fn eliminated_player_frees_the_center() {
    let state = at_round(one_to_return().with_interactions(), 2, 1);
    let (_, state) = announce(&placed(&state, A, PLAIN));
    assert_eq!(picker(&state), B);
    let state = in_center(&state, Skill::SourceFreeze, None);
    assert_eq!(view(&state, A).dice_limit, 0);
    let (events, state) = pass_events(&state);
    assert_eq!(eliminated(&events), [B]);
    assert_eq!(view(&with_tactics(state), A).dice_limit, 1);
}

// C12 — carte *Keep*, *Other Player's Keeps* : la forteresse d'un absent.
#[test]
fn eliminated_players_keep_stays_defended() {
    let state = duel::keep_of_b_from(at_round(one_to_return(), 2, 1));
    let (events, state) = close_round(&placed(&state, B, PORTAL));
    assert_eq!(eliminated(&events), [B]);
    assert_eq!(state.shields().get(&KEEP), Some(&B));
    let state = with_tactics(state);
    assert_eq!(state.figure(A), Some(NEAR_KEEP));
    let events = events_of(&move_points(&state, 3), &Action::MoveHero { to: KEEP });
    let drawn = events
        .iter()
        .filter(|event| matches!(event, Event::DefenderPlaced { hex: KEEP, .. }));
    assert_eq!(drawn.count(), 1);
    assert!(events.contains(&Event::AssaultStarted {
        player: A,
        site: KEEP,
        from: NEAR_KEEP,
    }));
}

// C13 — MKUE p. 22 : seulement à la fin du premier Jour.
#[test]
fn portal_eliminates_only_once() {
    for round in [2, 3] {
        let (events, state) = close_round(&two_at(round, PORTAL, PLAIN));
        assert_eq!(eliminated(&events), [], "manche {round}");
        assert_eq!((state.round(), state.figure(A)), (round + 1, Some(PORTAL)));
    }
}

// C14 — MKUE p. 19 : le portail d'un autre scénario reste ouvert.
#[test]
fn portal_never_closes_in_other_scenarios() {
    let (events, state) = close_round(&at_round(Scenario::blitz_conquest(), 2, 1));
    assert_eq!(eliminated(&events), []);
    let state = with_tactics(state);
    assert_eq!((state.round(), state.figure(B)), (2, Some(PORTAL)));
    assert!(!legal(&state).contains(&attack_b()));
    assert!(!withdraws(&pass_events(&state).0));
}

// --- Portail fermé ---

// C15 — MKUE p. 7, 3.a : une plaine, 2 de Jour comme de Nuit.
#[test]
fn closed_portal_costs_like_a_plain() {
    for round in [2, 3] {
        let state = move_points(&two_at(round, PLAIN, FOREST), 2);
        let events = events_of(&state, &Action::MoveHero { to: PORTAL });
        assert!(events.contains(&Event::HeroMoved {
            player: A,
            from: PLAIN,
            to: PORTAL,
            cost: 2,
        }));
        assert!(!withdraws(&pass_events(&after(&state, &events)).0));
    }
}

// C16 — MKUE p. 12, 1 ; p. 6, 6.b.
#[test]
fn closed_portal_occupant_can_be_attacked() {
    let state = move_points(&two_at(2, PLAIN, PORTAL), 2);
    let state = act(&state, Action::MoveHero { to: PORTAL });
    assert!(legal(&state).contains(&attack_b()));
    assert!(!can_end_turn(&state));
}

/// A attaque B sur `hex` pendant la manche 2, et lui inflige 8 dégâts en mêlée.
fn beaten_on(hex: Hex) -> GameState {
    let deck = |state: &GameState, player| state.deck(player).to_vec();
    let state = two_at(2, FOREST, hex);
    let state = deck(&state, A).into_iter().fold(state, |state, card| {
        apply(state, &Event::CardDrawn { player: A, card })
    });
    duel::a_melee_eight(duel::act(
        &duel::attacked_on_from(state, hex),
        duel::attend(true),
    ))
}

// C17 — MKUE p. 13, 2.b.
#[test]
fn push_back_from_and_onto_the_closed_portal() {
    for (from, to) in [(PORTAL, PLAIN), (PLAIN, PORTAL)] {
        let state = beaten_on(from);
        let events = events_of(&state, &duel::assign(DuelTarget::PushBack(to)));
        assert!(events.contains(&Event::DuelDamageAssigned {
            target: DuelTarget::PushBack(to),
            cost: 2,
        }));
        let state = after(&state, &events);
        assert_eq!((state.figure(A), state.figure(B)), (Some(from), Some(to)));
    }
}

/// Dernière manche, B sur `b`, annonce la fin ; le dernier tour de A, à côté du portail, de quoi y
/// entrer, qu'il dépense.
fn last_turn_onto_the_portal(b: Hex) -> GameState {
    let state = pass(&two_at(4, PLAIN, b));
    assert_eq!(picker(&state), B);
    let state = move_points(&announce(&state).1, 2);
    assert_eq!(picker(&state), A);
    act(&state, Action::MoveHero { to: PORTAL })
}

// C30, C33 — MKUE p. 22, *Note* : le héros qui rejoint l'occupant ne tient pas encore le portail.
#[test]
fn portal_is_held_by_its_occupant_until_it_leaves() {
    let holder = |state: &GameState| {
        let seen = [A, B].map(|player| view(state, player).portal());
        assert_eq!(seen[0], seen[1]);
        seen[0]
    };
    let state = move_points(&two_at(4, PLAIN, PORTAL), 2);
    assert_eq!(holder(&state), Some(PortalState::Held(B)));
    let state = act(&state, Action::MoveHero { to: PORTAL });
    assert_eq!(holder(&state), Some(PortalState::Held(B)));
    // Pendant le combat, que le défenseur décide ou non.
    let state = act(&state, attack_b());
    assert_eq!(holder(&state), Some(PortalState::Held(B)));
    let state = act(&state, duel::attend(true));
    assert_eq!(holder(&state), Some(PortalState::Held(B)));
    // Après l'annonce, l'arrivant se retirera.
    assert_eq!(
        holder(&last_turn_onto_the_portal(PORTAL)),
        Some(PortalState::Held(B))
    );
    // L'occupant repoussé, puis l'arrivant seul.
    let state = act(
        &beaten_on(PORTAL),
        duel::assign(DuelTarget::PushBack(PLAIN)),
    );
    assert_eq!(holder(&state), Some(PortalState::Held(A)));
}

// C18 — MKUE p. 22, *Note* ; p. 12, 1.b ; p. 7, 8.e.
#[test]
fn occupied_portal_is_safe_after_the_announcement() {
    let state = last_turn_onto_the_portal(PORTAL);
    assert!(!legal(&state).contains(&attack_b()));
    let (events, state) = pass_events(&state);
    assert!(withdraws(&events));
    assert_eq!(state.figure(A), Some(PLAIN));
    assert_eq!(final_standings(&state).winners, [B]);
}

// C19 — MKUE p. 22, *The Winner*.
#[test]
fn free_portal_can_be_taken_on_the_last_turn() {
    let (events, state) = pass_events(&last_turn_onto_the_portal(FOREST));
    assert!(!withdraws(&events));
    assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
    assert_eq!(final_standings(&state).winners, [A]);
}

// L2 — MKUE p. 7, 7.d et 8.e : la retraite forcée remonte jusqu'à une case libre, portail fermé
// compris s'il l'est.
#[test]
fn closed_portal_is_safe_only_when_free() {
    let state = at_round(one_to_return(), 3, 2);
    // A part de la forêt, traverse le portail et s'arrête sur la case de B.
    let crossing = |state: &GameState, c: Hex| {
        let state = placed(&placed(state, B, PLAIN), C, c);
        // Un jeton retourné : pas d'attaque, donc la retraite forcée (MKUE p. 12, 1.d).
        let state = apply(state, &Event::RoundOrderTokenFlipped { player: B });
        let state = move_points(&placed(&state, A, FOREST), 4);
        let state = act(&state, Action::MoveHero { to: PORTAL });
        let state = act(&state, Action::MoveHero { to: PLAIN });
        pass(&state).figure(A)
    };
    assert_eq!(crossing(&state, KEEP), Some(PORTAL));
    assert_eq!(crossing(&state, PORTAL), Some(FOREST));
}

// --- Fin ---

// C20 — MKUE p. 22, *The Winner* ; p. 4, 5.a.
#[test]
fn hero_on_the_portal_wins_whatever_the_fame() {
    let state = duel::progressed(&two_at(4, PORTAL, PLAIN), B, 2, 1);
    let (_, state) = close_round(&state);
    assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
    let standings = final_standings(&state);
    assert!(standings.players[0].total < standings.players[1].total);
    assert_eq!(standings.winners, [A]);
    // Épique : deux manches de plus.
    for round in [4, 6] {
        let state = at_round(epic(), 2, round);
        let (_, state) = close_round(&placed(&state, B, PLAIN));
        let end = (round == 6).then_some(GameEndReason::LastRound);
        assert_eq!(state.game_end(), end, "manche {round}");
    }
}

// C21 — MKUE p. 22, *The Winner*.
#[test]
fn no_one_on_the_portal_no_winner() {
    let (_, state) = close_round(&two_at(4, FOREST, PLAIN));
    assert_eq!(state.game_end(), Some(GameEndReason::LastRound));
    assert_eq!(final_standings(&state).winners, []);
}

// --- Éliminé ---

// L3 — spec #206 : son Mana imposé, encore au centre, ne punit plus personne.
#[test]
fn eliminated_player_is_never_a_target() {
    let state = at_round(one_to_return().with_interactions(), 2, 1);
    let state = in_center(&state, Skill::ManaExploit, Some(RED));
    assert_eq!(state.payment_wounds(A, BLUE), 1);
    let state = apply(state, &Event::HeroEliminated { player: B });
    assert_eq!(state.payment_wounds(A, BLUE), 0);
}
