//! Spec #200 : les sièges voyagent avec la sauvegarde (C9) ; une partie de l'ordinateur rechargée
//! reprend toujours la même suite (C6).

use std::path::PathBuf;

use arcanum_core::{
    AiLevel, AiSeat, GameConfig, GameRunner, Hero, Player, Scenario, Seat, StepOutcome,
};
use arcanum_persistance::{SaveGame, load};
use arcanum_players::ai_player;

const SAVED_AT: &str = "2026-12-17T20:00:00+01:00";

fn ai(seed: u64) -> Seat {
    Seat::Ai(AiSeat {
        level: AiLevel::Random,
        seed,
    })
}

fn config(seats: Vec<Seat>) -> GameConfig {
    GameConfig {
        heroes: vec![Hero::Arythea, Hero::Tovak],
        seats,
        ..GameConfig::solo(3, Scenario::blitz_conquest(), Hero::Arythea)
    }
}

/// Les joueurs automatiques des sièges, graine par le point de reprise.
fn players(config: &GameConfig, resume_point: u64) -> Vec<Box<dyn Player>> {
    config
        .seats
        .iter()
        .map(|seat| match seat {
            Seat::Ai(seat) => ai_player(seat, resume_point) as Box<dyn Player>,
            Seat::Human => panic!("sièges automatiques seulement"),
        })
        .collect()
}

/// Avance de `decisions` décisions au plus.
fn play(runner: &mut GameRunner, decisions: usize) {
    for _ in 0..decisions {
        match runner.step().expect("aucune erreur du moteur") {
            StepOutcome::Advanced => {}
            StepOutcome::Finished => return,
            StepOutcome::Waiting { player } => panic!("{player:?} n'a pas répondu"),
        }
    }
}

// Spec #200, C6 : sauvegardée après 40 décisions puis rechargée deux fois, la partie de deux
// sièges aléatoires donne deux fois la même suite.
#[test]
fn resumed_random_game_is_reproducible() {
    let config = config(vec![ai(30), ai(31)]);
    let mut runner = GameRunner::new(config.clone(), players(&config, 0));
    play(&mut runner, 40);
    let saved = SaveGame::from_runner(&runner, SAVED_AT).expect("sauvegarde");
    let resume_point = runner.log().len() as u64;
    let suites: Vec<_> = (0..2)
        .map(|_| {
            let mut resumed = saved
                .clone()
                .resume(players(&config, resume_point))
                .expect("reprise");
            play(&mut resumed, 60);
            resumed.log().clone()
        })
        .collect();
    assert!(suites[0].len() > runner.log().len(), "la partie a continué");
    assert_eq!(suites[0], suites[1]);
}

// Spec #200, C9 : une partie Humain + Hasard rechargée garde ses sièges et la graine de
// l'ordinateur.
#[test]
fn seats_survive_save() {
    let seats = vec![Seat::Human, ai(77)];
    let config = config(seats.clone());
    let runner = GameRunner::new(config, Vec::new());
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(&runner, SAVED_AT).expect("sauvegarde");
    let path = arcanum_persistance::save(dir.path(), "sieges", &game).expect("écriture");
    let reloaded = load(&path)
        .expect("lecture")
        .resume(Vec::new())
        .expect("reprise");
    assert_eq!(reloaded.state().seats(), seats.as_slice());
}

// Spec #200, C9 : une sauvegarde de la v0.5.0 (témoin) se charge avec des sièges tous humains.
#[test]
fn old_saves_load_with_human_seats() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/temoins/v0.5.0/ecran-partage-tour.json");
    let runner = load(&path)
        .expect("témoin lisible")
        .resume(Vec::new())
        .expect("reprise");
    let seats = runner.state().seats();
    assert!(seats.len() > 1, "une partie à plusieurs");
    assert!(seats.iter().all(|seat| *seat == Seat::Human));
}

// Spec #313, C6 : la défausse et le tour précédent de l'autre joueur se reconstruisent depuis le
// journal ; le format des sauvegardes ne change pas (empreinte de `format.rs` inchangée).
#[test]
fn previous_turn_rebuilt_on_load() {
    use arcanum_core::{Event, PlayerId, view};
    let config = config(vec![ai(40), ai(41)]);
    let mut runner = GameRunner::new(config.clone(), players(&config, 0));
    let other = PlayerId(1);
    while !runner
        .log()
        .entries()
        .iter()
        .any(|entry| entry.event == Event::TurnEnded { player: other })
    {
        play(&mut runner, 1);
    }
    let seen = |runner: &GameRunner| {
        view(runner.state(), PlayerId(0))
            .opponents
            .into_iter()
            .find(|opponent| opponent.player == other)
            .map(|opponent| (opponent.discard, opponent.previous_turn))
            .expect("l'autre joueur dans la vue")
    };
    let before = seen(&runner);
    assert!(before.1.is_some() || !before.0.is_empty());
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(&runner, SAVED_AT).expect("sauvegarde");
    let path = arcanum_persistance::save(dir.path(), "tour-precedent", &game).expect("écriture");
    let reloaded = load(&path)
        .expect("lecture")
        .resume(Vec::new())
        .expect("reprise");
    assert_eq!(seen(&reloaded), before);
}

// Spec #201, C30 : un siège Normal sauvegardé puis rechargé garde son niveau (les sièges Hasard
// d'avant gardent leur forme, empreinte de `format.rs`).
#[test]
fn normal_seat_survives_save() {
    let seats = vec![
        Seat::Human,
        Seat::Ai(AiSeat {
            level: AiLevel::Normal,
            seed: 78,
        }),
    ];
    let runner = GameRunner::new(config(seats.clone()), Vec::new());
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(&runner, SAVED_AT).expect("sauvegarde");
    let path = arcanum_persistance::save(dir.path(), "normal", &game).expect("écriture");
    let reloaded = load(&path)
        .expect("lecture")
        .resume(Vec::new())
        .expect("reprise");
    assert_eq!(reloaded.state().seats(), seats.as_slice());
}

// Spec #303, C10 : de même pour Difficile et Expert.
#[test]
fn hard_seat_survives_save() {
    let seat = |level, seed| Seat::Ai(AiSeat { level, seed });
    let seats = vec![seat(AiLevel::Hard, 78), seat(AiLevel::Expert, 79)];
    let runner = GameRunner::new(config(seats.clone()), Vec::new());
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = SaveGame::from_runner(&runner, SAVED_AT).expect("sauvegarde");
    let path = arcanum_persistance::save(dir.path(), "difficile", &game).expect("écriture");
    let reloaded = load(&path)
        .expect("lecture")
        .resume(Vec::new())
        .expect("reprise");
    assert_eq!(reloaded.state().seats(), seats.as_slice());
}
