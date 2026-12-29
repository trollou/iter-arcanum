//! Spec #426 : l'entraînement du juge. L'ordinateur joue des parties ; chaque tour donne une position et le score
//! final de la partie, dont une régression linéaire tire les coefficients.

pub mod args;
mod plan;
mod sums;

pub use plan::{Generation, PlanError, TrainingPlan};
pub use sums::{Row, Sums, Trained, TrainingError};

use std::sync::{Arc, Mutex, PoisonError};

use arcanum_core::{Action, Player, PlayerView, Simulator};

use crate::arena::series::TRAINING_SEEDS;
use crate::arena::{ArenaConfig, GameOutcome, GameReport, PlayerFactory, SeatSpec, run_many};
use crate::search::Target;

/// Graines réservées à un lot : deux machines n'en partagent aucune.
const SEEDS_PER_RUN: u64 = 10_000_000;
/// Et à une génération du plan.
const SEEDS_PER_GENERATION: u64 = 1_000_000;

/// Les positions d'un joueur, au fil de sa partie.
type Rows = Arc<Mutex<Vec<Row>>>;

/// Un joueur dont on note la position au début de chaque tour.
struct Observed {
    inner: Box<dyn Player + Send>,
    predicts: Target,
    rows: Rows,
    turn: Option<(u32, u32)>,
}

impl Observed {
    fn see(&mut self, view: &PlayerView) {
        let turn = Some((view.round, view.turn));
        if self.turn == turn || view.figure.is_none() {
            return;
        }
        self.turn = turn;
        let row = Row {
            round: view.round,
            features: self.predicts.features(view),
        };
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        rows.push(row);
    }
}

impl Player for Observed {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.see(view);
        self.inner.request(view, legal_actions);
    }

    fn poll(&mut self) -> Option<usize> {
        self.inner.poll()
    }

    fn simulates(&self) -> bool {
        self.inner.simulates()
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        self.see(view);
        self.inner
            .request_with_simulator(view, legal_actions, simulator);
    }
}

/// Une partie à jouer pour apprendre.
struct Lesson {
    config: ArenaConfig,
    weight: f64,
    seats: Vec<Rows>,
}

impl Lesson {
    fn new(plan: &TrainingPlan, generation: &Generation, seed: u64) -> Lesson {
        let seats: Vec<Rows> = generation.players.iter().map(|_| Rows::default()).collect();
        let watched = |(make, rows): (&PlayerFactory, &Rows)| {
            let (make, rows, predicts) = (make.clone(), rows.clone(), plan.predicts);
            SeatSpec::Custom {
                name: "training".to_string(),
                make: Arc::new(move |seed| {
                    Box::new(Observed {
                        inner: make(seed),
                        predicts,
                        rows: rows.clone(),
                        turn: None,
                    })
                }),
            }
        };
        let players = generation.players.iter().zip(&seats).map(watched).collect();
        Lesson {
            config: ArenaConfig {
                seed,
                ..ArenaConfig::new(plan.scenario, players)
            },
            weight: generation.weight,
            seats,
        }
    }

    /// Ajoute la partie jouée aux sommes, ou son anomalie.
    fn learn(&self, game: &GameReport, sums: &mut Sums) {
        let scores: Option<Vec<f64>> = game
            .seats
            .iter()
            .map(|seat| seat.score.map(|score| score as f64))
            .collect();
        match (&game.outcome, scores) {
            (GameOutcome::Finished, Some(scores)) => {
                let read = |rows: &Rows| {
                    let mut rows = rows.lock().unwrap_or_else(PoisonError::into_inner);
                    std::mem::take(&mut *rows)
                };
                let seats: Vec<Vec<Row>> = self.seats.iter().map(read).collect();
                sums.add_game(self.config.seed, self.weight, &seats, &scores);
            }
            (GameOutcome::Finished, None) => {
                let reason = "no score in this scenario".to_string();
                sums.anomalies.push((self.config.seed, reason));
            }
            (outcome, _) => {
                let reason = format!("{outcome:?}");
                sums.anomalies.push((self.config.seed, reason));
            }
        }
    }
}

/// Les graines d'un lot : celles de chaque partie de chaque génération du plan.
pub fn seeds(plan: &TrainingPlan, seed: u64) -> Vec<Vec<u64>> {
    let first = TRAINING_SEEDS.saturating_add(seed.saturating_mul(SEEDS_PER_RUN));
    let starts = (0..).map(|index: u64| first + index * SEEDS_PER_GENERATION);
    let generations = plan.generations.iter().zip(starts);
    generations
        .map(|(generation, start)| (start..start + generation.games).collect())
        .collect()
}

/// Joue le lot `seed` du plan ; `save` reçoit les sommes à chaque dixième des parties.
pub fn train(plan: &TrainingPlan, seed: u64, threads: usize, mut save: impl FnMut(&Sums)) -> Sums {
    let games = plan.generations.iter().zip(seeds(plan, seed));
    let lessons: Vec<(&Generation, u64)> = games
        .flat_map(|(generation, seeds)| seeds.into_iter().map(move |seed| (generation, seed)))
        .collect();
    let mut sums = Sums::new(plan.predicts, plan.scenario);
    for batch in lessons.chunks(lessons.len().div_ceil(10).max(1)) {
        let lessons: Vec<Lesson> = batch
            .iter()
            .map(|(generation, seed)| Lesson::new(plan, generation, *seed))
            .collect();
        let configs: Vec<ArenaConfig> = lessons.iter().map(|one| one.config.clone()).collect();
        // Dans l'ordre des parties, quel que soit le nombre de fils : mêmes sommes, arrondis compris.
        for (lesson, report) in lessons.iter().zip(run_many(&configs, threads)) {
            for game in &report.games {
                lesson.learn(game, &mut sums);
            }
        }
        save(&sums);
    }
    sums
}
