//! Spec #299 : le rapport de l'arène, ses statistiques et son résumé lisible.

use serde::Serialize;

use super::{ArenaConfig, scenario_name};

/// L'issue d'une partie ; toute autre que `Finished` est une anomalie.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum GameOutcome {
    Finished,
    DecisionCap,
    NoLegalAction,
    EngineError(String),
    Panic(String),
    ReplayMismatch,
}

/// Les mesures d'un siège dans une partie.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeatResult {
    /// `None` : victoire sans objet (bac à sable, Première reconnaissance seule) ou partie anormale.
    pub won: Option<bool>,
    pub fame: u32,
    pub score: Option<i64>,
    pub turns: u32,
    pub decisions: u32,
    pub thinking_us: u64,
    pub max_thinking_us: u64,
}

/// Les mesures d'une partie.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GameReport {
    pub game: u64,
    pub seed: u64,
    pub heroes: Vec<&'static str>,
    pub outcome: GameOutcome,
    pub decisions: u32,
    pub rounds: u32,
    pub seats: Vec<SeatResult>,
}

/// Les statistiques d'un siège sur la série ; absentes sans partie finie (L3).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SeatStats {
    pub level: String,
    pub win_rate: Option<f64>,
    pub mean_fame: Option<f64>,
    pub sd_fame: Option<f64>,
    pub mean_score: Option<f64>,
    pub sd_score: Option<f64>,
    pub mean_thinking_us: Option<f64>,
    pub max_thinking_us: u64,
}

/// Une partie anormale et la commande qui la rejoue seule (C10).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Anomaly {
    pub game: u64,
    pub seed: u64,
    pub outcome: GameOutcome,
    pub command: String,
}

/// Les arguments de la série, sans le nombre de fils (sans effet sur le rapport, C6).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConfigSummary {
    pub scenario: &'static str,
    pub seats: Vec<String>,
    pub heroes: Option<Vec<&'static str>>,
    pub games: u64,
    pub seed: u64,
    pub max_decisions: usize,
}

/// Le rapport d'une série.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ArenaReport {
    pub config: ConfigSummary,
    pub games: Vec<GameReport>,
    pub seats: Vec<SeatStats>,
    pub mean_decisions: Option<f64>,
    pub mean_rounds: Option<f64>,
    pub mean_turns: Option<f64>,
    pub anomalies: Vec<Anomaly>,
    /// Nombre de rejeux du journal contrôlés (C11).
    pub replay_checks: u64,
}

impl ArenaReport {
    /// Le même rapport sans les temps de réflexion, qui varient d'un lancement à l'autre (C6).
    pub fn without_timings(&self) -> ArenaReport {
        todo!()
    }
}

/// La ligne de commande qui rejoue seule la partie `game` de la série (C10).
pub fn replay_command(config: &ArenaConfig, game: u64) -> String {
    let _ = (config, game, scenario_name);
    todo!()
}

/// Le résumé lisible : une ligne par siège, une de moyennes, une par anomalie (C16).
pub fn summary(report: &ArenaReport) -> String {
    let _ = report;
    todo!()
}
