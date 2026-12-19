//! Spec #201 : le joueur heuristique des niveaux Facile et Normal (paramètres, niveaux).

use arcanum_core::{
    AiLevel, AiSeat, EventLog, GameConfig, GameRunner, Hero, Player, Scenario, Seat, StepOutcome,
};
use arcanum_players::ai_player;
use arcanum_players::heuristic::{AiParams, AiParamsError};

fn normal() -> AiParams {
    AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal")
}

// C11 — Les paramètres embarqués se lisent et passent la validation.
#[test]
fn embedded_params_are_valid() {
    let easy = AiParams::embedded(AiLevel::Easy).expect("paramètres de Facile");
    assert_eq!(easy.planner.horizon, Some(1));
    assert!(easy.planner.noise > 0.0);
    let normal = normal();
    assert_eq!(normal.planner.horizon, None);
    assert!(normal.planner.beam_width >= 2);
    assert_eq!(normal.planner.noise, 0.0);
    assert_eq!(easy.validate(), Ok(()));
    assert_eq!(normal.validate(), Ok(()));
    assert!(AiParams::embedded(AiLevel::Random).is_none());
}

// C12 — Chaque règle de cohérence refuse sa valeur fautive.
#[test]
fn invalid_params_are_refused() {
    let refused = |change: fn(&mut AiParams)| {
        let mut params = normal();
        change(&mut params);
        params.validate()
    };
    assert_eq!(
        refused(|p| p.planner.beam_width = 0),
        Err(AiParamsError::BeamWidth)
    );
    assert_eq!(
        refused(|p| p.planner.max_nodes = 0),
        Err(AiParamsError::MaxNodes)
    );
    assert_eq!(
        refused(|p| p.planner.horizon = Some(0)),
        Err(AiParamsError::Horizon)
    );
    assert_eq!(
        refused(|p| p.planner.noise = -1.0),
        Err(AiParamsError::Noise(-1.0))
    );
    assert!(matches!(
        refused(|p| p.note.cities = f64::NAN),
        Err(AiParamsError::NotFinite(field)) if field.contains("cities")
    ));
    assert!(matches!(
        refused(|p| {
            p.frontier.enemies.insert(
                arcanum_core::EnemyColor::Red,
                arcanum_players::heuristic::EnemyValue {
                    base: f64::INFINITY,
                    per_level: 0.0,
                },
            );
        }),
        Err(AiParamsError::NotFinite(_))
    ));
    // Le texte : RON mal formé, puis fichier illisible.
    assert!(matches!(
        AiParams::from_ron("(planner: ("),
        Err(AiParamsError::Ron(_))
    ));
    assert!(matches!(
        AiParams::load(std::path::Path::new("/nulle/part/parametres.ron")),
        Err(AiParamsError::Read(_))
    ));
    // La validation passe aussi par la lecture.
    let text = ron::to_string(&{
        let mut params = normal();
        params.planner.beam_width = 0;
        params
    })
    .expect("écriture RON");
    assert_eq!(AiParams::from_ron(&text), Err(AiParamsError::BeamWidth));
}

// --- Niveaux ---

fn seat(level: AiLevel, seed: u64) -> AiSeat {
    AiSeat { level, seed }
}

fn reconnaissance(level: AiLevel) -> GameConfig {
    GameConfig {
        seats: vec![Seat::Ai(seat(level, 5))],
        ..GameConfig::solo(9, Scenario::first_reconnaissance(), Hero::Goldyx)
    }
}

/// Joue au plus `decisions` décisions de la partie : le journal.
fn played(runner: &mut GameRunner, decisions: usize) -> EventLog {
    for _ in 0..decisions {
        match runner.step().expect("aucune erreur du moteur") {
            StepOutcome::Advanced => {}
            StepOutcome::Finished => break,
            StepOutcome::Waiting { player } => panic!("{player:?} n'a pas répondu"),
        }
    }
    runner.log().clone()
}

fn runner_for(config: &GameConfig, resume_point: u64) -> GameRunner {
    let Seat::Ai(ai) = config.seats[0] else {
        panic!("siège automatique");
    };
    GameRunner::new(
        config.clone(),
        vec![ai_player(&ai, resume_point) as Box<dyn Player>],
    )
}

// C13 — Spec #200, C5 : Facile et Normal sont joués par un joueur qui simule, toujours le même
// pour le même siège.
#[test]
fn heuristic_player_is_deterministic() {
    assert!(ai_player(&seat(AiLevel::Easy, 1), 0).simulates());
    assert!(ai_player(&seat(AiLevel::Normal, 1), 0).simulates());
    assert!(!ai_player(&seat(AiLevel::Random, 1), 0).simulates());
    for level in [AiLevel::Easy, AiLevel::Normal] {
        let config = reconnaissance(level);
        let first = played(&mut runner_for(&config, 0), 60);
        let second = played(&mut runner_for(&config, 0), 60);
        assert_eq!(first, second, "{level:?}");
    }
}

// C13 — Spec #200, C6 : rechargée à mi-chemin, la partie rejoue la même suite.
#[test]
fn reload_replays_same_moves() {
    let config = reconnaissance(AiLevel::Normal);
    let mut runner = runner_for(&config, 0);
    let halfway = played(&mut runner, 30);
    let resume_point = halfway.len() as u64;
    let suites: Vec<EventLog> = (0..2)
        .map(|_| {
            let Seat::Ai(ai) = config.seats[0] else {
                panic!("siège automatique");
            };
            let mut resumed = GameRunner::resume(
                halfway.clone(),
                runner.rng_positions(),
                vec![ai_player(&ai, resume_point) as Box<dyn Player>],
            )
            .expect("reprise");
            assert!(ai_player(&ai, resume_point).simulates());
            played(&mut resumed, 30)
        })
        .collect();
    assert!(suites[0].len() > halfway.len(), "la partie a continué");
    assert_eq!(suites[0], suites[1]);
}
