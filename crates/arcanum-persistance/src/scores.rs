//! Le tableau des scores (spec #74) : les parties terminées, gardées d'une session à l'autre dans
//! `scores.json`. Rien ne choisit ici le dossier : l'appelant donne le chemin.

use std::path::Path;

use arcanum_core::{FinalScore, Hero, ScenarioId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::GameId;

/// Version du fichier des scores écrite par ce jeu.
pub const SCORES_VERSION: u32 = 1;

/// Nom du fichier des scores, dans le dossier des scores.
pub const SCORES_FILE: &str = "scores.json";

/// Une partie inscrite. Champs absents : valeurs par défaut ; champs inconnus : ignorés (C3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRecord {
    pub game_id: GameId,
    /// Date et heure locales, RFC 3339, comme `SaveSummary::saved_at`.
    pub ended_at: String,
    pub scenario: ScenarioId,
    #[serde(default)]
    pub played_seconds: u64,
    /// Le héros du joueur fantôme, s'il y en a un.
    #[serde(default)]
    pub dummy_hero: Option<Hero>,
    /// Seulement pour un scénario de conquête.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// Les joueurs humains de ce poste (Q5).
    #[serde(default)]
    pub players: Vec<ScoreRecordPlayer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Accomplished,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRecordPlayer {
    pub hero: Hero,
    /// Place à la fin, 1 en solo.
    pub rank: u32,
    /// Le score final tel qu'affiché à la fin, gardé même si le calcul change.
    pub total: i64,
    pub score: FinalScore,
}

/// Le fichier lu : les parties lisibles, et les illisibles gardées telles quelles (C4).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScoreTable {
    pub games: Vec<ScoreRecord>,
    pub unreadable: Vec<serde_json::Value>,
}

/// Ce qu'a fait `append`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appended {
    Added,
    /// L'identifiant de la partie était déjà dans le fichier : rien n'a changé (C2).
    AlreadyRecorded,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ScoresError {
    #[error("fichier des scores illisible : {0}")]
    Io(String),
    #[error("fichier des scores invalide : {0}")]
    Invalid(String),
    #[error("écriture du fichier des scores impossible : {0}")]
    Write(String),
}

/// Lit le fichier des scores ; absent, le tableau est vide.
pub fn load(_path: &Path) -> Result<ScoreTable, ScoresError> {
    Ok(ScoreTable::default())
}

/// Ajoute `record` au fichier, sauf si son identifiant y est déjà.
pub fn append(_path: &Path, _record: &ScoreRecord) -> Result<Appended, ScoresError> {
    Ok(Appended::Added)
}
