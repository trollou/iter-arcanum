//! Spec #299 : l'arène fait jouer des sièges automatiques entre eux, en série et sans écran, et
//! rend des statistiques par siège et la liste des anomalies du moteur.

pub mod args;
pub mod merge;
mod metrics;
mod play;
pub mod ranking;
mod report;
pub mod series;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use arcanum_core::{AiLevel, Hero, Player, PlayerCount, Scenario, ScenarioId};

use crate::heuristic::AiParams;
use crate::search::SearchParams;

pub use metrics::{SLOW_DECISION_US, SlowDecision, TeamCityFights};
pub use play::{check_ended, check_legal_actions, check_replay, game_config, run, run_many};
pub use report::{
    Anomaly, ArenaReport, ConfigSummary, GameOutcome, GameReport, SeatResult, SeatStats,
    replay_command, summary,
};

/// Plafond de décisions par défaut : une partie qui le dépasse est déclarée bloquée.
pub const DEFAULT_MAX_DECISIONS: usize = 10_000;

/// Fabrique le joueur d'un siège à partir de sa graine (tests : joueurs qui provoquent une anomalie).
pub type PlayerFactory = Arc<dyn Fn(u64) -> Box<dyn Player + Send> + Send + Sync>;

/// Le joueur d'un siège : un niveau de l'ordinateur, ou un joueur de test nommé.
#[derive(Clone)]
pub enum SeatSpec {
    Level(AiLevel),
    Custom { name: String, make: PlayerFactory },
}

impl SeatSpec {
    /// Le nom du siège dans le rapport et la ligne de commande.
    pub fn name(&self) -> String {
        match self {
            SeatSpec::Level(level) => level_name(*level).to_string(),
            SeatSpec::Custom { name, .. } => name.clone(),
        }
    }
}

impl std::fmt::Debug for SeatSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name())
    }
}

/// Quelles parties tracer (D4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TraceGames {
    All,
    First(u64),
    Percent(f64),
}

impl TraceGames {
    /// Le nombre de parties tracées sur `games` : les premières, pourcentage arrondi au-dessus.
    pub fn count(self, games: u64) -> u64 {
        match self {
            TraceGames::All => games,
            TraceGames::First(n) => n.min(games),
            TraceGames::Percent(p) => ((games as f64) * p / 100.0).ceil() as u64,
        }
    }
}

/// Les traces JSONL : un fichier par partie dans `dir` (D2).
#[derive(Clone, Debug, PartialEq)]
pub struct TraceConfig {
    pub dir: PathBuf,
    pub games: TraceGames,
}

/// Une série de parties d'un scénario.
#[derive(Clone, Debug)]
pub struct ArenaConfig {
    pub scenario: ScenarioId,
    pub seats: Vec<SeatSpec>,
    /// Héros fixés, un par siège ; sinon tirés par la graine de partie (D3).
    pub heroes: Option<Vec<Hero>>,
    pub games: u64,
    pub seed: u64,
    pub max_decisions: usize,
    pub threads: usize,
    pub traces: Option<TraceConfig>,
    /// Spec #201 (`--params`) : les paramètres qui remplacent ceux d'un siège Facile ou Normal,
    /// par siège ; vide ou `None` : les paramètres embarqués du niveau.
    pub params: Vec<Option<SeatParams>>,
    /// Issue #371 (`--params`) : de même pour un siège Difficile ou Expert.
    pub search_params: Vec<Option<SearchSeatParams>>,
    /// Issue #371 (`--search-threads`) : les fils d'une recherche, qui ne changent pas ses coups.
    pub search_threads: usize,
    /// Issue #371 (`--results`) : une ligne ajoutée à ce fichier dès qu'une partie finit.
    pub results: Option<PathBuf>,
    /// Issue #371 : le nom de la série d'un fichier de séries, repris dans ces lignes.
    pub series: Option<String>,
    /// Spec #206 (`--interactions`) : avec les compétences et sorts contre les autres joueurs, dans les
    /// scénarios compétitifs ; sans effet ailleurs.
    pub interactions: bool,
    /// Spec #439 (`--epic`) : la version épique de *One to Return*.
    pub epic: bool,
    /// Spec #502 (`--megapolis`) : le niveau de la Mégapole, s'il y en a une.
    pub megapolis: Option<u8>,
}

/// Spec #201 : les paramètres d'un siège lus d'un fichier, et ce fichier (rapport, rejeu).
#[derive(Clone, Debug, PartialEq)]
pub struct SeatParams {
    pub path: PathBuf,
    pub params: AiParams,
}

/// Issue #371 : les paramètres d'un siège Difficile ou Expert lus d'un fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchSeatParams {
    pub path: PathBuf,
    pub params: SearchParams,
}

impl ArenaConfig {
    /// Une série d'une partie, graine 1, défauts de la ligne de commande, un fil.
    pub fn new(scenario: ScenarioId, seats: Vec<SeatSpec>) -> Self {
        ArenaConfig {
            scenario,
            seats,
            heroes: None,
            games: 1,
            seed: 1,
            max_decisions: DEFAULT_MAX_DECISIONS,
            threads: 1,
            traces: None,
            params: Vec::new(),
            search_params: Vec::new(),
            search_threads: 1,
            results: None,
            series: None,
            interactions: false,
            epic: false,
            megapolis: None,
        }
    }
}

impl ArenaConfig {
    /// Issue #371 : le fichier de paramètres d'un siège, quel que soit son niveau.
    pub(crate) fn params_path(&self, seat: usize) -> Option<&Path> {
        let heuristic = self.params.get(seat).and_then(Option::as_ref);
        let search = self.search_params.get(seat).and_then(Option::as_ref);
        heuristic
            .map(|seat| seat.path.as_path())
            .or_else(|| search.map(|seat| seat.path.as_path()))
    }

    /// Issue #371 : les noms des joueurs pour un bilan : le fichier de paramètres d'un siège, tel
    /// qu'il est donné (deux réglages ne se confondent pas), sinon son niveau.
    pub(crate) fn player_names(&self) -> Vec<String> {
        self.seats
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                self.params_path(index)
                    .map_or_else(|| spec.name(), |path| path.display().to_string())
            })
            .collect()
    }
}

/// Les nombres de joueurs permis par un scénario.
pub fn player_counts(scenario: ScenarioId) -> Vec<usize> {
    match Scenario::of(scenario).players() {
        PlayerCount::Solo => vec![1],
        PlayerCount::Several => vec![2, 3, 4],
        PlayerCount::SoloOrSeveral => vec![1, 2, 3, 4],
        PlayerCount::Cooperative => vec![2, 3],
    }
}

/// `--scenario all` : chaque scénario à chaque nombre de joueurs permis, sièges du niveau donné.
/// Les traces de chaque configuration vont dans un sous-dossier `<scénario>-<n>p`, sans quoi les
/// fichiers `game-<k>-seed-<g>` de deux configurations se remplaceraient.
pub fn every_configuration(level: AiLevel, base: &ArenaConfig) -> Vec<ArenaConfig> {
    ScenarioId::ALL
        .into_iter()
        .flat_map(|scenario| {
            player_counts(scenario)
                .into_iter()
                .map(move |players| (scenario, players))
        })
        .map(|(scenario, players)| ArenaConfig {
            scenario,
            seats: vec![SeatSpec::Level(level); players],
            heroes: None,
            traces: base.traces.as_ref().map(|traces| TraceConfig {
                dir: traces
                    .dir
                    .join(format!("{}-{players}p", scenario_name(scenario))),
                games: traces.games,
            }),
            ..base.clone()
        })
        .collect()
}

/// Nom d'un scénario en ligne de commande (kebab-case, D1).
pub fn scenario_name(scenario: ScenarioId) -> &'static str {
    match scenario {
        ScenarioId::Sandbox => "sandbox",
        ScenarioId::FirstReconnaissance => "first-reconnaissance",
        ScenarioId::SoloConquest => "solo-conquest",
        ScenarioId::BlitzConquest => "blitz-conquest",
        ScenarioId::FullConquest => "full-conquest",
        ScenarioId::BlitzCooperation => "blitz-cooperation",
        ScenarioId::FullCooperation => "full-cooperation",
        ScenarioId::OneToReturn => "one-to-return",
    }
}

/// Nom d'un niveau en ligne de commande.
pub fn level_name(level: AiLevel) -> &'static str {
    match level {
        AiLevel::Random => "random",
        AiLevel::Easy => "easy",
        AiLevel::Normal => "normal",
        AiLevel::Hard => "hard",
        AiLevel::Expert => "expert",
    }
}

/// Nom d'un héros en ligne de commande.
pub fn hero_name(hero: Hero) -> &'static str {
    match hero {
        Hero::Arythea => "arythea",
        Hero::Goldyx => "goldyx",
        Hero::Norowas => "norowas",
        Hero::Tovak => "tovak",
    }
}
