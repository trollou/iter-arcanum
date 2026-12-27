//! Spec #304 : le réglage des poids par auto-jeu (SPSA). À chaque essai, tous les poids sont multipliés ou
//! divisés au hasard par le même facteur ; les deux variantes opposées jouent la même graine, et les poids
//! avancent un peu vers celle qui gagne.

pub mod args;
mod plan;

pub use plan::{PlanError, TuningPlan};

use std::collections::BTreeMap;
use std::path::PathBuf;

use arcanum_core::{AiLevel, Scenario, ScenarioId};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::arena::series::TUNING_SEEDS;
use crate::arena::{
    ArenaConfig, ArenaReport, GameOutcome, SeatParams, SeatResult, SeatSpec, player_counts,
    run_many,
};
use crate::heuristic::AiParams;

/// Deux variantes opposées, à comparer sur une graine.
#[derive(Clone, Debug)]
pub struct Trial {
    pub seed: u64,
    pub plus: AiParams,
    pub minus: AiParams,
}

/// Le gain de `plus` sur `minus`, entre -1 et 1, ou l'anomalie qui a gâché l'essai.
pub type Verdict = Result<f64, String>;

/// Où en est un réglage, ou son résultat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    pub games: u64,
    pub weights: BTreeMap<String, f64>,
    /// La graine et l'anomalie des essais laissés de côté.
    pub anomalies: Vec<(u64, String)>,
}

/// Un poids moyen de plusieurs réglages.
#[derive(Clone, Debug, PartialEq)]
pub struct Average {
    pub name: String,
    pub value: f64,
    /// L'écart type des réglages, en facteur : à 1,2, ils tiennent en gros entre 1,2 fois moins et 1,2 fois plus.
    /// `None` pour un seul réglage.
    pub spread: Option<f64>,
}

/// Les essais d'une fournée : les poids n'avancent qu'à sa fin, et ses parties se jouent en parallèle.
const TRIALS: u64 = 6;
/// Graines réservées à un réglage : deux machines n'en partagent aucune.
const SEEDS_PER_RUN: u64 = 10_000_000;
/// Un écart de score de tant de points compte pour les trois quarts d'un écart sans limite.
const SCORE_SCALE: f64 = 25.0;
/// Un poids ne s'éloigne pas de plus de e^2,5 (douze fois) de son départ.
const MAX_DRIFT: f64 = 2.5;

/// Vrai si les deux variantes s'opposent dans une même partie ; sinon chacune joue de son côté.
fn face_to_face(scenario: ScenarioId) -> bool {
    seats(scenario) == 2 && !Scenario::of(scenario).team()
}

fn seats(scenario: ScenarioId) -> usize {
    if player_counts(scenario).contains(&2) {
        2
    } else {
        1
    }
}

impl Trial {
    /// Les deux parties de l'essai, sur la même graine : les variantes face à face, places échangées ;
    /// sans adversaire, une partie chacune.
    pub fn games(&self, scenario: ScenarioId) -> [ArenaConfig; 2] {
        let game = |players: Vec<&AiParams>| {
            let seat = |params: &AiParams| {
                Some(SeatParams {
                    path: PathBuf::new(),
                    params: params.clone(),
                })
            };
            ArenaConfig {
                seed: self.seed,
                params: players.iter().map(|params| seat(params)).collect(),
                ..ArenaConfig::new(
                    scenario,
                    vec![SeatSpec::Level(AiLevel::Normal); players.len()],
                )
            }
        };
        let (plus, minus) = (&self.plus, &self.minus);
        if face_to_face(scenario) {
            [game(vec![plus, minus]), game(vec![minus, plus])]
        } else {
            let seats = seats(scenario);
            [game(vec![plus; seats]), game(vec![minus; seats])]
        }
    }
}

/// Ce que des sièges d'une même variante ont fait : la part de victoires et le score moyen.
fn result(seats: &[SeatResult]) -> (f64, f64) {
    let mean = |value: fn(&SeatResult) -> f64| {
        seats.iter().map(value).sum::<f64>() / seats.len().max(1) as f64
    };
    (
        mean(|seat| f64::from(u8::from(seat.won.unwrap_or(false)))),
        mean(|seat| seat.score.unwrap_or(0) as f64),
    )
}

/// Le gain de `mine` sur `other` : pour moitié la victoire, pour moitié l'écart de score adouci.
fn edge(mine: &[SeatResult], other: &[SeatResult]) -> f64 {
    let ((won, score), (lost, against)) = (result(mine), result(other));
    0.5 * (won - lost) + 0.5 * ((score - against) / SCORE_SCALE).tanh()
}

/// Le verdict des deux parties d'un essai. Une anomalie le gâche en entier : l'autre partie, seule,
/// donnerait l'avantage de sa place.
pub fn verdict(scenario: ScenarioId, reports: &[ArenaReport]) -> Verdict {
    let mut games = Vec::new();
    for game in reports.iter().flat_map(|report| &report.games) {
        if game.outcome != GameOutcome::Finished {
            return Err(format!("{:?}", game.outcome));
        }
        games.push(game.seats.as_slice());
    }
    match games[..] {
        [[plus, minus], [minus_first, plus_second]] if face_to_face(scenario) => {
            let one = |seat: &SeatResult, other: &SeatResult| {
                edge(std::slice::from_ref(seat), std::slice::from_ref(other))
            };
            Ok((one(plus, minus) + one(plus_second, minus_first)) / 2.0)
        }
        [plus, minus] => Ok(edge(plus, minus)),
        _ => Err("a game of the trial is missing".to_string()),
    }
}

/// Joue des essais dans l'arène.
pub fn play(scenario: ScenarioId, trials: &[Trial], threads: usize) -> Vec<Verdict> {
    let games: Vec<ArenaConfig> = trials
        .iter()
        .flat_map(|trial| trial.games(scenario))
        .collect();
    run_many(&games, threads)
        .chunks(2)
        .map(|reports| verdict(scenario, reports))
        .collect()
}

/// Règle les poids de `plan` sur `games` parties : `judge` rend le verdict de chaque essai d'une fournée,
/// `save` reçoit les poids à chaque dixième du réglage.
pub fn tune(
    plan: &TuningPlan,
    games: u64,
    seed: u64,
    mut judge: impl FnMut(&[Trial]) -> Vec<Verdict>,
    mut save: impl FnMut(&Tuning),
) -> Tuning {
    // Invariant : `TuningPlan::from_ron` a validé les poids de départ.
    let base = plan.base().expect("plan validé");
    let trials = games.div_ceil(2);
    let rounds = trials.div_ceil(TRIALS);
    let first_seed = TUNING_SEEDS.saturating_add(seed.saturating_mul(SEEDS_PER_RUN));
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    // L'écart de chaque poids à son départ, en logarithme, et sa moyenne sur la seconde moitié.
    let mut drift = vec![0.0; plan.weights.len()];
    let mut mean = Vec::new();
    let mut averaged = 0.0;
    let mut tuning = Tuning {
        games: 0,
        weights: BTreeMap::new(),
        anomalies: Vec::new(),
    };
    let mut done = 0;
    for round in 0..rounds {
        let mut directions = Vec::new();
        let batch: Vec<Trial> = (done..trials.min(done + TRIALS))
            .map(|trial| {
                let direction: Vec<f64> = drift
                    .iter()
                    .map(|_| if rng.random() { 1.0 } else { -1.0 })
                    .collect();
                let variant = |side: f64| {
                    let moved = drift.iter().zip(&direction);
                    let moved = moved.map(|(x, d)| x + side * plan.spread * d);
                    plan.moved(&base, &moved.collect::<Vec<_>>())
                };
                let (plus, minus) = (variant(1.0), variant(-1.0));
                directions.push(direction);
                Trial {
                    seed: first_seed.saturating_add(trial),
                    plus,
                    minus,
                }
            })
            .collect();
        done += batch.len() as u64;
        let step = plan.step / (1.0 + round as f64 / 400.0).powf(0.6);
        for ((trial, direction), verdict) in batch.iter().zip(directions).zip(judge(&batch)) {
            match verdict {
                Ok(gain) => {
                    for (x, d) in drift.iter_mut().zip(direction) {
                        *x += step * gain * d / (2.0 * plan.spread);
                        *x = x.clamp(-MAX_DRIFT, MAX_DRIFT);
                    }
                }
                Err(anomaly) => tuning.anomalies.push((trial.seed, anomaly)),
            }
        }
        if 2 * (round + 1) > rounds {
            averaged += 1.0;
            mean.resize(drift.len(), 0.0);
            for (mean, x) in mean.iter_mut().zip(&drift) {
                *mean += (x - *mean) / averaged;
            }
        }
        // Le dixième franchi pendant cette fournée.
        if 10 * (round + 1) / rounds > 10 * round / rounds {
            let reached = if mean.is_empty() { &drift } else { &mean };
            let mut params = plan.moved(&base, reached);
            tuning.games = 2 * done;
            tuning.weights = plan
                .weights
                .iter()
                .filter_map(|name| Some((name.clone(), *params.weight_mut(name)?)))
                .collect();
            save(&tuning);
        }
    }
    tuning
}

/// La moyenne géométrique de plusieurs réglages des mêmes poids.
pub fn average(runs: &[Tuning]) -> Result<Vec<Average>, String> {
    let Some(first) = runs.first() else {
        return Err("no run to average".to_string());
    };
    if runs
        .iter()
        .any(|run| !run.weights.keys().eq(first.weights.keys()))
    {
        return Err("the runs do not tune the same weights".to_string());
    }
    let one = |(name, value): (&String, &f64)| {
        let logs: Vec<f64> = runs
            .iter()
            .filter_map(|run| run.weights.get(name))
            .map(|value| value.abs().ln())
            .collect();
        let count = logs.len() as f64;
        let mean = logs.iter().sum::<f64>() / count;
        let spread = (logs.len() > 1).then(|| {
            let variance = logs.iter().map(|log| (log - mean).powi(2)).sum::<f64>() / (count - 1.0);
            variance.sqrt().exp()
        });
        Average {
            name: name.clone(),
            value: mean.exp().copysign(*value),
            spread,
        }
    };
    Ok(first.weights.iter().map(one).collect())
}
