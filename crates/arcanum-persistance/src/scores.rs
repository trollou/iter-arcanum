//! Le tableau des scores (spec #74) : les parties terminées, gardées d'une session à l'autre dans
//! `scores.json`. Rien ne choisit ici le dossier : l'appelant donne le chemin.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use arcanum_core::{Achievement, AiLevel, FinalScore, Hero, PlayerId, ScenarioId, TeamScore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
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
    /// Spec #307 : le score d'équipe d'une coopération.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<TeamScore>,
    /// Spec #438 : les niveaux de cité, seulement s'ils ont été réglés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_level: Option<CityLevelRecord>,
    /// Spec #438 : la couleur des cités était tirée au hasard.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub random_cities: bool,
    /// Spec #502 : le niveau de la Mégapole, seulement si la partie en avait une.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub megapolis: Option<u8>,
    /// Spec #439 : la version épique d'Un seul reviendra.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub epic_version: bool,
    /// Les joueurs de la partie, humains et ordinateurs (specs #192, #200).
    #[serde(default)]
    pub players: Vec<ScoreRecordPlayer>,
}

/// Spec #438 (D3) : le réglage des niveaux de cité et les niveaux obtenus, un par cité.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityLevelRecord {
    pub change: i8,
    pub levels: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Accomplished,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRecordPlayer {
    /// Spec #192 : le nom du joueur, vide en solo ou sans nom.
    #[serde(default)]
    pub name: String,
    pub hero: Hero,
    /// Place à la fin, 1 en solo.
    pub rank: u32,
    /// Le score final tel qu'affiché à la fin, gardé même si le calcul change.
    pub total: i64,
    pub score: FinalScore,
    /// Spec #307 : le numéro du joueur dans la partie ; absent d'une partie d'avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerId>,
    /// Spec #307 : le niveau de l'ordinateur ; absent pour un humain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiLevel>,
    /// Spec #307 : les titres du joueur et leur bonus.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<(Achievement, i64)>,
    /// Spec #307 : le bonus du Conquérant de cités.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_title: Option<i64>,
    /// Spec #439 : où le joueur a fini Un seul reviendra ; absent des autres scénarios.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portal: Option<PortalPlace>,
}

/// Spec #439 : la fin d'un joueur dans Un seul reviendra, à la place d'un score ; de la meilleure à la
/// pire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PortalPlace {
    OnPortal,
    Away,
    Eliminated,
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

/// Lit le fichier des scores ; absent, le tableau est vide. Une autre version se lit quand même,
/// avec un `warn` (C3) ; une partie illisible est mise à part, pas perdue (C4).
pub fn load(path: &Path) -> Result<ScoreTable, ScoresError> {
    let Some(file) = read(path)? else {
        return Ok(ScoreTable::default());
    };
    let mut table = ScoreTable::default();
    for game in games(&file)? {
        match serde_json::from_value::<ScoreRecord>(game.clone()) {
            Ok(record) => table.games.push(record),
            Err(error) => {
                log::warn!("partie illisible dans le fichier des scores, gardée : {error}");
                table.unreadable.push(game.clone());
            }
        }
    }
    Ok(table)
}

/// Ajoute `record` au fichier, sauf si son identifiant y est déjà (C2). Les parties déjà écrites
/// sont réécrites telles quelles, lisibles ou non (C4) ; un fichier invalide n'est jamais écrasé
/// (C5). Écriture dans un fichier temporaire puis renommé, dossier créé s'il manque (C1).
pub fn append(path: &Path, record: &ScoreRecord) -> Result<Appended, ScoresError> {
    let mut file = read(path)?.unwrap_or_else(|| json!({ "version": SCORES_VERSION, "games": [] }));
    let id = record.game_id.as_str();
    if games(&file)?
        .iter()
        .any(|game| game.get("game_id").and_then(Value::as_str) == Some(id))
    {
        return Ok(Appended::AlreadyRecorded);
    }
    let new =
        serde_json::to_value(record).map_err(|error| ScoresError::Write(error.to_string()))?;
    file.get_mut("games")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| ScoresError::Invalid("pas de liste « games »".to_owned()))?
        .push(new);
    write(path, &file)?;
    Ok(Appended::Added)
}

/// Le fichier en JSON, `None` s'il n'existe pas.
fn read(path: &Path) -> Result<Option<Value>, ScoresError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(ScoresError::Io(error.to_string())),
    };
    let file: Value =
        serde_json::from_str(&text).map_err(|error| ScoresError::Invalid(error.to_string()))?;
    let version = file.get("version").and_then(Value::as_u64);
    if version != Some(u64::from(SCORES_VERSION)) {
        log::warn!(
            "fichier des scores de la version {}, le jeu écrit la version {SCORES_VERSION} : lu quand même",
            version.map_or_else(|| "?".to_owned(), |version| version.to_string())
        );
    }
    Ok(Some(file))
}

/// Les parties du fichier, en JSON brut ; `games` absent : aucune.
fn games(file: &Value) -> Result<&[Value], ScoresError> {
    match file.get("games") {
        None => Ok(&[]),
        Some(Value::Array(games)) => Ok(games),
        Some(_) => Err(ScoresError::Invalid(
            "« games » n'est pas une liste".to_owned(),
        )),
    }
}

fn write(path: &Path, file: &Value) -> Result<(), ScoresError> {
    let write_error = |error: std::io::Error| ScoresError::Write(error.to_string());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(write_error)?;
    }
    let text = serde_json::to_string_pretty(file)
        .map_err(|error| ScoresError::Write(error.to_string()))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(write_error)?;
    fs::rename(&temporary, path).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        write_error(error)
    })
}
