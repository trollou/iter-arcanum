//! Spec #303 : les paramètres d'un niveau qui cherche (`content/ai/difficile.ron`, `expert.ron`). Ses
//! poids sont ceux de Normal, de la campagne (`campaign.rs`) ou de `duel` ; le reste dit ce que la recherche
//! essaie, et combien.

use std::collections::BTreeMap;

use arcanum_core::AiLevel;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::heuristic::{AiParams, AiParamsError, PlannerParams};

const HARD: &str = include_str!("../../content/ai/difficile.ron");
const EXPERT: &str = include_str!("../../content/ai/expert.ron");

/// Les paramètres de la recherche entre stratégies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchParams {
    /// Destinations de Normal comparées, la sienne comprise.
    pub destinations: usize,
    /// Les autres stratégies.
    pub strategies: Vec<Strategy>,
    /// Simulations par recherche, et par tour (D2, D3).
    pub rollouts: usize,
    pub rollouts_per_turn: usize,
    /// Tours du joueur joués jusqu'au bout dans une simulation, celui en cours compris.
    pub horizon: u32,
    /// Une suite ne remplace celle de Normal que si elle la dépasse de tant d'erreurs types.
    pub margin: f64,
    /// Spec #304 : des poids de Normal remplacés quand des adversaires disputent des cités (`Phase::Duel`),
    /// nommés comme dans `campagne.ron`.
    #[serde(default)]
    pub duel: BTreeMap<String, f64>,
    /// Spec #426 : les juges entraînés qui remplacent la note des simulations ; absents, aucun.
    #[serde(default)]
    pub judges: Judges,
    /// Le planificateur des joueurs simulés.
    pub policy: PlannerParams,
}

/// Où un niveau note ses simulations avec un juge entraîné (spec #426, D2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Judges {
    /// Seul, des cités à prendre : `juge-solitaire.ron`.
    pub solo: bool,
    /// Des cités disputées à des adversaires : `juge-duel.ron`.
    pub duel: bool,
}

/// Une stratégie : des poids de Normal multipliés, et les destinations qu'elle propose.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strategy {
    pub destinations: usize,
    #[serde(default = "unchanged")]
    pub city_reward: f64,
    #[serde(default = "unchanged")]
    pub recruitment: f64,
    #[serde(default = "unchanged")]
    pub exploration: f64,
    #[serde(default = "unchanged")]
    pub expected_wound: f64,
}

fn unchanged() -> f64 {
    1.0
}

impl Strategy {
    /// Les poids de `normal`, vus par cette stratégie.
    pub fn applied_to(&self, normal: &AiParams) -> AiParams {
        let mut params = normal.clone();
        params.goals.city_reward *= self.city_reward;
        params.goals.recruitment *= self.recruitment;
        params.goals.exploration *= self.exploration;
        params.note.expected_wound *= self.expected_wound;
        params
    }
}

/// Paramètres de recherche refusés.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum SearchParamsError {
    #[error("{0} must be at least 1")]
    Zero(&'static str),
    #[error("{0} must be finite and not negative")]
    OutOfRange(&'static str),
    #[error("policy: {0}")]
    Policy(AiParamsError),
    #[error("duel: {0}")]
    Duel(AiParamsError),
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

impl SearchParams {
    /// Lit et valide des paramètres écrits en RON.
    pub fn from_ron(text: &str) -> Result<SearchParams, SearchParamsError> {
        let params: SearchParams =
            ron::from_str(text).map_err(|error| SearchParamsError::Ron(error.to_string()))?;
        params.validate()?;
        Ok(params)
    }

    /// Lit et valide un fichier de paramètres.
    pub fn load(path: &std::path::Path) -> Result<SearchParams, SearchParamsError> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| SearchParamsError::Read(error.to_string()))?;
        SearchParams::from_ron(&text)
    }

    /// Les paramètres embarqués d'un niveau ; `None` pour un niveau qui ne cherche pas.
    pub fn embedded(level: AiLevel) -> Option<SearchParams> {
        let text = match level {
            AiLevel::Hard => HARD,
            AiLevel::Expert => EXPERT,
            AiLevel::Random | AiLevel::Easy | AiLevel::Normal => return None,
        };
        // Invariant : les fichiers embarqués sont lus et validés par un test.
        Some(SearchParams::from_ron(text).expect("paramètres embarqués valides"))
    }

    pub fn validate(&self) -> Result<(), SearchParamsError> {
        for (name, count) in [
            ("destinations", self.destinations),
            ("horizon", self.horizon as usize),
        ] {
            if count == 0 {
                return Err(SearchParamsError::Zero(name));
            }
        }
        let positive = |value: f64| value.is_finite() && value >= 0.0;
        if !positive(self.margin) {
            return Err(SearchParamsError::OutOfRange("margin"));
        }
        let factors = self.strategies.iter().flat_map(|strategy| {
            [
                strategy.city_reward,
                strategy.recruitment,
                strategy.exploration,
                strategy.expected_wound,
            ]
        });
        if !factors.into_iter().all(positive) {
            return Err(SearchParamsError::OutOfRange("strategies"));
        }
        // Invariant : les paramètres de Normal sont embarqués et validés par un test.
        let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        normal
            .with_weights(&self.duel)
            .map_err(SearchParamsError::Duel)?;
        self.policy.validate().map_err(SearchParamsError::Policy)
    }
}
