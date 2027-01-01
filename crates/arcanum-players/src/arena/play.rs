//! Spec #299 : jouer les parties d'une série, les contrôler et écrire leurs traces.

use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use arcanum_core::{
    Action, AiSeat, DecisionRecord, Event, FinalScoring, GameConfig, GameRunner, GameState, Hero,
    Player, PlayerId, PlayerView, Scenario, Seat, Simulator, StepOutcome, final_score,
    final_standings, legal_actions, pending_decision,
};
use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;

use super::metrics;
use super::report::{build_report, game_line};
use super::{
    ArenaConfig, ArenaReport, GameOutcome, GameReport, SeatResult, SeatSpec, hero_name,
    scenario_name,
};
use crate::grouping::group_actions;
use crate::{ai_player_on, ai_seed, heuristic_player, search_player};

/// Sépare le tirage des héros de toute autre graine tirée de la graine de partie (D3, ADR 0007).
const HERO_DRAW: u64 = 0x4845_524F_4553;

/// Joue la série et rend son rapport ; les traces sont écrites au fil des parties.
pub fn run(config: &ArenaConfig) -> ArenaReport {
    run_many(std::slice::from_ref(config), config.threads)
        .pop()
        .unwrap_or_else(|| build_report(config, Vec::new(), 0))
}

/// Joue plusieurs séries sur `threads` fils partagés (`--scenario all`) ; un rapport par série.
/// Chaque partie est jouée seule, d'après sa configuration et son k : le résultat ne dépend pas
/// du nombre de fils (C6).
pub fn run_many(configs: &[ArenaConfig], threads: usize) -> Vec<ArenaReport> {
    for traces in configs.iter().filter_map(|config| config.traces.as_ref()) {
        if let Err(error) = std::fs::create_dir_all(&traces.dir) {
            eprintln!("cannot create {}: {error}", traces.dir.display());
        }
    }
    let jobs: Vec<(usize, u64)> = configs
        .iter()
        .enumerate()
        .flat_map(|(index, config)| (0..config.games).map(move |game| (index, game)))
        .collect();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<(GameReport, bool)>>> = Mutex::new(vec![None; jobs.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1).min(jobs.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let slot = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(index, game)) = jobs.get(slot) else {
                        break;
                    };
                    let result = play_game(&configs[index], game);
                    if let Ok(mut results) = results.lock() {
                        results[slot] = Some(result);
                    }
                }
            });
        }
    });
    let mut results = results
        .into_inner()
        .unwrap_or_else(|poison| poison.into_inner())
        .into_iter();
    configs
        .iter()
        .map(|config| {
            let mut games = Vec::new();
            let mut replay_checks = 0;
            for (report, checked) in results.by_ref().take(jobs_of(config)).flatten() {
                replay_checks += u64::from(checked);
                games.push(report);
            }
            build_report(config, games, replay_checks)
        })
        .collect()
}

fn jobs_of(config: &ArenaConfig) -> usize {
    usize::try_from(config.games).unwrap_or(usize::MAX)
}

/// `NoLegalAction` si une décision attend un joueur qui n'a aucune action légale (C9).
pub fn check_legal_actions(legal: &[Action]) -> Option<GameOutcome> {
    legal.is_empty().then_some(GameOutcome::NoLegalAction)
}

/// Issue #504 : `NoLegalAction` si la partie s'est arrêtée sans fin de partie (plus d'action légale
/// pour personne, donc plus de décision en attente).
pub fn check_ended(state: &GameState) -> Option<GameOutcome> {
    state
        .game_end()
        .is_none()
        .then_some(GameOutcome::NoLegalAction)
}

/// `ReplayMismatch` si l'état rejoué depuis le journal diffère de celui de la partie (C9, C11).
pub fn check_replay(replayed: &GameState, played: &GameState) -> Option<GameOutcome> {
    (replayed != played).then_some(GameOutcome::ReplayMismatch)
}

/// La configuration de la partie k : graine `seed + k`, sièges graines par `ai_seed`, héros fixés
/// ou tirés par la graine de partie (D3).
pub fn game_config(config: &ArenaConfig, game: u64) -> GameConfig {
    let seed = config.seed.wrapping_add(game);
    let players = config.seats.len();
    let heroes = config.heroes.clone().unwrap_or_else(|| {
        let mut heroes = Hero::ALL.to_vec();
        heroes.shuffle(&mut ChaCha8Rng::seed_from_u64(seed ^ HERO_DRAW));
        heroes.truncate(players);
        heroes
    });
    let seats = config
        .seats
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let level = match spec {
                SeatSpec::Level(level) => *level,
                // Un joueur de test n'a pas de niveau : le siège ne sert qu'à porter sa graine.
                SeatSpec::Custom { .. } => arcanum_core::AiLevel::Random,
            };
            Seat::Ai(AiSeat {
                level,
                seed: ai_seed(seed, index),
            })
        })
        .collect();
    let scenario = Scenario::of(config.scenario);
    let scenario = if config.interactions {
        scenario.with_interactions()
    } else {
        scenario
    };
    // Une Mégapole que le scénario refuse est ignorée ; la ligne de commande ne la laisse pas passer.
    let scenario = config
        .megapolis
        .and_then(|level| scenario.with_megapolis(level).ok())
        .unwrap_or(scenario);
    GameConfig {
        heroes,
        seats,
        ..GameConfig::solo(seed, scenario, Hero::Arythea)
    }
}

/// Une décision d'un siège : son temps de réflexion en microsecondes, ses actions légales et ses
/// choix regroupés (spec #300, D7).
#[derive(Clone, Copy, Debug, Default)]
struct Measure {
    thinking_us: u64,
    legal: u64,
    choices: u64,
}

/// Les mesures d'un siège, décision par décision.
type Timings = Arc<Mutex<Vec<Measure>>>;

/// Un joueur chronométré : le temps passé dans `request` et `poll` jusqu'à la réponse. Les
/// actions légales et les choix regroupés sont comptés hors de ce temps (spec #300, C18).
struct Timed {
    inner: Box<dyn Player + Send>,
    spent: u128,
    sizes: (u64, u64),
    timings: Timings,
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl Timed {
    /// Chronomètre la demande, avec ou sans simulateur.
    fn timed_request(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Option<Simulator>,
    ) {
        self.sizes = (
            count(legal_actions.len()),
            count(group_actions(view, legal_actions).len()),
        );
        let start = Instant::now();
        match simulator {
            Some(simulator) => self
                .inner
                .request_with_simulator(view, legal_actions, simulator),
            None => self.inner.request(view, legal_actions),
        }
        self.spent = start.elapsed().as_micros();
    }
}

impl Player for Timed {
    fn request(&mut self, view: &PlayerView, legal_actions: &[Action]) {
        self.timed_request(view, legal_actions, None);
    }

    fn simulates(&self) -> bool {
        self.inner.simulates()
    }

    fn request_with_simulator(
        &mut self,
        view: &PlayerView,
        legal_actions: &[Action],
        simulator: Simulator,
    ) {
        self.timed_request(view, legal_actions, Some(simulator));
    }

    fn poll(&mut self) -> Option<usize> {
        let start = Instant::now();
        let answer = self.inner.poll();
        self.spent += start.elapsed().as_micros();
        if answer.is_some() {
            if let Ok(mut timings) = self.timings.lock() {
                timings.push(Measure {
                    thinking_us: u64::try_from(self.spent).unwrap_or(u64::MAX),
                    legal: self.sizes.0,
                    choices: self.sizes.1,
                });
            }
            self.spent = 0;
        }
        answer
    }
}

/// Joue la partie `game` ; son rapport, et vrai si son rejeu a été contrôlé.
fn play_game(config: &ArenaConfig, game: u64) -> (GameReport, bool) {
    let game_config = game_config(config, game);
    let timings: Vec<Timings> = config.seats.iter().map(|_| Timings::default()).collect();
    let players: Vec<Box<dyn Player>> = config
        .seats
        .iter()
        .zip(&game_config.seats)
        .zip(&timings)
        .enumerate()
        .map(|(index, ((spec, seat), timings))| {
            let seed = match seat {
                Seat::Ai(ai) => ai.seed,
                Seat::Human => 0,
            };
            let inner = match spec {
                SeatSpec::Custom { make, .. } => make(seed),
                SeatSpec::Level(level) => {
                    let ai = AiSeat {
                        level: *level,
                        seed,
                    };
                    // Spec #201, issue #371 : `--params` remplace les paramètres embarqués.
                    let threads = config.search_threads;
                    let heuristic = config.params.get(index).and_then(Option::as_ref);
                    let search = config.search_params.get(index).and_then(Option::as_ref);
                    match (heuristic, search) {
                        (Some(seat), _) => heuristic_player(&ai, 0, seat.params.clone()),
                        (None, Some(seat)) => search_player(&ai, 0, seat.params.clone(), threads),
                        (None, None) => ai_player_on(&ai, 0, threads),
                    }
                }
            };
            Box::new(Timed {
                inner,
                spent: 0,
                sizes: (0, 0),
                timings: Arc::clone(timings),
            }) as Box<dyn Player>
        })
        .collect();
    let heroes: Vec<&'static str> = game_config.heroes.iter().map(|&h| hero_name(h)).collect();
    let scenario = game_config.scenario;
    let mut runner: Option<GameRunner> = None;
    let played = catch_unwind(AssertUnwindSafe(|| {
        let runner = runner.insert(GameRunner::new(game_config, players));
        play_out(runner, config.max_decisions)
    }));
    let mut outcome = match played {
        Ok(outcome) => outcome,
        Err(payload) => GameOutcome::Panic(panic_message(payload.as_ref())),
    };
    let timings: Vec<Vec<Measure>> = timings
        .iter()
        .map(|t| t.lock().map(|t| t.clone()).unwrap_or_default())
        .collect();
    let mut checked = false;
    if outcome == GameOutcome::Finished
        && let Some(runner) = &runner
    {
        checked = true;
        if let Some(mismatch) = check_replay(&runner.log().replay(), runner.state()) {
            outcome = mismatch;
        }
    }
    let report = measure(
        game,
        config.seed.wrapping_add(game),
        heroes,
        outcome,
        &scenario,
        runner.as_ref(),
        &timings,
    );
    if let (Some(traces), Some(runner)) = (&config.traces, &runner)
        && game < traces.games.count(config.games)
    {
        write_traces(&traces.dir, &report, runner, &timings);
    }
    if let Some(results) = &config.results {
        write_result(results, config, &report);
    }
    (report, checked)
}

/// Une partie à la fois dans le fichier des résultats.
static RESULTS: Mutex<()> = Mutex::new(());

/// Issue #371 : ajoute la ligne de la partie finie au fichier des résultats, d'une seule écriture :
/// une série interrompue garde ce qui est joué.
fn write_result(path: &std::path::Path, config: &ArenaConfig, report: &GameReport) {
    let mut line = game_line(report);
    if let Some(line) = line.as_object_mut() {
        line.insert("series".into(), serde_json::json!(config.series));
        line.insert("scenario".into(), scenario_name(config.scenario).into());
        line.insert("players".into(), config.player_names().into());
        line.insert("interactions".into(), config.interactions.into());
        line.insert("megapolis".into(), serde_json::json!(config.megapolis));
        // Issue #457 : chaque attente, pour la moyenne et le centile du bilan.
        if let Some(seats) = line.get_mut("seats").and_then(|seats| seats.as_array_mut()) {
            for (seat, result) in seats.iter_mut().zip(&report.seats) {
                seat["turn_waits_us"] = result.turn_waits_us.clone().into();
            }
        }
    }
    let _guard = RESULTS.lock().unwrap_or_else(PoisonError::into_inner);
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(format!("{line}\n").as_bytes()));
    if let Err(error) = written {
        eprintln!("cannot write {}: {error}", path.display());
    }
}

/// Fait avancer la partie jusqu'à sa fin ou une anomalie.
fn play_out(runner: &mut GameRunner, max_decisions: usize) -> GameOutcome {
    let mut decisions = 0;
    loop {
        match runner.step() {
            // Une décision sans action légale se trahit par une erreur ou une attente : on ne
            // recalcule les actions légales qu'alors, pour ne pas ralentir les parties.
            Err(error) => {
                return no_legal_action(runner)
                    .unwrap_or(GameOutcome::EngineError(error.to_string()));
            }
            Ok(StepOutcome::Finished) => {
                return check_ended(runner.state()).unwrap_or(GameOutcome::Finished);
            }
            Ok(StepOutcome::Advanced) => decisions += 1,
            Ok(StepOutcome::Waiting { .. }) => {
                if let Some(outcome) = no_legal_action(runner) {
                    return outcome;
                }
                std::thread::yield_now();
            }
        }
        if decisions >= max_decisions {
            return GameOutcome::DecisionCap;
        }
    }
}

fn no_legal_action(runner: &GameRunner) -> Option<GameOutcome> {
    let decision = pending_decision(runner.state())?;
    check_legal_actions(&legal_actions(runner.state(), decision.player))
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_string())
}

/// Spec #201, C37 : le total que `count` lit dans le journal pour `player`.
fn log_count(
    runner: Option<&GameRunner>,
    player: PlayerId,
    count: impl Fn(&Event) -> Option<(PlayerId, usize)>,
) -> u32 {
    let total: usize = runner.map_or(0, |runner| {
        runner
            .log()
            .entries()
            .iter()
            .filter_map(|entry| count(&entry.event))
            .filter(|(p, _)| *p == player)
            .map(|(_, n)| n)
            .sum()
    });
    u32::try_from(total).unwrap_or(u32::MAX)
}

/// Les mesures de la partie ; victoires et scores seulement pour une partie finie.
fn measure(
    game: u64,
    seed: u64,
    heroes: Vec<&'static str>,
    outcome: GameOutcome,
    scenario: &Scenario,
    runner: Option<&GameRunner>,
    timings: &[Vec<Measure>],
) -> GameReport {
    trace_mines(seed, runner);
    let finished = outcome == GameOutcome::Finished;
    let state = runner.map(GameRunner::state);
    let standings = state.filter(|_| finished).map(final_standings);
    let players = timings.len();
    // Issue #333 : le journal et les décisions, lus par `metrics`.
    let events = || {
        runner
            .into_iter()
            .flat_map(|runner| runner.log().entries())
            .map(|entry| &entry.event)
    };
    let records = runner.map_or(&[][..], |runner| runner.decision_log().entries());
    let thinking = thinking_by_decision(records, timings);
    let seats = (0..players)
        .map(|index| {
            let player = PlayerId(u8::try_from(index).unwrap_or(u8::MAX));
            let (won, score) = match (state, &standings) {
                (Some(state), Some(standings)) => {
                    victory_and_score(scenario.scoring(), players, state, standings, player)
                }
                _ => (None, None),
            };
            let turns = runner.map_or(0, |runner| {
                runner
                    .log()
                    .entries()
                    .iter()
                    .filter(|e| matches!(e.event, Event::TurnEnded { player: p } if p == player))
                    .count()
            });
            let fights = metrics::fights(events(), player);
            let turn_waits = metrics::turn_waits(records, &thinking, player);
            SeatResult {
                won,
                fame: state.map_or(0, |state| state.fame(player)),
                score,
                turns: u32::try_from(turns).unwrap_or(u32::MAX),
                decisions: u32::try_from(timings[index].len()).unwrap_or(u32::MAX),
                thinking_us: sum(&timings[index], |m| m.thinking_us),
                max_thinking_us: max(&timings[index], |m| m.thinking_us),
                legal_total: sum(&timings[index], |m| m.legal),
                legal_max: max(&timings[index], |m| m.legal),
                choices_total: sum(&timings[index], |m| m.choices),
                choices_max: max(&timings[index], |m| m.choices),
                enemies_defeated: log_count(runner, player, |event| match event {
                    Event::EnemiesDefeated {
                        player, enemies, ..
                    } => Some((*player, enemies.len())),
                    _ => None,
                }),
                units_recruited: log_count(runner, player, |event| match event {
                    Event::UnitRecruited { player, .. } | Event::UnitRewardTaken { player, .. } => {
                        Some((*player, 1))
                    }
                    _ => None,
                }),
                fights_started: fights.0,
                fights_won: fights.1,
                idle_adventure_turns: metrics::idle_adventure_turns(records, player),
                cities_conquered: metrics::cities_conquered(events(), player),
                team_city_fights: metrics::team_city_fights(events(), player),
                max_turn_wait_us: turn_waits.iter().copied().max().unwrap_or(0),
                turn_waits_us: turn_waits,
                thinking_each_us: timings[index].iter().map(|m| m.thinking_us).collect(),
            }
        })
        .collect();
    GameReport {
        game,
        seed,
        heroes,
        outcome,
        decisions: runner.map_or(0, |r| {
            u32::try_from(r.decision_log().len()).unwrap_or(u32::MAX)
        }),
        rounds: state.map_or(0, GameState::round),
        cities_revealed: metrics::cities_revealed(events()),
        slow_decisions: metrics::slow_decisions(records, &thinking),
        seats,
    }
}

fn sum(measures: &[Measure], f: impl Fn(&Measure) -> u64) -> u64 {
    measures.iter().map(f).sum()
}

fn max(measures: &[Measure], f: impl Fn(&Measure) -> u64) -> u64 {
    measures.iter().map(f).max().unwrap_or(0)
}

/// Maquette #440 : avec `MINES=1`, les mines libérées et leur manche, les entrées, l'état final.
fn trace_mines(seed: u64, runner: Option<&GameRunner>) {
    if std::env::var_os("MINES").is_none() {
        return;
    }
    let Some(runner) = runner else { return };
    let mut state = GameState::default();
    let (mut entries, mut freed, mut city) = (0, Vec::new(), 0);
    let mut seen = 0;
    for entry in runner.log().entries() {
        match &entry.event {
            Event::AdventureSiteEntered { hex, .. } if state.is_occupied_mine(*hex) => entries += 1,
            Event::SiteConquered { player, hex } if state.is_occupied_mine(*hex) => {
                let core = matches!(
                    state
                        .map()
                        .tile_at(arcanum_core::TilePosition::containing(*hex)),
                    Some(arcanum_core::TileId::Core(_))
                );
                freed.push(format!(
                    "{}{}@{}",
                    if core { "R" } else { "C" },
                    player.0,
                    state.round()
                ));
            }
            Event::InteractionStarted { player, .. }
                if state
                    .figure(*player)
                    .is_some_and(|hex| state.city(hex).is_some()) =>
            {
                city += 1;
            }
            _ => {}
        }
        state = arcanum_core::apply(state, &entry.event);
        seen = seen.max(state.mines().len());
    }
    println!(
        "MINES {seed} vues {seen} libérées {} entrées {entries} cité {city} pioche {} manche {} fin {:?} | {}",
        freed.len(),
        state.tile_deck().tiles().len(),
        state.round(),
        state.game_end(),
        freed.join(" ")
    );
}

/// La victoire (sans objet si le scénario n'en a pas) et le score du joueur (MKUE p. 18 à 20).
fn victory_and_score(
    scoring: FinalScoring,
    players: usize,
    state: &GameState,
    standings: &arcanum_core::Standings,
    player: PlayerId,
) -> (Option<bool>, Option<i64>) {
    let solo = final_score(state, player);
    let standing = standings
        .players
        .iter()
        .find(|s| s.player == player)
        .map(|s| s.total);
    let score = if players == 1 {
        Some(solo.total())
    } else {
        standing
    };
    match scoring {
        FinalScoring::None => (None, None),
        FinalScoring::AchievementsWithoutTitles => (None, score),
        FinalScoring::SoloConquest => (Some(solo.conquest.is_some_and(|c| c.all_conquered)), score),
        FinalScoring::AchievementsWithTitles
        | FinalScoring::CompetitiveConquest
        | FinalScoring::Mines => (Some(standings.winners.contains(&player)), score),
        FinalScoring::Cooperative => (
            Some(standings.team.as_ref().is_some_and(|team| team.success)),
            score,
        ),
    }
}

/// Le temps de réflexion de chaque décision de la partie : les mesures sont rangées par siège.
fn thinking_by_decision(records: &[DecisionRecord], timings: &[Vec<Measure>]) -> Vec<u64> {
    let mut seats: Vec<_> = timings.iter().map(|seat| seat.iter()).collect();
    records
        .iter()
        .map(|record| {
            seats
                .get_mut(usize::from(record.player.0))
                .and_then(Iterator::next)
                .map_or(0, |measure| measure.thinking_us)
        })
        .collect()
}

/// Écrit la trace de la partie : une ligne par décision, puis son résultat (C14).
fn write_traces(
    dir: &std::path::Path,
    report: &GameReport,
    runner: &GameRunner,
    timings: &[Vec<Measure>],
) {
    let path = dir.join(format!("game-{}-seed-{}.jsonl", report.game, report.seed));
    let Ok(file) = std::fs::File::create(&path) else {
        eprintln!("cannot write {}", path.display());
        return;
    };
    let mut out = std::io::BufWriter::new(file);
    let records = runner.decision_log().entries();
    let thinking = thinking_by_decision(records, timings);
    for (n, (record, thinking_us)) in records.iter().zip(thinking).enumerate() {
        let line = DecisionLine {
            kind: "decision",
            game: report.game,
            seed: report.seed,
            decision: n,
            player: usize::from(record.player.0),
            view: &record.view,
            legal_actions: &record.legal_actions,
            chosen: record.chosen,
            thinking_us,
        };
        match serde_json::to_string(&line) {
            Ok(line) => {
                if writeln!(out, "{line}").is_err() {
                    return;
                }
            }
            Err(error) => {
                eprintln!("cannot write decision {n} of {}: {error}", path.display());
                return;
            }
        }
    }
    let _ = writeln!(out, "{}", game_line(report));
}

/// Une ligne `decision` d'une trace (C14).
#[derive(serde::Serialize)]
struct DecisionLine<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    game: u64,
    seed: u64,
    decision: usize,
    player: usize,
    view: &'a PlayerView,
    legal_actions: &'a [Action],
    chosen: usize,
    thinking_us: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcanum_core::{Enemy, EnemyToken, EventLog, Hex, ScenarioId, new_game};

    // Spec #299, C9, issue #504 : plus de décision en attente, mais pas de fin de partie.
    #[test]
    fn stopped_game_is_not_finished() {
        let random = SeatSpec::Level(arcanum_core::AiLevel::Random);
        let config = ArenaConfig::new(ScenarioId::FirstReconnaissance, vec![random]);
        let game = game_config(&config, 0);
        let opening = new_game(&game, &mut game.rngs());
        // Entre deux manches, sans la suivante : personne n'a d'action.
        let mut log = EventLog::default();
        for event in opening.into_iter().chain([Event::RoundEnded { round: 1 }]) {
            log.push(0, event);
        }
        let mut runner = GameRunner::resume(log, Default::default(), Vec::new()).expect("reprise");
        assert_eq!(pending_decision(runner.state()), None);
        assert_eq!(play_out(&mut runner, 10), GameOutcome::NoLegalAction);
    }

    // Spec #402, C14 : les combats de cité à plusieurs d'un siège vont dans son rapport, lus dans le
    // journal de la partie.
    #[test]
    fn seat_report_has_its_team_city_fights() {
        let hard = SeatSpec::Level(arcanum_core::AiLevel::Random);
        let config = ArenaConfig::new(ScenarioId::BlitzCooperation, vec![hard.clone(), hard]);
        let game = game_config(&config, 0);
        let city = Hex { q: 4, r: 0 };
        let (player, other) = (PlayerId(1), PlayerId(0));
        let fight = [
            Event::CooperativeAssaultProposed {
                initiator: player,
                city,
                shares: vec![(player, 1), (other, 1)],
            },
            Event::CooperativeAssaultStarted { shares: Vec::new() },
            Event::CombatStarted {
                player,
                enemies: vec![(city, EnemyToken::new(Enemy::FireMages, 1))],
            },
            Event::CombatEnded { player },
        ];
        let mut log = EventLog::default();
        let opening = new_game(&game, &mut game.rngs());
        for event in opening.into_iter().chain(fight) {
            log.push(0, event);
        }
        let runner = GameRunner::resume(log, Default::default(), Vec::new()).expect("reprise");
        let report = measure(
            0,
            1,
            Vec::new(),
            GameOutcome::DecisionCap,
            &game.scenario,
            Some(&runner),
            &[Vec::new(), Vec::new()],
        );
        let fights = report.seats.iter().map(|seat| seat.team_city_fights);
        let counted: Vec<(u32, u32)> = fights.map(|f| (f.started, f.fruitless)).collect();
        assert_eq!(counted, [(0, 0), (1, 1)]);
    }
}
