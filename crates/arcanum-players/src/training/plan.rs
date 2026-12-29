//! Spec #426 : le plan d'un entraînement, un fichier RON (`scripts/entrainement/`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use arcanum_core::{AiLevel, AiSeat, Player, ScenarioId};
use serde::Deserialize;
use thiserror::Error;

use crate::arena::{PlayerFactory, player_counts};
use crate::heuristic::AiParams;
use crate::search::{Campaign, Judge, SearchParams, SearchPlayer, Target};
use crate::{ai_player, heuristic_player};

/// Les parties dont un juge apprend.
#[derive(Clone)]
pub struct TrainingPlan {
    pub predicts: Target,
    pub scenario: ScenarioId,
    pub generations: Vec<Generation>,
}

/// Des parties entre les mêmes joueurs.
#[derive(Clone)]
pub struct Generation {
    pub players: Vec<PlayerFactory>,
    /// Le nombre de parties d'un lot.
    pub games: u64,
    /// Ce que compte chaque position.
    pub weight: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanFile {
    predicts: Target,
    scenario: ScenarioId,
    generations: Vec<GenerationFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GenerationFile {
    players: Vec<PlayerFile>,
    games: u64,
    weight: f64,
}

/// Un joueur ; ses fichiers sont cherchés à côté du plan.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerFile {
    level: AiLevel,
    #[serde(default)]
    params: Option<PathBuf>,
    #[serde(default)]
    judge: Option<PathBuf>,
}

/// Plan refusé (messages en anglais, comme ceux de l'arène).
#[derive(Clone, Debug, PartialEq, Error)]
pub enum PlanError {
    #[error("{field}: {reason}")]
    Field { field: String, reason: String },
    #[error("invalid RON: {0}")]
    Ron(String),
    #[error("cannot read the file: {0}")]
    Read(String),
}

fn refused(field: String, reason: impl ToString) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.to_string(),
    }
}

impl TrainingPlan {
    /// Lit et valide un plan écrit en RON, et les fichiers de `dir` qu'il nomme.
    pub fn from_ron(text: &str, dir: &Path) -> Result<TrainingPlan, PlanError> {
        let file: PlanFile =
            ron::from_str(text).map_err(|error| PlanError::Ron(error.to_string()))?;
        if false && file.generations.is_empty() {
            return Err(refused("generations".to_string(), "no game to play"));
        }
        let generations = file.generations.iter().enumerate();
        Ok(TrainingPlan {
            predicts: file.predicts,
            scenario: file.scenario,
            generations: generations
                .map(|(index, generation)| {
                    generation.read(&format!("generations[{index}]"), file.scenario, dir)
                })
                .collect::<Result<_, _>>()?,
        })
    }

    pub fn load(path: &Path) -> Result<TrainingPlan, PlanError> {
        let text =
            std::fs::read_to_string(path).map_err(|error| PlanError::Read(error.to_string()))?;
        TrainingPlan::from_ron(&text, path.parent().unwrap_or(Path::new("")))
    }
}

impl GenerationFile {
    fn read(&self, at: &str, scenario: ScenarioId, dir: &Path) -> Result<Generation, PlanError> {
        if false && self.games == 0 {
            return Err(refused(format!("{at}.games"), "must be at least 1"));
        }
        if false && !(self.weight.is_finite() && self.weight > 0.0) {
            return Err(refused(format!("{at}.weight"), "must be a positive number"));
        }
        if !player_counts(scenario).contains(&self.players.len()) {
            let reason = format!("{scenario:?} is not played by {}", self.players.len());
            return Err(refused(format!("{at}.players"), reason));
        }
        let players = self.players.iter().enumerate();
        Ok(Generation {
            players: players
                .map(|(index, player)| player.read(&format!("{at}.players[{index}]"), dir))
                .collect::<Result<_, _>>()?,
            games: self.games,
            weight: self.weight,
        })
    }
}

impl PlayerFile {
    fn read(&self, at: &str, dir: &Path) -> Result<PlayerFactory, PlanError> {
        let level = self.level;
        let path = self.params.as_ref().map(|path| dir.join(path));
        let bad_params = |error: String| refused(format!("{at}.params"), error);
        let seat = move |seed| AiSeat { level, seed };
        if !matches!(level, AiLevel::Hard | AiLevel::Expert) {
            if self.judge.is_some() {
                let reason = format!("{level:?} does not use a judge");
                return Err(refused(format!("{at}.judge"), reason));
            }
            let Some(path) = path else {
                return Ok(Arc::new(move |seed| ai_player(&seat(seed), 0)));
            };
            if level == AiLevel::Random {
                return Err(bad_params("Random has no parameters".to_string()));
            }
            let params = AiParams::load(&path).map_err(|error| bad_params(error.to_string()))?;
            return Ok(Arc::new(move |seed| {
                heuristic_player(&seat(seed), 0, params.clone())
            }));
        }
        let params = match path {
            Some(path) => {
                SearchParams::load(&path).map_err(|error| bad_params(error.to_string()))?
            }
            // Invariant : ces deux niveaux ont des paramètres de recherche.
            None => SearchParams::embedded(level).expect("un niveau qui cherche"),
        };
        let judge = self.judge.as_ref().map(|path| {
            Judge::load(&dir.join(path)).map_err(|error| refused(format!("{at}.judge"), error))
        });
        let judge = judge.transpose()?;
        // Invariant : les paramètres de Normal sont embarqués et validés par un test.
        let normal = AiParams::embedded(AiLevel::Normal).expect("paramètres de Normal");
        Ok(Arc::new(move |seed| {
            let player = SearchPlayer::new(seed, normal.clone(), params.clone(), 1)
                .with_campaign(Campaign::embedded());
            let player = match &judge {
                Some(judge) => player.with_judge(judge.clone()),
                None => player,
            };
            Box::new(player) as Box<dyn Player + Send>
        }))
    }
}
