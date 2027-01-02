//! Spec #299 : le rapport de l'arène, ses statistiques et son résumé lisible.

use serde::Serialize;

use super::metrics::TeamCityFights;
use super::{ArenaConfig, SeatSpec, SlowDecision, hero_name, scenario_name};

/// Les décisions lentes citées par le résumé, les pires d'abord ; le rapport JSON les a toutes.
const SLOW_LISTED: usize = 10;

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
    /// Spec #300 (D7) : actions légales et choix regroupés de ses décisions, en tout et au plus.
    pub legal_total: u64,
    pub legal_max: u64,
    pub choices_total: u64,
    pub choices_max: u64,
    /// Spec #201, avenant 1 : ennemis vaincus et unités recrutées (récompenses comprises).
    pub enemies_defeated: u32,
    pub units_recruited: u32,
    /// Issue #333 : combats engagés contre des ennemis, et ceux où ils sont tous vaincus.
    pub fights_started: u32,
    pub fights_won: u32,
    /// Issue #333 : tours finis sur un site d'aventure où il pouvait entrer, sans y être entré.
    pub idle_adventure_turns: u32,
    /// Issue #333 : cités dont il est devenu le Seigneur.
    pub cities_conquered: u32,
    /// Spec #402 : ses combats d'un assaut coopératif contre des défenseurs de la cité.
    pub team_city_fights: TeamCityFights,
    /// Issue #371 : la plus longue attente d'un de ses tours, et l'attente de chacun.
    pub max_turn_wait_us: u64,
    #[serde(skip)]
    pub turn_waits_us: Vec<u64>,
    /// Le temps de réflexion de chaque décision, pour le centile de la série ; hors du rapport
    /// JSON (une ligne par décision serait trop longue : la trace les porte déjà).
    #[serde(skip)]
    pub thinking_each_us: Vec<u64>,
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
    /// Issue #333 : cités révélées, et décisions de plus d'une seconde.
    pub cities_revealed: u32,
    pub slow_decisions: Vec<SlowDecision>,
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
    /// Spec #300 (D7) : actions légales et choix regroupés par décision, en moyenne et au plus.
    pub mean_legal: Option<f64>,
    pub max_legal: u64,
    pub mean_choices: Option<f64>,
    pub max_choices: u64,
    /// Spec #201, avenant 1 : ennemis vaincus et unités recrutées par partie finie, en moyenne ;
    /// 99e centile du temps de réflexion par décision.
    pub mean_enemies_defeated: Option<f64>,
    pub mean_units_recruited: Option<f64>,
    pub thinking_p99_us: Option<u64>,
    /// Issue #333 : combats engagés par partie finie, part gagnée ; part des tours finis sur un site
    /// d'aventure sans y entrer ; cités prises par partie finie.
    pub mean_fights_started: Option<f64>,
    pub fight_win_rate: Option<f64>,
    pub idle_adventure_rate: Option<f64>,
    pub mean_cities_conquered: Option<f64>,
    /// Issue #371 : attente d'un de ses tours (moyenne, 99e centile, pire) et la graine du pire.
    pub mean_turn_wait_us: Option<f64>,
    pub turn_wait_p99_us: Option<u64>,
    pub max_turn_wait_us: u64,
    pub worst_turn_seed: Option<u64>,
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
    /// Spec #201 : le fichier de paramètres de chaque siège (`--params`), ou `null`.
    pub params: Vec<Option<String>>,
    /// Issue #371 : les fils d'une recherche, qui changent l'attente mais pas les coups.
    pub search_threads: usize,
    /// Spec #206 : avec les compétences et sorts contre les autres joueurs.
    pub interactions: bool,
    /// Spec #439 : en version épique.
    pub epic: bool,
    /// Spec #502 : le niveau de la Mégapole.
    pub megapolis: Option<u8>,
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
    /// Issue #333 : cités révélées par partie finie, et part des parties qui en révèlent une.
    pub mean_cities_revealed: Option<f64>,
    pub city_reveal_rate: Option<f64>,
    pub anomalies: Vec<Anomaly>,
    /// Nombre de rejeux du journal contrôlés (C11).
    pub replay_checks: u64,
}

impl ArenaReport {
    /// Le même rapport sans les temps de réflexion, qui varient d'un lancement à l'autre (C6).
    pub fn without_timings(&self) -> ArenaReport {
        let mut report = self.clone();
        for game in &mut report.games {
            game.slow_decisions.clear();
        }
        for seat in report.games.iter_mut().flat_map(|game| &mut game.seats) {
            seat.thinking_us = 0;
            seat.max_thinking_us = 0;
            seat.thinking_each_us.clear();
            seat.max_turn_wait_us = 0;
            seat.turn_waits_us.clear();
        }
        for seat in &mut report.seats {
            seat.mean_thinking_us = None;
            seat.max_thinking_us = 0;
            seat.thinking_p99_us = None;
            seat.mean_turn_wait_us = None;
            seat.turn_wait_p99_us = None;
            seat.max_turn_wait_us = 0;
            seat.worst_turn_seed = None;
        }
        report
    }
}

/// La ligne `result` d'une trace : les mesures de la partie (C14).
pub(super) fn game_line(report: &GameReport) -> serde_json::Value {
    let mut line = serde_json::json!({ "type": "result" });
    if let (Some(line), Ok(serde_json::Value::Object(game))) =
        (line.as_object_mut(), serde_json::to_value(report))
    {
        line.extend(game);
    }
    line
}

/// Moyenne et écart type (population) ; rien sans valeur (L3).
fn mean_sd(values: &[f64]) -> (Option<f64>, Option<f64>) {
    if values.is_empty() {
        return (None, None);
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    (Some(mean), Some(variance.sqrt()))
}

/// Le 99e centile (rang le plus proche) ; rien sans décision.
pub(super) fn percentile_99(mut values: Vec<u64>) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let rank = (values.len() * 99).div_ceil(100).max(1);
    values.get(rank - 1).copied()
}

/// Les attentes par tour du siège `index` sur la série, chacune avec la graine de sa partie.
fn turn_waits(games: &[GameReport], index: usize) -> impl Iterator<Item = (u64, u64)> + '_ {
    games.iter().flat_map(move |game| {
        game.seats[index]
            .turn_waits_us
            .iter()
            .map(move |&wait| (wait, game.seed))
    })
}

/// La plus longue ; à égalité, la première graine.
fn worst_turn(games: &[GameReport], index: usize) -> Option<(u64, u64)> {
    turn_waits(games, index).max_by_key(|&(wait, seed)| (wait, std::cmp::Reverse(seed)))
}

/// Le rapport de la série à partir des parties jouées, dans l'ordre des k.
pub(super) fn build_report(
    config: &ArenaConfig,
    games: Vec<GameReport>,
    replay_checks: u64,
) -> ArenaReport {
    let finished: Vec<&GameReport> = games
        .iter()
        .filter(|game| game.outcome == GameOutcome::Finished)
        .collect();
    let seats = config
        .seats
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let results: Vec<&SeatResult> = finished.iter().map(|g| &g.seats[index]).collect();
            let wins: Vec<bool> = results.iter().filter_map(|r| r.won).collect();
            let fames: Vec<f64> = results.iter().map(|r| f64::from(r.fame)).collect();
            let scores: Vec<f64> = results
                .iter()
                .filter_map(|r| r.score)
                .map(|s| s as f64)
                .collect();
            let (mean_fame, sd_fame) = mean_sd(&fames);
            let count_mean = |f: fn(&SeatResult) -> u32| {
                mean_sd(&results.iter().map(|r| f64::from(f(r))).collect::<Vec<_>>()).0
            };
            let (mean_score, sd_score) = mean_sd(&scores);
            let ratio = |part: fn(&SeatResult) -> u32, whole: fn(&SeatResult) -> u32| {
                let sum = |f: fn(&SeatResult) -> u32| results.iter().map(|r| f64::from(f(r))).sum();
                let (part, whole): (f64, f64) = (sum(part), sum(whole));
                (whole > 0.0).then_some(part / whole)
            };
            let all = games.iter().map(|g| &g.seats[index]);
            let decisions: u64 = all.clone().map(|r| u64::from(r.decisions)).sum();
            let thinking: u64 = all.clone().map(|r| r.thinking_us).sum();
            let legal: u64 = all.clone().map(|r| r.legal_total).sum();
            let choices: u64 = all.clone().map(|r| r.choices_total).sum();
            let per_decision =
                |total: u64| (decisions > 0).then_some(total as f64 / decisions as f64);
            SeatStats {
                level: spec.name(),
                win_rate: (!wins.is_empty())
                    .then(|| wins.iter().filter(|&&w| w).count() as f64 / wins.len() as f64),
                mean_fame,
                sd_fame,
                mean_score,
                sd_score,
                mean_thinking_us: (decisions > 0).then_some(thinking as f64 / decisions as f64),
                max_thinking_us: all.clone().map(|r| r.max_thinking_us).max().unwrap_or(0),
                mean_legal: per_decision(legal),
                max_legal: all.clone().map(|r| r.legal_max).max().unwrap_or(0),
                mean_choices: per_decision(choices),
                max_choices: all.map(|r| r.choices_max).max().unwrap_or(0),
                mean_enemies_defeated: count_mean(|r| r.enemies_defeated),
                mean_units_recruited: count_mean(|r| r.units_recruited),
                thinking_p99_us: percentile_99(
                    games
                        .iter()
                        .flat_map(|g| g.seats[index].thinking_each_us.iter().copied())
                        .collect(),
                ),
                mean_fights_started: count_mean(|r| r.fights_started),
                fight_win_rate: ratio(|r| r.fights_won, |r| r.fights_started),
                idle_adventure_rate: ratio(|r| r.idle_adventure_turns, |r| r.turns),
                mean_cities_conquered: count_mean(|r| r.cities_conquered),
                mean_turn_wait_us: mean_sd(
                    &turn_waits(&games, index)
                        .map(|(wait, _)| wait as f64)
                        .collect::<Vec<_>>(),
                )
                .0,
                turn_wait_p99_us: percentile_99(
                    turn_waits(&games, index).map(|(wait, _)| wait).collect(),
                ),
                max_turn_wait_us: worst_turn(&games, index).map_or(0, |(wait, _)| wait),
                worst_turn_seed: worst_turn(&games, index).map(|(_, seed)| seed),
            }
        })
        .collect();
    let mean = |f: &dyn Fn(&GameReport) -> f64| {
        mean_sd(&finished.iter().map(|g| f(g)).collect::<Vec<_>>()).0
    };
    let anomalies = games
        .iter()
        .filter(|game| game.outcome != GameOutcome::Finished)
        .map(|game| Anomaly {
            game: game.game,
            seed: game.seed,
            outcome: game.outcome.clone(),
            command: replay_command(config, game.game),
        })
        .collect();
    ArenaReport {
        config: ConfigSummary {
            scenario: scenario_name(config.scenario),
            seats: config.seats.iter().map(SeatSpec::name).collect(),
            heroes: config
                .heroes
                .as_ref()
                .map(|heroes| heroes.iter().map(|&h| hero_name(h)).collect()),
            games: config.games,
            seed: config.seed,
            max_decisions: config.max_decisions,
            interactions: config.interactions,
            epic: config.epic,
            megapolis: config.megapolis,
            search_threads: config.search_threads,
            params: (0..config.seats.len())
                .map(|index| {
                    config
                        .params_path(index)
                        .map(|path| path.display().to_string())
                })
                .collect(),
        },
        mean_decisions: mean(&|g| f64::from(g.decisions)),
        mean_rounds: mean(&|g| f64::from(g.rounds)),
        mean_turns: mean(&|g| g.seats.iter().map(|s| f64::from(s.turns)).sum()),
        mean_cities_revealed: mean(&|g| f64::from(g.cities_revealed)),
        city_reveal_rate: mean(&|g| f64::from(u8::from(g.cities_revealed > 0))),
        games,
        seats,
        anomalies,
        replay_checks,
    }
}

/// La ligne de commande qui rejoue seule la partie `game` de la série (C10).
pub fn replay_command(config: &ArenaConfig, game: u64) -> String {
    let seats: Vec<String> = config.seats.iter().map(SeatSpec::name).collect();
    let mut command = format!(
        "arena --scenario {} --seats {}",
        scenario_name(config.scenario),
        seats.join(",")
    );
    if let Some(heroes) = &config.heroes {
        let heroes: Vec<&str> = heroes.iter().map(|&h| hero_name(h)).collect();
        command += &format!(" --heroes {}", heroes.join(","));
    }
    for index in 0..config.seats.len() {
        if let Some(path) = config.params_path(index) {
            command += &format!(" --params {}={}", index + 1, path.display());
        }
    }
    if config.interactions {
        command += " --interactions";
    }
    if config.epic {
        command += " --epic";
    }
    if let Some(level) = config.megapolis {
        command += &format!(" --megapolis {level}");
    }
    command + &format!(" --seed {} --games 1", config.seed.wrapping_add(game))
}

fn or_dash(value: Option<f64>, format: impl Fn(f64) -> String) -> String {
    value.map_or_else(|| "—".to_string(), format)
}

/// Issue #333 : le nombre de décisions lentes, puis les pires, avec de quoi rejouer la partie.
fn slow_lines(report: &ArenaReport) -> Vec<String> {
    let mut slow: Vec<(&GameReport, &SlowDecision)> = report
        .games
        .iter()
        .flat_map(|game| game.slow_decisions.iter().map(move |slow| (game, slow)))
        .collect();
    if slow.is_empty() {
        return Vec::new();
    }
    slow.sort_by_key(|(_, slow)| std::cmp::Reverse(slow.thinking_us));
    let plural = if slow.len() == 1 { "" } else { "s" };
    let mut lines = vec![format!("{} decision{plural} over 1 s", slow.len())];
    lines.extend(slow.iter().take(SLOW_LISTED).map(|(game, slow)| {
        format!(
            "  {:.2} s: game {} (seed {}), seat {}, decision {} (round {}, turn {})",
            slow.thinking_us as f64 / 1_000_000.0,
            game.game,
            game.seed,
            slow.player + 1,
            slow.decision,
            slow.round,
            slow.turn
        )
    }));
    lines
}

/// Le résumé lisible : une ligne par siège, une de moyennes, une par anomalie (C16).
pub fn summary(report: &ArenaReport) -> String {
    let mut lines = vec![format!(
        "{} ({} seats)",
        report.config.scenario,
        report.seats.len()
    )];
    for (index, seat) in report.seats.iter().enumerate() {
        lines.push(format!(
            "Seat {} ({}): {} wins, fame {} ± {}, score {} ± {}, {} ms per decision",
            index + 1,
            seat.level,
            or_dash(seat.win_rate, |r| format!("{:.0}%", r * 100.0)),
            or_dash(seat.mean_fame, |v| format!("{v:.1}")),
            or_dash(seat.sd_fame, |v| format!("{v:.1}")),
            or_dash(seat.mean_score, |v| format!("{v:.1}")),
            or_dash(seat.sd_score, |v| format!("{v:.1}")),
            or_dash(seat.mean_thinking_us, |v| format!("{:.2}", v / 1000.0)),
        ));
        // Spec #300 (D7).
        lines.push(format!(
            "  choices per decision: legal {} (max {}), grouped {} (max {})",
            or_dash(seat.mean_legal, |v| format!("{v:.1}")),
            seat.max_legal,
            or_dash(seat.mean_choices, |v| format!("{v:.1}")),
            seat.max_choices,
        ));
        // Spec #201, avenant 1.
        lines.push(format!(
            "  per game: {} enemies defeated, {} units recruited; thinking p99 {} ms, max {} ms",
            or_dash(seat.mean_enemies_defeated, |v| format!("{v:.1}")),
            or_dash(seat.mean_units_recruited, |v| format!("{v:.1}")),
            or_dash(seat.thinking_p99_us.map(|v| v as f64), |v| format!(
                "{:.1}",
                v / 1000.0
            )),
            format_args!("{:.1}", seat.max_thinking_us as f64 / 1000.0),
        ));
        // Issue #371.
        if let Some(seed) = seat.worst_turn_seed {
            let seconds = |us: f64| format!("{:.2}", us / 1_000_000.0);
            lines.push(format!(
                "  wait per turn: mean {} s, p99 {} s, max {} s (seed {seed})",
                or_dash(seat.mean_turn_wait_us, seconds),
                or_dash(seat.turn_wait_p99_us.map(|v| v as f64), seconds),
                seconds(seat.max_turn_wait_us as f64),
            ));
        }
        // Issue #333.
        lines.push(format!(
            "  per game: {} fights started ({} won), {} cities taken; {} of turns end on an \
             adventure site not entered",
            or_dash(seat.mean_fights_started, |v| format!("{v:.1}")),
            or_dash(seat.fight_win_rate, |r| format!("{:.0}%", r * 100.0)),
            or_dash(seat.mean_cities_conquered, |v| format!("{v:.1}")),
            or_dash(seat.idle_adventure_rate, |r| format!("{:.1}%", r * 100.0)),
        ));
    }
    lines.push(format!(
        "{} games, {} decisions, {} rounds",
        report.games.len(),
        or_dash(report.mean_decisions, |v| format!("{v:.0}")),
        or_dash(report.mean_rounds, |v| format!("{v:.1}")),
    ));
    // Issue #333.
    lines.push(format!(
        "{} cities revealed per game ({} of games)",
        or_dash(report.mean_cities_revealed, |v| format!("{v:.1}")),
        or_dash(report.city_reveal_rate, |r| format!("{:.0}%", r * 100.0)),
    ));
    lines.extend(slow_lines(report));
    for anomaly in &report.anomalies {
        lines.push(format!(
            "Anomaly in game {} (seed {}): {:?}; replay: {}",
            anomaly.game, anomaly.seed, anomaly.outcome, anomaly.command
        ));
    }
    lines.join("\n")
}
