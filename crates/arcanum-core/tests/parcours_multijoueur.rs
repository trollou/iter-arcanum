//! Parcours de bout en bout de la spec #191 (C28, ADR 0006) : Première reconnaissance à deux
//! joueurs, Arythea et Tovak, jouée par l'explorateur scripté (spec 049) pour chacun jusqu'à la
//! fin de la partie.

mod support;

use arcanum_core::{Event, GameConfig, Hero, PlayerId, Scenario};
use support::{Parcours, all_events};

/// Graine du parcours ; `balayer_les_graines` dit lesquelles passent.
const SEED: u64 = 0;
/// Borne des tours d'une partie : au-delà, l'explorateur tourne en rond.
const MAX_TURNS: usize = 400;

fn config(seed: u64) -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        ..GameConfig::solo(seed, Scenario::first_reconnaissance(), Hero::Arythea)
    }
}

/// La partie jouée jusqu'au bout par l'explorateur, pour chaque joueur à son tour.
fn played(seed: u64) -> Parcours {
    let mut parcours = Parcours::with_players(config(seed));
    for _ in 0..MAX_TURNS {
        if parcours.is_finished() {
            return parcours;
        }
        parcours.explorer_turn();
    }
    panic!("la partie n'est pas finie après {MAX_TURNS} tours");
}

/// Les tours de chaque manche, dans l'ordre : le joueur de chaque tour commencé ou passé, et
/// l'ordre du tour de la manche. Un tour passé (MKUE p. 6, 3.d) compte comme un tour.
fn rounds(events: &[Event]) -> Vec<(Vec<PlayerId>, Vec<PlayerId>)> {
    let mut rounds: Vec<(Vec<PlayerId>, Vec<PlayerId>)> = Vec::new();
    for event in events {
        match event {
            Event::RoundOrderSet { order } => rounds.push((order.clone(), Vec::new())),
            Event::TurnStarted { player, .. } | Event::TurnForfeited { player } => {
                let (_, turns) = rounds.last_mut().expect("ordre du tour posé avant un tour");
                turns.push(*player);
            }
            _ => {}
        }
    }
    rounds
}

fn parcours(seed: u64) {
    let mut parcours = played(seed);
    let events = all_events(&parcours);
    let rounds = rounds(&events);

    // MKUE p. 18 : trois manches au plus à plusieurs.
    assert!(
        !rounds.is_empty() && rounds.len() <= 3,
        "{} manches",
        rounds.len()
    );
    for (round, (order, turns)) in rounds.iter().enumerate() {
        // Chaque joueur joue au moins un tour par manche.
        for player in order {
            assert!(
                turns.contains(player),
                "manche {} : {player:?} n'a pas joué",
                round + 1
            );
        }
        // MKUE p. 4, 4.a : les tours suivent l'ordre du tour, puis on recommence.
        for (index, player) in turns.iter().enumerate() {
            assert_eq!(
                *player,
                order[index % order.len()],
                "manche {} : tour {} hors de l'ordre du tour",
                round + 1,
                index + 1
            );
        }
    }

    // MKUE p. 18, *Scoring* : un décompte par joueur et au moins un vainqueur.
    let view = parcours.view();
    assert!(view.game_end.is_some());
    let scores = view.final_scores.expect("décompte final à plusieurs");
    assert_eq!(scores.players.len(), 2);
    assert!(!scores.winners.is_empty());
    assert!(parcours.is_finished());
}

// C28 — MKUE p. 18 ; p. 4, 4.a.
#[test]
fn premiere_reconnaissance_a_deux() {
    parcours(SEED);
}

/// Spec #191, « Départ et préconditions » : à lancer à la main
/// (`cargo test -p arcanum-core --test parcours_multijoueur -- --ignored --nocapture`) ; joue le
/// parcours sur les graines 0 à 19 et dit pourquoi les autres échouent.
#[test]
#[ignore]
fn balayer_les_graines() {
    let passed = support::sweep_seeds(0..20, parcours);
    assert!(!passed.is_empty());
}
