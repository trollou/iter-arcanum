//! Issue #305 : la pioche arrêtée par Longue Nuit se referme, même pour un défenseur qui finit
//! son tour pendant celui de l'agresseur (spec #194, D2).

use arcanum_core::{
    Action, Event, GameConfig, GameState, Hero, PlayerId, Scenario, apply, decide, legal_actions,
    new_game, pending_decision,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Quatre joueurs qui choisissent au hasard (graine 5, Conquête totale), comme dans le constat de
/// l'issue : la partie est jouée jusqu'à son terme ; chaque pioche arrêtée est close par la
/// réponse de son joueur, avant que quiconque d'autre ne joue.
#[test]
fn stopped_draw_is_answered_by_its_player_before_anyone_else_plays() {
    // MKUE p. 11, 7.d (note) ; spec 060, Q5.
    let config = GameConfig {
        heroes: vec![Hero::Arythea, Hero::Goldyx, Hero::Norowas, Hero::Tovak],
        ..GameConfig::solo(5, Scenario::full_conquest(), Hero::Arythea)
    };
    let mut rngs = config.rngs();
    let mut state = new_game(&config, &mut rngs)
        .iter()
        .fold(GameState::default(), apply);
    let mut choosers: Vec<ChaCha8Rng> = (0..4).map(|i| ChaCha8Rng::seed_from_u64(50 + i)).collect();
    let mut waiting: Option<PlayerId> = None;
    let mut stops = 0;
    for _ in 0..20_000 {
        let Some(pending) = pending_decision(&state) else {
            break;
        };
        if let Some(stopped) = waiting {
            assert_eq!(
                pending.player, stopped,
                "la pioche arrêtée attend son joueur"
            );
        }
        let mut legal = legal_actions(&state, pending.player);
        let busy: Vec<Action> = legal
            .iter()
            .filter(|a| !matches!(a, Action::EndTurn { .. } | Action::AnnounceEndOfRound))
            .cloned()
            .collect();
        if !busy.is_empty() {
            legal = busy;
        }
        let pick = choosers[pending.player.0 as usize].random_range(0..legal.len());
        let events = decide(&state, pending.player, &legal[pick], &mut rngs).expect("légale");
        for event in &events {
            match event {
                Event::DrawStopped { player, missing } if *missing > 0 => {
                    stops += 1;
                    waiting = Some(*player);
                }
                Event::DrawStopped { .. } => waiting = None,
                _ => {}
            }
        }
        if matches!(legal[pick], Action::DeclineLongNight | Action::UseLongNight) {
            waiting = None;
        }
        state = events.iter().fold(state, apply);
    }
    assert!(stops > 0, "la graine doit arrêter au moins une pioche");
    assert!(
        pending_decision(&state).is_none(),
        "la partie finit sans boucle"
    );
}
