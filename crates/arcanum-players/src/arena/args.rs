//! Spec #299 : lecture des arguments de `arena`, à la main (D7), messages en anglais (D1).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use arcanum_core::{AiLevel, Hero, MAX_MEGAPOLIS_LEVEL, MIN_MEGAPOLIS_LEVEL, Scenario, ScenarioId};

use crate::heuristic::AiParams;
use crate::search::SearchParams;

use super::{
    ArenaConfig, DEFAULT_MAX_DECISIONS, SearchSeatParams, SeatParams, SeatSpec, TraceConfig,
    TraceGames, every_configuration, hero_name, level_name, player_counts, scenario_name, series,
};

/// Ce que demande la ligne de commande.
#[derive(Debug)]
pub enum Command {
    Help,
    Run {
        configs: Vec<ArenaConfig>,
        json: bool,
    },
    /// Issue #371 : réunit les résultats de plusieurs lots.
    Merge {
        files: Vec<PathBuf>,
        /// Issue #398 : les résultats de la version de référence, à comparer à ceux de `files`.
        before: Vec<PathBuf>,
        series: Option<PathBuf>,
        /// Les séries attendues sont jouées avec `--interactions`.
        interactions: bool,
        /// Spec #304 : ajoute le classement des joueurs.
        ranking: bool,
        /// Spec #304 : juge si la version de `files` est plus faible que celle de `before`.
        check: bool,
    },
}

/// L'usage de `arena`.
pub const USAGE: &str = "\
Usage: arena --scenario <name> [--seats <level>,...] [options]

  --series <file>          instead of --scenario: the series of this file, one per line:
                           name scenario seats first..last [seconds-per-game]
  --batch <i/n>            with --series: only play batch i of n, batches of similar duration
  --merge <file>           sum up this results file; repeatable; with --series: count missing games
                           (add --interactions if the series were played with it)
  --before <file>          with --merge: results of a reference version on the same games, to
                           compare them game by game; repeatable
  --ranking                with --merge: add the Elo ranking of the players of two-player games
  --check                  with --merge and --before: exit with code 3 if a player got weaker (a drop
                           of more than 2.5 errors) or a new anomaly appeared
  --scenario <name>        sandbox, first-reconnaissance, solo-conquest, blitz-conquest,
                           full-conquest, blitz-cooperation, full-cooperation, one-to-return,
                           or all
  --seats <level>,...      one level per seat (easy, normal, hard, expert, random); required unless
                           --scenario all
  --level <level>          with all: the level of every seat (default random)
  --params <n>=<file.ron>  parameters of seat n (from 1), not a random seat; repeatable
  --heroes <hero>,...      arythea, goldyx, norowas, tovak; one per seat (default: drawn per game)
  --games <n>              games (per configuration with all; default 1)
  --seed <g>               seed of game 0; game k uses g + k (default 1)
  --interactions           skills and spells against other players (competitive scenarios)
  --epic                   epic version (with --scenario one-to-return)
  --megapolis <level>      the last city is a Megapolis of this level, 2 to 22 (with --scenario)
  --max-decisions <n>      decisions after which a game is stuck (default 10000)
  --threads <n>            games played in parallel (default: number of cores)
  --search-threads <n>     threads of one search of a hard or expert seat (default 1)
  --results <file.jsonl>   append one line per game as soon as it ends
  --json                   write the report as one line of JSON
  --traces <dir>           write one JSONL file per game into this directory
  --trace-games <n|p%>     only trace the first n games, or the first p percent
  --help                   show this help

Exit code: 0 without anomaly, 1 with at least one, 2 for refused arguments, 3 for a drop
found by --check.";

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    let mut json = false;
    let mut interactions = false;
    let mut epic = false;
    let (mut ranking, mut check) = (false, false);
    let mut params: Vec<&str> = Vec::new();
    let mut merge: Vec<PathBuf> = Vec::new();
    let mut before: Vec<PathBuf> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--json" => json = true,
            "--interactions" => interactions = true,
            "--epic" => epic = true,
            "--ranking" => ranking = true,
            "--check" => check = true,
            "--params" => params.push(iter.next().ok_or("--params needs a value.")?),
            "--merge" => merge.push(iter.next().ok_or("--merge needs a value.")?.into()),
            "--before" => before.push(iter.next().ok_or("--before needs a value.")?.into()),
            name if VALUED.contains(&name) => {
                let value = iter
                    .next()
                    .ok_or_else(|| format!("{name} needs a value."))?;
                values.insert(name, value);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if !merge.is_empty() {
        let other = values
            .keys()
            .copied()
            .find(|&name| name != "--series")
            .or((!params.is_empty()).then_some("--params"))
            .or(json.then_some("--json"))
            .or(epic.then_some("--epic"));
        if let Some(name) = other {
            return Err(format!("{name} is not allowed with --merge."));
        }
        if check && before.is_empty() {
            return Err("--check needs --before.".to_string());
        }
        return Ok(Command::Merge {
            interactions,
            ranking,
            check,
            files: merge,
            before,
            series: values.get("--series").map(PathBuf::from),
        });
    }
    for (name, given) in [
        ("--before", !before.is_empty()),
        ("--ranking", ranking),
        ("--check", check),
    ] {
        if given {
            return Err(format!("{name} only goes with --merge."));
        }
    }
    let max_decisions = positive(&values, "--max-decisions", DEFAULT_MAX_DECISIONS as u64)?;
    let default_threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let threads = positive(&values, "--threads", default_threads)?;
    let search_threads = positive(&values, "--search-threads", 1)?;
    let runtime = ArenaConfig {
        max_decisions: usize::try_from(max_decisions).unwrap_or(usize::MAX),
        threads: usize::try_from(threads).unwrap_or(1),
        search_threads: usize::try_from(search_threads).unwrap_or(1),
        results: values.get("--results").map(PathBuf::from),
        interactions,
        ..ArenaConfig::new(ScenarioId::Sandbox, Vec::new())
    };
    if let Some(file) = values.get("--series") {
        let refused = SERIES_REFUSES
            .iter()
            .find(|name| values.contains_key(*name));
        if let Some(name) = refused
            .copied()
            .or((!params.is_empty()).then_some("--params"))
            .or(epic.then_some("--epic"))
        {
            return Err(format!("{name} is not allowed with --series."));
        }
        let configs = series_configs(file, values.get("--batch").copied(), &runtime)?;
        return Ok(Command::Run { configs, json });
    }
    if values.contains_key("--batch") {
        return Err("--batch only goes with --series.".to_string());
    }
    let scenario = *values
        .get("--scenario")
        .ok_or("--scenario or --series is required.")?;
    let games = positive(&values, "--games", 1)?;
    let seed = match values.get("--seed") {
        Some(seed) => seed
            .parse::<u64>()
            .map_err(|_| format!("--seed must be an integer: {seed}"))?,
        None => 1,
    };
    let traces = match (values.get("--traces"), values.get("--trace-games")) {
        (None, Some(_)) => return Err("--trace-games needs --traces.".to_string()),
        (None, None) => None,
        (Some(dir), limit) => Some(TraceConfig {
            dir: PathBuf::from(dir),
            games: limit.map_or(Ok(TraceGames::All), |limit| trace_games(limit))?,
        }),
    };
    let base = ArenaConfig {
        games,
        seed,
        traces,
        ..runtime
    };
    let configs = if scenario == "all" {
        if values.contains_key("--seats") {
            return Err("--seats is not allowed with --scenario all (use --level).".to_string());
        }
        if values.contains_key("--heroes") {
            return Err("--heroes is not allowed with --scenario all.".to_string());
        }
        if !params.is_empty() {
            return Err("--params is not allowed with --scenario all.".to_string());
        }
        if epic {
            return Err("--epic is not allowed with --scenario all.".to_string());
        }
        if values.contains_key("--megapolis") {
            return Err("--megapolis is not allowed with --scenario all.".to_string());
        }
        let level = values
            .get("--level")
            .map_or(Ok(AiLevel::Random), |l| level(l))?;
        every_configuration(level, &base)
    } else {
        if values.contains_key("--level") {
            return Err("--level only goes with --scenario all (use --seats).".to_string());
        }
        let id = ScenarioId::ALL
            .into_iter()
            .find(|&id| scenario_name(id) == scenario)
            .ok_or_else(|| format!("unknown scenario for --scenario: {scenario}"))?;
        let seats = values
            .get("--seats")
            .ok_or("--seats is required unless --scenario all.")?
            .split(',')
            .map(|name| level(name).map(SeatSpec::Level))
            .collect::<Result<Vec<_>, _>>()?;
        if !player_counts(id).contains(&seats.len()) {
            return Err(format!(
                "{scenario} takes {}: {} seat{} given.",
                players_text(id),
                seats.len(),
                if seats.len() == 1 { "" } else { "s" }
            ));
        }
        let heroes = match values.get("--heroes") {
            Some(list) => Some(heroes(list, seats.len())?),
            None => None,
        };
        let (params, search_params) = seat_params(&params, &seats)?;
        if epic && id != ScenarioId::OneToReturn {
            return Err(format!("--epic is not allowed with {scenario}."));
        }
        let megapolis = match values.get("--megapolis") {
            Some(level) => Some(megapolis(level, id, epic, seats.len())?),
            None => None,
        };
        vec![ArenaConfig {
            epic,
            megapolis,
            scenario: id,
            seats,
            heroes,
            params,
            search_params,
            ..base
        }]
    };
    Ok(Command::Run { configs, json })
}

/// Arguments suivis d'une valeur.
const VALUED: [&str; 15] = [
    "--scenario",
    "--seats",
    "--level",
    "--heroes",
    "--games",
    "--seed",
    "--max-decisions",
    "--threads",
    "--traces",
    "--trace-games",
    "--search-threads",
    "--results",
    "--series",
    "--batch",
    "--megapolis",
];

/// Ce qu'un fichier de séries dit lui-même, ou ne permet pas.
const SERIES_REFUSES: [&str; 9] = [
    "--scenario",
    "--seats",
    "--level",
    "--heroes",
    "--games",
    "--seed",
    "--traces",
    "--trace-games",
    "--megapolis",
];

/// Les configurations d'un fichier de séries : toutes, ou celles d'un lot (`i/n`).
fn series_configs(
    file: &str,
    batch: Option<&str>,
    runtime: &ArenaConfig,
) -> Result<Vec<ArenaConfig>, String> {
    let series = series::load(Path::new(file))?;
    let (batch, batches) = match batch {
        None => (1, 1),
        Some(text) => text
            .split_once('/')
            .and_then(|(i, n)| Some((i.parse::<usize>().ok()?, n.parse::<usize>().ok()?)))
            .filter(|&(i, n)| (1..=n).contains(&i))
            .ok_or_else(|| format!("--batch must be i/n with 1 <= i <= n: {text}"))?,
    };
    Ok(series::batch(&series, batch, batches)
        .into_iter()
        .map(|config| ArenaConfig {
            max_decisions: runtime.max_decisions,
            threads: runtime.threads,
            search_threads: runtime.search_threads,
            results: runtime.results.clone(),
            interactions: runtime.interactions,
            ..config
        })
        .collect())
}

fn positive(values: &BTreeMap<&str, &str>, name: &str, default: u64) -> Result<u64, String> {
    match values.get(name) {
        None => Ok(default),
        Some(value) => value
            .parse::<u64>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| format!("{name} must be a positive integer: {value}")),
    }
}

/// Spec #502 : le niveau d'une Mégapole que ce scénario permet à ce nombre de joueurs.
fn megapolis(level: &str, id: ScenarioId, epic: bool, players: usize) -> Result<u8, String> {
    let scenario = Scenario::of(id).for_players(players);
    let scenario = if epic {
        scenario.with_epic_version()
    } else {
        scenario
    };
    if !scenario.allows_megapolis() {
        return Err(format!(
            "--megapolis is not allowed with {}.",
            scenario_name(id)
        ));
    }
    level
        .parse::<u8>()
        .ok()
        .filter(|&level| scenario.with_megapolis(level).is_ok())
        .ok_or_else(|| {
            format!("--megapolis needs a level from {MIN_MEGAPOLIS_LEVEL} to {MAX_MEGAPOLIS_LEVEL}: {level}")
        })
}

fn level(name: &str) -> Result<AiLevel, String> {
    AiLevel::ALL
        .into_iter()
        .find(|&level| level_name(level) == name)
        .ok_or_else(|| format!("unknown level: {name}"))
}

/// Les paramètres des sièges : ceux des heuristiques, et ceux des sièges qui cherchent.
type Params = (Vec<Option<SeatParams>>, Vec<Option<SearchSeatParams>>);

/// Spec #201, issue #371 : les `--params <n>=<fichier>`, lus et validés, un par siège au plus.
fn seat_params(given: &[&str], seats: &[SeatSpec]) -> Result<Params, String> {
    let mut params: Vec<Option<SeatParams>> = vec![None; seats.len()];
    let mut search: Vec<Option<SearchSeatParams>> = vec![None; seats.len()];
    for value in given {
        let refused = || {
            format!(
                "--params needs <seat>=<file.ron>, with a seat from 1 to {}: {value}",
                seats.len()
            )
        };
        let (seat, file) = value.split_once('=').ok_or_else(refused)?;
        let index = seat
            .parse::<usize>()
            .ok()
            .filter(|&n| (1..=seats.len()).contains(&n))
            .ok_or_else(refused)?
            - 1;
        if params[index].is_some() || search[index].is_some() {
            return Err(format!("--params gives seat {seat} twice."));
        }
        let path = PathBuf::from(file);
        let unreadable = |error: String| format!("--params {seat}: {}: {error}", path.display());
        match seats[index] {
            SeatSpec::Level(AiLevel::Easy | AiLevel::Normal) => {
                let loaded =
                    AiParams::load(&path).map_err(|error| unreadable(error.to_string()))?;
                params[index] = Some(SeatParams {
                    path,
                    params: loaded,
                });
            }
            SeatSpec::Level(AiLevel::Hard | AiLevel::Expert) => {
                let loaded =
                    SearchParams::load(&path).map_err(|error| unreadable(error.to_string()))?;
                search[index] = Some(SearchSeatParams {
                    path,
                    params: loaded,
                });
            }
            ref other => {
                return Err(format!(
                    "--params {seat}: seat {seat} is {}, which has no parameters.",
                    other.name()
                ));
            }
        }
    }
    Ok((params, search))
}

fn heroes(list: &str, seats: usize) -> Result<Vec<Hero>, String> {
    let mut heroes = Vec::new();
    for name in list.split(',') {
        let hero = Hero::ALL
            .into_iter()
            .find(|&hero| hero_name(hero) == name)
            .ok_or_else(|| format!("unknown hero for --heroes: {name}"))?;
        if heroes.contains(&hero) {
            return Err(format!("--heroes takes each hero once: {name} repeated."));
        }
        heroes.push(hero);
    }
    if heroes.len() != seats {
        return Err(format!(
            "--heroes needs one hero per seat: {} for {seats} seats.",
            heroes.len()
        ));
    }
    Ok(heroes)
}

fn trace_games(text: &str) -> Result<TraceGames, String> {
    let refused = || format!("--trace-games must be n > 0 or p% with 0 < p <= 100: {text}");
    match text.strip_suffix('%') {
        Some(percent) => percent
            .parse::<f64>()
            .ok()
            .filter(|&p| p > 0.0 && p <= 100.0)
            .map(TraceGames::Percent)
            .ok_or_else(refused),
        None => text
            .parse::<u64>()
            .ok()
            .filter(|&n| n > 0)
            .map(TraceGames::First)
            .ok_or_else(refused),
    }
}

fn players_text(id: ScenarioId) -> String {
    let counts = player_counts(id);
    match (counts.first(), counts.last()) {
        (Some(1), Some(1)) => "1 player".to_string(),
        (Some(low), Some(high)) => format!("{low} to {high} players"),
        _ => "no player".to_string(),
    }
}

/// Prépare le dossier des traces avant de jouer : refus si c'est un fichier ou s'il ne peut pas
/// être créé (L2).
pub fn prepare_traces(dir: &Path) -> Result<(), String> {
    if dir.is_file() {
        return Err(format!("--traces is a file: {}", dir.display()));
    }
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("--traces cannot be created: {} ({error})", dir.display()))
}

/// Issue #371 : vérifie avant de jouer que le fichier des résultats peut être écrit.
pub fn prepare_results(file: &Path) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .map(drop)
        .map_err(|error| format!("--results cannot be written: {} ({error})", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn run(line: &str) -> (Vec<ArenaConfig>, bool) {
        match parse(&args(line)) {
            Ok(Command::Run { configs, json }) => (configs, json),
            other => panic!("{line} : {other:?}"),
        }
    }

    // Spec #299 : les arguments lus, défauts compris.
    #[test]
    fn arguments_are_read() {
        let (configs, json) = run("--scenario blitz-conquest --seats random,random");
        assert!(!json);
        let config = &configs[0];
        assert_eq!(config.scenario, ScenarioId::BlitzConquest);
        assert_eq!(config.seats.len(), 2);
        assert!(matches!(config.seats[0], SeatSpec::Level(AiLevel::Random)));
        assert_eq!(
            (config.games, config.seed, config.max_decisions),
            (1, 1, 10_000)
        );
        assert!(config.threads >= 1);
        assert!(config.heroes.is_none() && config.traces.is_none());
        let (configs, json) = run(
            "--scenario full-conquest --seats random,random --heroes tovak,goldyx --games 5 \
             --seed 7 --max-decisions 50 --threads 3 --json --traces out --trace-games 20%",
        );
        assert!(json);
        let config = &configs[0];
        assert_eq!(config.heroes, Some(vec![Hero::Tovak, Hero::Goldyx]));
        assert_eq!(
            (
                config.games,
                config.seed,
                config.max_decisions,
                config.threads
            ),
            (5, 7, 50, 3)
        );
        let traces = config.traces.as_ref().expect("traces");
        assert_eq!(traces.dir, std::path::PathBuf::from("out"));
        assert_eq!(traces.games, TraceGames::Percent(20.0));
        assert!(matches!(parse(&args("--help")), Ok(Command::Help)));
    }

    // Spec #299 : `all` donne les 19 configurations, `--level` en fixe le niveau.
    #[test]
    fn scenario_all_gives_every_configuration() {
        let (configs, _) = run("--scenario all --games 20 --trace-games 2 --traces t");
        assert_eq!(configs.len(), 19);
        assert!(configs.iter().all(|config| config.games == 20));
        assert_eq!(
            configs[0].traces.as_ref().map(|t| t.games),
            Some(TraceGames::First(2))
        );
        assert_eq!(run("--scenario all --level random").0.len(), 19);
    }

    // Spec #299, L1 : chaque refus nomme l'argument fautif.
    #[test]
    fn bad_arguments_are_refused() {
        let cases = [
            ("--seats random", "--scenario"),
            ("--scenario nowhere --seats random", "nowhere"),
            ("--scenario blitz-conquest --seats wizard,random", "wizard"),
            (
                "--scenario blitz-conquest --seats random",
                "blitz-conquest takes 2 to 4 players: 1 seat given.",
            ),
            ("--scenario blitz-conquest", "--seats"),
            (
                "--scenario blitz-conquest --seats random,random --level random",
                "--level",
            ),
            (
                "--scenario blitz-conquest --seats random,random --heroes tovak",
                "--heroes",
            ),
            (
                "--scenario blitz-conquest --seats random,random --heroes tovak,tovak",
                "tovak",
            ),
            (
                "--scenario blitz-conquest --seats random,random --heroes tovak,merlin",
                "merlin",
            ),
            ("--scenario all --heroes tovak", "--heroes"),
            ("--scenario sandbox --seats random --games 0", "--games"),
            ("--scenario sandbox --seats random --seed x", "--seed"),
            (
                "--scenario sandbox --seats random --max-decisions 0",
                "--max-decisions",
            ),
            ("--scenario sandbox --seats random --threads 0", "--threads"),
            (
                "--scenario sandbox --seats random --trace-games 2",
                "--trace-games",
            ),
            (
                "--scenario sandbox --seats random --traces t --trace-games 0",
                "--trace-games",
            ),
            (
                "--scenario sandbox --seats random --traces t --trace-games 150%",
                "--trace-games",
            ),
            (
                "--scenario sandbox --seats random --traces t --trace-games x",
                "--trace-games",
            ),
            ("--scenario sandbox --seats random --games", "--games"),
            ("--scenario sandbox --seats random --colour red", "--colour"),
        ];
        for (line, expected) in cases {
            match parse(&args(line)) {
                Err(message) => assert!(message.contains(expected), "{line} : {message}"),
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
    }

    /// Un dossier de test neuf, propre à `name`.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("arena-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dossier");
        dir
    }

    /// Un fichier de paramètres : ceux de Normal, à l'horizon `horizon`.
    fn params_file(dir: &Path, name: &str, horizon: Option<u32>) -> PathBuf {
        let mut params = crate::heuristic::AiParams::embedded(AiLevel::Normal).expect("Normal");
        params.planner.horizon = horizon;
        let path = dir.join(name);
        std::fs::write(&path, ron::to_string(&params).expect("RON")).expect("fichier");
        path
    }

    // Spec #201 : les niveaux `easy` et `normal`, et `--params` (siège compté de 1).
    #[test]
    fn heuristic_levels_and_params_are_read() {
        let (configs, _) = run("--scenario blitz-conquest --seats easy,normal");
        let seats = &configs[0].seats;
        assert!(matches!(seats[0], SeatSpec::Level(AiLevel::Easy)));
        assert!(matches!(seats[1], SeatSpec::Level(AiLevel::Normal)));
        assert!(configs[0].params.iter().all(Option::is_none));
        assert_eq!(run("--scenario all --level normal").0.len(), 19);

        let dir = scratch("params");
        let file = params_file(&dir, "one.ron", Some(1));
        let line = format!(
            "--scenario blitz-conquest --seats random,normal --params 2={}",
            file.display()
        );
        let (configs, _) = run(&line);
        let params = &configs[0].params;
        assert_eq!(params.len(), 2);
        assert!(params[0].is_none());
        let seat = params[1].as_ref().expect("paramètres du siège 2");
        assert_eq!(seat.path, file);
        assert_eq!(seat.params.planner.horizon, Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Spec #303, C11 et L3 : les niveaux `hard` et `expert`, sans `--params`.
    #[test]
    fn arena_knows_the_new_levels() {
        let (configs, _) = run("--scenario blitz-conquest --seats hard,expert");
        let seats = &configs[0].seats;
        assert!(matches!(seats[0], SeatSpec::Level(AiLevel::Hard)));
        assert!(matches!(seats[1], SeatSpec::Level(AiLevel::Expert)));
        assert_eq!(run("--scenario all --level hard").0.len(), 19);
    }

    // Issue #371 : `--params` accepte aussi un siège Difficile ou Expert (remplace le refus de la
    // limite L3 de la spec #303).
    #[test]
    fn search_params_are_read() {
        let dir = scratch("search-params");
        let file = search_params_file(&dir, "hard.ron", |params| params.horizon = 1);
        let line = format!(
            "--scenario blitz-conquest --seats normal,expert --params 2={}",
            file.display()
        );
        let (configs, _) = run(&line);
        let config = &configs[0];
        assert!(config.params.iter().all(Option::is_none));
        let seat = config.search_params[1].as_ref().expect("siège 2");
        assert_eq!((seat.path.clone(), seat.params.horizon), (file, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Issue #371 : les erreurs de `SearchParams`, avec l'argument et le fichier.
    #[test]
    fn bad_search_params_are_refused() {
        let dir = scratch("bad-search-params");
        let zero = search_params_file(&dir, "zero.ron", |params| params.horizon = 0);
        let normal = params_file(&dir, "normal.ron", None);
        let missing = dir.join("missing.ron");
        for (file, expected) in [
            (zero, "horizon must be at least 1"),
            (normal, "invalid RON"),
            (missing, "cannot read"),
        ] {
            let line = format!(
                "--scenario solo-conquest --seats hard --params 1={}",
                file.display()
            );
            match parse(&args(&line)) {
                Err(message) => {
                    assert!(message.contains(expected), "{line} : {message}");
                    assert!(message.contains("--params 1"), "{line} : {message}");
                }
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn search_params_file(
        dir: &Path,
        name: &str,
        change: impl Fn(&mut crate::search::SearchParams),
    ) -> PathBuf {
        let mut params = crate::search::SearchParams::embedded(AiLevel::Hard).expect("Difficile");
        change(&mut params);
        let path = dir.join(name);
        std::fs::write(&path, ron::to_string(&params).expect("RON")).expect("fichier");
        path
    }

    // Issue #371 : fils d'une recherche (un par défaut) et fichier de résultats.
    #[test]
    fn search_threads_and_results_are_read() {
        let (configs, _) = run("--scenario solo-conquest --seats hard");
        assert_eq!(configs[0].search_threads, 1);
        assert!(configs[0].results.is_none());
        let (configs, _) =
            run("--scenario solo-conquest --seats hard --search-threads 2 --results out.jsonl");
        assert_eq!(configs[0].search_threads, 2);
        assert_eq!(configs[0].results, Some(PathBuf::from("out.jsonl")));
    }

    // Issue #371 : `--series` et `--batch` donnent les parties d'un lot ; `--merge` réunit des
    // résultats ; chaque refus nomme l'argument.
    #[test]
    fn series_batch_and_merge_are_read() {
        let dir = scratch("series");
        let file = dir.join("series.txt");
        std::fs::write(&file, "a solo-conquest normal 1..4\n").expect("fichier");
        let file = file.display();
        let (configs, _) = run(&format!(
            "--series {file} --batch 1/2 --results r.jsonl --threads 3"
        ));
        assert_eq!(configs.len(), 2);
        for config in &configs {
            assert_eq!(config.series.as_deref(), Some("a"));
            assert_eq!(config.results, Some(PathBuf::from("r.jsonl")));
            assert_eq!(config.threads, 3);
        }
        assert_eq!(run(&format!("--series {file}")).0.len(), 4);
        let (configs, _) = run(&format!(
            "--series {file} --search-threads 2 --interactions --max-decisions 9"
        ));
        let config = &configs[0];
        assert_eq!((config.search_threads, config.max_decisions), (2, 9));
        assert!(config.interactions);
        match parse(&args(&format!("--merge a --merge b --series {file}"))) {
            Ok(Command::Merge { files, series, .. }) => {
                assert_eq!(files, [PathBuf::from("a"), PathBuf::from("b")]);
                assert!(series.is_some());
            }
            other => panic!("{other:?}"),
        }
        // Issue #398 : les résultats de la version de référence, à part.
        match parse(&args("--merge a --before b --before c")) {
            Ok(Command::Merge { files, before, .. }) => {
                assert_eq!(files, [PathBuf::from("a")]);
                assert_eq!(before, [PathBuf::from("b"), PathBuf::from("c")]);
            }
            other => panic!("{other:?}"),
        }
        // Les parties attendues sont celles jouées avec `--interactions`.
        assert!(matches!(
            parse(&args("--merge a --interactions")),
            Ok(Command::Merge {
                interactions: true,
                ..
            })
        ));
        // Spec #304 : le classement et le garde-fou, à la demande.
        for (line, expected) in [
            ("--merge a", (false, false)),
            ("--merge a --ranking", (true, false)),
            ("--merge a --before b --check", (false, true)),
        ] {
            match parse(&args(line)) {
                Ok(Command::Merge { ranking, check, .. }) => {
                    assert_eq!((ranking, check), expected, "{line}");
                }
                other => panic!("{line} : {other:?}"),
            }
        }
        for (line, expected) in [
            ("--merge a --check".to_string(), "--before"),
            (format!("--series {file} --ranking"), "--ranking"),
            (format!("--series {file} --check"), "--check"),
            (
                format!("--series {file} --traces t --trace-games 2"),
                "--traces",
            ),
            (format!("--series {file} --trace-games 2"), "--trace-games"),
            (
                "--merge a --scenario solo-conquest".to_string(),
                "--scenario",
            ),
            ("--merge a --batch 9/2".to_string(), "--batch"),
            (
                "--scenario solo-conquest --seats hard --before b".to_string(),
                "--before",
            ),
            ("--merge a --params 1=x.ron".to_string(), "--params"),
            (format!("--series {file} --batch 3/2"), "--batch"),
            (format!("--series {file} --batch 0/2"), "--batch"),
            (format!("--series {file} --batch x"), "--batch"),
            (
                "--scenario solo-conquest --seats hard --batch 1/2".to_string(),
                "--batch",
            ),
            (
                format!("--series {file} --scenario solo-conquest"),
                "--series",
            ),
            ("--series nowhere.txt".to_string(), "nowhere.txt"),
            (
                "--scenario solo-conquest --seats hard --search-threads 0".to_string(),
                "--search-threads",
            ),
        ] {
            match parse(&args(&line)) {
                Err(message) => assert!(message.contains(expected), "{line} : {message}"),
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Spec #201, L5 : `--params` refusé nomme l'argument, rien n'est joué.
    #[test]
    fn bad_params_are_refused() {
        let dir = scratch("bad-params");
        let good = params_file(&dir, "good.ron", None);
        let zero = params_file(&dir, "zero.ron", Some(0));
        let broken = dir.join("broken.ron");
        std::fs::write(&broken, "(planner: (").expect("fichier");
        let missing = dir.join("missing.ron");
        let (good, zero, broken, missing) = (
            good.display(),
            zero.display(),
            broken.display(),
            missing.display(),
        );
        let base = "--scenario blitz-conquest --seats random,normal";
        let cases = [
            (format!("{base} --params 3={good}"), "--params"),
            (format!("{base} --params 0={good}"), "--params"),
            (format!("{base} --params x={good}"), "--params"),
            (format!("{base} --params {good}"), "--params"),
            (format!("{base} --params 1={good}"), "random"),
            (
                format!("{base} --params 2={good} --params 2={good}"),
                "--params",
            ),
            (format!("{base} --params 2={missing}"), "missing.ron"),
            (format!("{base} --params 2={broken}"), "broken.ron"),
            (format!("{base} --params 2={zero}"), "horizon"),
            (format!("--scenario all --params 1={good}"), "--params"),
        ];
        for (line, expected) in cases {
            match parse(&args(&line)) {
                Err(message) => {
                    assert!(message.contains(expected), "{line} : {message}");
                    assert!(message.contains("--params"), "{line} : {message}");
                }
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Spec #299, L2 : le dossier des traces est vérifié avant de jouer.
    #[test]
    fn traces_path_checked_first() {
        let base = std::env::temp_dir().join(format!("arena-args-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("dossier");
        let file = base.join("file");
        std::fs::write(&file, "x").expect("fichier");
        assert!(prepare_traces(&file).is_err());
        assert!(prepare_traces(&file.join("below")).is_err());
        assert!(prepare_results(&base).is_err());
        assert_eq!(prepare_results(&base.join("results.jsonl")), Ok(()));
        let dir = base.join("new");
        assert_eq!(prepare_traces(&dir), Ok(()));
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }
}
