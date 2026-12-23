//! Issue #333 : les oracles du diagnostic d'un ordinateur (repris des maquettes de la spec #201). Le
//! joueur joue sa partie comme dans l'arène ; à chaque occasion, l'oracle part d'une **copie** de la
//! partie et y joue le combat avec un planificateur plus large, pour dire ce que valait la situation
//! avec la vraie main. Il lit l'état de la partie, donc il triche : outil de mesure, jamais un joueur.

pub mod args;
mod cities;
mod refusals;
mod report;

use std::collections::BTreeMap;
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
    let next = AtomicU64::new(0);
    let games: Mutex<BTreeMap<u64, (u32, Vec<Finding>)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..config.threads.max(1) {
            scope.spawn(|| {
                loop {
                    let game = next.fetch_add(1, Ordering::Relaxed);
                    if game >= config.games {
                        return;
                    }
                    let result = watch_game(config, game, emit);
                    games
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner())
                        .insert(game, result);
                }
            });
        }
    });
    let mut report = OracleReport::default();
    for (fame, findings) in games
        .into_inner()
        .unwrap_or_else(|poison| poison.into_inner())
        .into_values()
    {
        report.fames.push(fame);
        report.findings.extend(findings);
    }
    report
}

/// Ce qui guette les occasions d'une partie.
trait Watcher {
    /// Une décision vient d'être prise ; `before` est la partie juste avant.
    fn observe(&mut self, before: &GameState, record: &DecisionRecord) -> Vec<Finding>;

    /// La partie est finie.
    fn finish(&mut self) -> Vec<Finding>;
}

/// Joue la partie `game` : la Gloire du joueur, et ce que l'oracle y a trouvé.
fn watch_game(
    config: &OracleConfig,
    game: u64,
    emit: &(dyn Fn(&Finding) + Sync),
) -> (u32, Vec<Finding>) {
    let arena = ArenaConfig {
        seed: config.seed,
        // Le niveau du siège ne sert qu'à porter sa graine : ses paramètres sont ceux de `config`.
        ..ArenaConfig::new(config.scenario, vec![SeatSpec::Level(AiLevel::Normal)])
    };
    let game_config = game_config(&arena, game);
    let seat_seed = match game_config.seats.first() {
        Some(Seat::Ai(seat)) => seat.seed,
        _ => 0,
    };
    let seed = config.seed.wrapping_add(game);
    let mut watcher: Box<dyn Watcher + '_> = match &config.question {
        Question::Fights | Question::Sites => Box::new(refusals::Refusals::new(config, seed)),
        Question::Cities {
            levels,
            defenders,
            from_round,
        } => Box::new(cities::Cities::new(
            &config.strong,
            seed,
            levels,
            *defenders,
            *from_round,
        )),
    };
    let player = Box::new(HeuristicPlayer::new(seat_seed, config.params.clone()));
    let mut runner = GameRunner::new(game_config, vec![player as Box<dyn Player>]);
    let mut findings = Vec::new();
    let mut keep = |found: Vec<Finding>| {
        found.iter().for_each(emit);
        findings.extend(found);
    };
    for _ in 0..config.max_decisions {
        let before = runner.state().clone();
        // Le joueur répond aussitôt : une attente serait une anomalie, comme une erreur.
        if !matches!(runner.step(), Ok(StepOutcome::Advanced)) {
            break;
        }
        if let Some(record) = runner.decision_log().entries().last() {
            keep(watcher.observe(&before, record));
        }
    }
    keep(watcher.finish());
    (runner.state().fame(SOLO), findings)
}

/// Les Blessures du joueur, main, défausse et unités.
fn wounds(view: &PlayerView) -> i64 {
    let cards = view.hand.iter().chain(&view.discard);
    let units: i64 = view.units.iter().map(|unit| i64::from(unit.wounds)).sum();
    count(cards.filter(|card| card.card().is_wound())) + units
}

fn count<T>(items: impl Iterator<Item = T>) -> i64 {
    i64::try_from(items.count()).unwrap_or(i64::MAX)
}

/// Joue le combat ouvert avec le planificateur de l'oracle : la dernière vue, et comment il finit.
fn fight_out(mut node: SimNode, strong: &AiParams) -> (PlayerView, FightEnd) {
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    for _ in 0..MAX_FIGHT_STEPS {
        let view = node.view();
        let over = match &view.combat {
            Some(combat) => combat.ended,
            // Au seuil d'un combat, il n'est pas encore engagé.
            None => view.enemies_to_fight.is_empty(),
        };
        if over || !node.deciding() {
            return (view, FightEnd::Finished);
        }
        let legal = node.legal_actions();
        let choice = plan(&node, strong, &mut rng, &[]).choice;
        match legal.get(choice).map(|action| node.play(action)) {
            Some(Ok(SimStep::Continue(next))) => node = next,
            Some(Ok(SimStep::Frontier(_))) => return (view, FightEnd::Frontier),
            Some(Err(_)) | None => return (view, FightEnd::Aborted),
        }
    }
    (node.view(), FightEnd::Aborted)
}
