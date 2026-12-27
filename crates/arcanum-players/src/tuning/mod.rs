//! Spec #304 : le réglage des poids par auto-jeu (SPSA). À chaque essai, tous les poids sont multipliés ou
//! divisés au hasard par le même facteur ; les deux variantes opposées jouent la même graine, et les poids
//! avancent un peu vers celle qui gagne.

pub mod args;
mod plan;

pub use plan::{PlanError, TuningPlan};

use std::collections::BTreeMap;

use arcanum_core::{AiLevel, Scenario, ScenarioId};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::arena::series::TUNING_SEEDS;
use crate::arena::{ArenaConfig, ArenaReport, SeatParams, SeatSpec, player_counts, run_many};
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

impl Trial {
    /// Les deux parties de l'essai, sur la même graine.
    pub fn games(&self, _scenario: ScenarioId) -> [ArenaConfig; 2] {
        todo!()
    }
}

/// Le verdict des deux parties d'un essai.
pub fn verdict(_scenario: ScenarioId, _reports: &[ArenaReport]) -> Verdict {
    todo!()
}

/// Joue des essais dans l'arène.
pub fn play(_scenario: ScenarioId, _trials: &[Trial], _threads: usize) -> Vec<Verdict> {
    todo!()
}

/// Règle les poids de `plan` sur `games` parties : `judge` rend le verdict de chaque essai d'une fournée,
/// `save` reçoit les poids à chaque dixième du réglage.
pub fn tune(
    _plan: &TuningPlan,
    _games: u64,
    _seed: u64,
    _judge: impl FnMut(&[Trial]) -> Vec<Verdict>,
    _save: impl FnMut(&Tuning),
) -> Tuning {
    todo!()
}

/// La moyenne géométrique de plusieurs réglages des mêmes poids.
pub fn average(_runs: &[Tuning]) -> Result<Vec<Average>, String> {
    todo!()
}
