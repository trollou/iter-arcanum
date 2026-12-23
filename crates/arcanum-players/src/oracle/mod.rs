//! Issue #333 : les oracles du diagnostic d'un ordinateur (repris des maquettes de la spec #201). Le
//! joueur joue sa partie comme dans l'arène ; à chaque occasion, l'oracle part d'une **copie** de la
//! partie et y joue le combat avec un planificateur plus large, pour dire ce que valait la situation
//! avec la vraie main. Il lit l'état de la partie, donc il triche : outil de mesure, jamais un joueur.

pub mod args;
mod cities;
mod refusals;
mod report;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use arcanum_core::{
    AiLevel, DecisionRecord, GameRunner, GameState, Player, PlayerId, PlayerView, ScenarioId, Seat,
    SimNode, SimStep, StepOutcome,
};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::Serialize;

use crate::arena::{ArenaConfig, DEFAULT_MAX_DECISIONS, SeatSpec, game_config};
use crate::heuristic::{AiParams, HeuristicPlayer, plan};

pub use report::summary;

/// L'oracle ne suit qu'une partie à un joueur.
const SOLO: PlayerId = PlayerId(0);

/// Au-delà, le combat forcé est abandonné.
const MAX_FIGHT_STEPS: usize = 80;

/// La question posée à l'oracle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Les ennemis errants voisins que le joueur n'a pas défiés de tout le tour.
    Fights,
    /// Les sites d'aventure où il est resté sans entrer, une fois par site et par partie.
    Sites,
    /// Une cité posée à côté du héros au début de chaque manche, à partir de `from_round` ; `defenders`
    /// n'en garde qu'une part (assaut coopératif, ou suite d'un assaut).
    Cities {
        levels: Vec<u8>,
        defenders: Option<usize>,
        from_round: u32,
    },
}

/// Une série de parties observées.
#[derive(Clone, Debug)]
pub struct OracleConfig {
    pub question: Question,
    pub scenario: ScenarioId,
    pub games: u64,
    pub seed: u64,
    pub threads: usize,
    pub max_decisions: usize,
    /// Les paramètres du joueur observé.
    pub params: AiParams,
    /// Ceux de l'oracle.
    pub strong: AiParams,
}

impl OracleConfig {
    /// Une partie de Conquête en solitaire de Normal, graine 1 ; budget de l'oracle selon la question.
    pub fn new(question: Question, params: AiParams) -> Self {
        OracleConfig {
            strong: wider(&params, &question),
            question,
            scenario: ScenarioId::SoloConquest,
            games: 1,
            seed: 1,
            threads: 1,
            max_decisions: DEFAULT_MAX_DECISIONS,
            params,
        }
    }
}

/// Les paramètres du joueur, au budget de recherche élargi (ceux des mesures de la spec #201).
fn wider(params: &AiParams, question: &Question) -> AiParams {
    let mut strong = params.clone();
    let planner = &mut strong.planner;
    planner.noise = 0.0;
    match question {
        Question::Fights | Question::Sites => {
            planner.beam_width = 32;
            planner.combat_beam_width = 512;
            planner.max_nodes = 40_000;
        }
        Question::Cities { .. } => {
            planner.combat_beam_width = 128;
            planner.max_nodes = 6_000;
        }
    }
    strong
}

/// Comment finit un combat forcé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FightEnd {
    /// Combat terminé.
    Finished,
    /// Arrêté à un tirage : créature invoquée, carte piochée.
    Frontier,
    /// Le moteur a refusé une action (anomalie), ou le combat n'en finit pas.
    Aborted,
}

/// Une occasion refusée, et ce que l'oracle en tire.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Refusal {
    pub seed: u64,
    pub round: u32,
    pub turn: u32,
    pub level: u8,
    pub units: usize,
    pub hand: usize,
    pub enemies: Vec<String>,
    pub fame: i64,
    pub wounds: i64,
    pub end: FightEnd,
    /// L'action que le joueur a choisie à la première occasion du tour.
    pub chosen: String,
}

/// L'assaut d'une cité ajoutée à côté du héros.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Assault {
    pub seed: u64,
    pub round: u32,
    pub turn: u32,
    pub city: String,
    pub city_level: u8,
    pub garrison: usize,
    pub level: u8,
    /// Unités prêtes et sans blessure ; cartes en main sans les Blessures.
    pub units: usize,
    pub hand: usize,
    /// Faux si la main ne paie pas l'entrée.
    pub entered: bool,
    pub defeated: usize,
    pub fame: i64,
    pub wounds: i64,
    /// L'issue que le joueur estime au seuil, avant de combattre.
    pub estimate: Option<f64>,
}

/// Une ligne de l'oracle.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Finding {
    Refusal(Refusal),
    Assault(Assault),
}

/// Ce que l'oracle a trouvé, et la Gloire du joueur observé à chaque partie : celle de l'arène aux
/// mêmes graines, l'oracle ne changeant pas la partie.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OracleReport {
    pub fames: Vec<u32>,
    pub findings: Vec<Finding>,
}

/// Joue la série ; `emit` reçoit chaque ligne dès qu'elle est connue. Le rapport est dans l'ordre des
/// parties, quel que soit le nombre de fils.
pub fn run(config: &OracleConfig, emit: &(dyn Fn(&Finding) + Sync)) -> OracleReport {
    todo!("{config:?} {}", std::mem::size_of_val(emit))
}
