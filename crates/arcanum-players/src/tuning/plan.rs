//! Spec #304 : le plan d'un réglage, un fichier RON (`scripts/reglage/`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use arcanum_core::{AiLevel, ScenarioId};
use serde::Deserialize;
use thiserror::Error;

use crate::heuristic::{AiParams, AiParamsError, PlannerParams};

/// Ce qu'un réglage cherche, et comment.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TuningPlan {
    pub scenario: ScenarioId,
    /// Les poids à régler, nommés comme dans `campagne.ron`.
    pub weights: BTreeSet<String>,
    /// Les poids de départ qui diffèrent de ceux de Normal.
    #[serde(default)]
    pub start: BTreeMap<String, f64>,
    /// L'écart essayé, en logarithme.
    pub spread: f64,
    /// Le pas du début ; il décroît ensuite.
    pub step: f64,
    /// Le planificateur des parties, réduit pour en jouer davantage.
    pub planner: PlannerParams,
}

/// Plan refusé (messages en anglais, comme ceux de l'arène).
#[derive(Clone, Debug, PartialEq, Error)]
pub enum PlanError {
    #[error("{0}")]
    Params(AiParamsError),
    #[error("note.score sets the scale of the other weights and cannot be tuned")]
    Unit,
    #[error("{0} starts at 0 and would never move")]
    Zero(String),
    #[error("{0} must be a positive number: {1}")]
    NotPositive(&'static str, f64),
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

impl TuningPlan {
    /// Lit et valide un plan écrit en RON.
    pub fn from_ron(text: &str) -> Result<TuningPlan, PlanError> {
        let plan: TuningPlan =
            ron::from_str(text).map_err(|error| PlanError::Ron(error.to_string()))?;
        plan.validate()?;
        Ok(plan)
    }

    pub fn load(path: &Path) -> Result<TuningPlan, PlanError> {
        let text =
            std::fs::read_to_string(path).map_err(|error| PlanError::Read(error.to_string()))?;
        TuningPlan::from_ron(&text)
    }

    /// Les paramètres de départ : ceux de Normal, les poids de `start` et le planificateur du plan.
    pub fn base(&self) -> Result<AiParams, PlanError> {
        // Invariant : les paramètres de Normal sont embarqués et validés par un test.
        let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        AiParams {
            planner: self.planner.clone(),
            ..normal
        }
        .with_weights(&self.start)
        .map_err(PlanError::Params)
    }

    /// Les paramètres `base` dont chaque poids réglé est multiplié par l'exponentielle de son écart : il
    /// garde son signe, et une part reste entre 0 et 1 (C4).
    pub(super) fn moved(&self, base: &AiParams, drift: &[f64]) -> AiParams {
        let mut params = base.clone();
        for (name, x) in self.weights.iter().zip(drift) {
            if let Some(weight) = params.weight_mut(name) {
                *weight *= x.exp();
                if matches!(name.as_str(), "goals.runner_up" | "goals.deck_share") {
                    *weight = weight.min(1.0);
                }
            }
        }
        params
    }

    fn validate(&self) -> Result<(), PlanError> {
        for (name, value) in [("spread", self.spread), ("step", self.step)] {
            if !(value.is_finite() && value > 0.0) {
                return Err(PlanError::NotPositive(name, value));
            }
        }
        let mut base = self.base()?;
        for name in &self.weights {
            if name == "note.score" {
                return Err(PlanError::Unit);
            }
            match base.weight_mut(name) {
                None => return Err(PlanError::Params(AiParamsError::Unknown(name.clone()))),
                Some(weight) if *weight == 0.0 => return Err(PlanError::Zero(name.clone())),
                Some(_) => {}
            }
        }
        Ok(())
    }
}
