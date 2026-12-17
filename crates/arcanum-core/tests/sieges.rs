//! Spec #200 : sièges humains ou ordinateur dans la configuration et la vue (C1 à C3), et le tour
//! en cours d'un autre joueur, public, que l'écran montrera pendant le tour de l'ordinateur.

use arcanum_core::{
    Action, AiLevel, AiSeat, ConfigError, GameConfig, GameRngs, GameState, Hero, PlayerId,
    Scenario, Seat, SeatKind, apply, decide, legal_actions, new_game, pending_decision, view,
};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn two_players(seats: Vec<Seat>) -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        seats,
        ..GameConfig::solo(7, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

fn human_and_ai() -> Vec<Seat> {
    vec![
        Seat::Human,
        Seat::Ai(AiSeat {
            level: AiLevel::Random,
            seed: 7,
        }),
    ]
}

fn start(config: &GameConfig) -> GameState {
    new_game(config, &mut config.rngs())
        .iter()
        .fold(GameState::default(), apply)
}

// Spec #200, C1 (MKUE p. 3) : chaque vue porte la nature des sièges, sans la graine.
#[test]
fn view_shows_seat_kinds() {
    let state = start(&two_players(human_and_ai()));
    for player in [A, B] {
        assert_eq!(
            view(&state, player).seats,
            [SeatKind::Human, SeatKind::Ai(AiLevel::Random)]
        );
    }
}

// Spec #200, C2 : sans sièges, tous humains, comme une partie d'avant.
#[test]
fn empty_seats_mean_humans() {
    let config = two_players(Vec::new());
    assert_eq!(config.validate(), Ok(()));
    let state = start(&config);
    assert_eq!(view(&state, A).seats, [SeatKind::Human, SeatKind::Human]);
}

// Spec #200, C2 : une liste de sièges d'une autre longueur que les héros est refusée.
#[test]
fn seat_count_must_match() {
    assert_eq!(
        two_players(vec![Seat::Human]).validate(),
        Err(ConfigError::SeatCount)
    );
    assert_eq!(two_players(human_and_ai()).validate(), Ok(()));
}

// Spec #200, C3 : le siège n'entre dans aucun tirage du jeu.
#[test]
fn seats_do_not_change_setup() {
    let humans = start(&two_players(Vec::new()));
    let with_ai = start(&two_players(human_and_ai()));
    for player in [A, B] {
        let (h, a) = (view(&humans, player), view(&with_ai, player));
        assert_eq!(h.hand, a.hand);
        assert_eq!(h.map, a.map);
        assert_eq!(h.source, a.source);
        assert_eq!(h.offers, a.offers);
    }
}

// Spec #200 (Information cachée ; MKUE p. 3) : le tour en cours d'un autre joueur est public :
// cartes jouées, faits du tour, points et jetons.
#[test]
fn opponent_view_shows_current_turn() {
    let config = two_players(human_and_ai());
    let mut state = start(&config);
    let mut rngs = GameRngs::new(0);
    // On avance jusqu'à ce qu'un joueur ait posé une carte dans sa zone de jeu.
    let mut player = A;
    for _ in 0..200 {
        let Some(pending) = pending_decision(&state) else {
            break;
        };
        player = pending.player;
        if !state.play_area(player).is_empty() {
            break;
        }
        let legal = legal_actions(&state, player);
        let pick = legal
            .iter()
            .position(|action| matches!(action, Action::PlayCard { .. }))
            .unwrap_or(0);
        let events = decide(&state, player, &legal[pick], &mut rngs).expect("légale");
        state = events.iter().fold(state, apply);
    }
    assert!(!state.play_area(player).is_empty(), "une carte jouée");
    let other = if player == A { B } else { A };
    let seen = view(&state, other);
    let opponent = seen
        .opponents
        .iter()
        .find(|opponent| opponent.player == player)
        .expect("l'autre joueur");
    assert_eq!(opponent.play_area, state.play_area(player));
    assert_eq!(opponent.turn_facts, state.turn_facts(player));
    assert_eq!(opponent.move_points, state.move_points(player));
    assert_eq!(opponent.influence_points, state.influence_points(player));
    assert_eq!(opponent.mana_tokens, state.mana_tokens(player));
}

/// Choisit toujours la première action légale.
struct First(Option<usize>);

impl arcanum_core::Player for First {
    fn request(&mut self, _view: &arcanum_core::PlayerView, _legal: &[Action]) {
        self.0 = Some(0);
    }

    fn poll(&mut self) -> Option<usize> {
        self.0.take()
    }
}

// Spec #200, C23 (MKUE p. 5, *Reverting*) : la boucle dit qui a pris chacune des décisions
// reprenables, pour que l'écran reprenne avec celle d'un humain les réponses de l'ordinateur.
#[test]
fn runner_names_undoable_deciders() {
    let config = two_players(human_and_ai());
    let players: Vec<Box<dyn arcanum_core::Player>> =
        vec![Box::new(First(None)), Box::new(First(None))];
    let mut runner = arcanum_core::GameRunner::new(config, players);
    let mut checked = 0;
    for _ in 0..200 {
        runner.step().expect("aucune erreur");
        if runner.undo_status() == arcanum_core::UndoStatus::Possible {
            let last = runner
                .decision_log()
                .entries()
                .last()
                .expect("décision")
                .player;
            assert_eq!(runner.undo_deciders().first(), Some(&last));
            checked += 1;
        } else {
            assert!(runner.undo_deciders().is_empty());
        }
    }
    assert!(checked > 0, "des décisions reprenables");
}
