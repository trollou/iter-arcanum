//! Spec #299 : lecture des arguments de `arena`, à la main (D7), messages en anglais (D1).

use std::path::Path;

use super::ArenaConfig;

/// Ce que demande la ligne de commande.
#[derive(Debug)]
pub enum Command {
    Help,
    Run {
        configs: Vec<ArenaConfig>,
        json: bool,
    },
}

/// L'usage de `arena`.
pub const USAGE: &str = "\
Usage: arena --scenario <name> [--seats <level>,...] [options]

  --scenario <name>        sandbox, first-reconnaissance, solo-conquest, blitz-conquest,
                           full-conquest, blitz-cooperation, full-cooperation, or all
  --seats <level>,...      one level per seat (random); required unless --scenario all
  --level <level>          with all: the level of every seat (default random)
  --heroes <hero>,...      arythea, goldyx, norowas, tovak; one per seat (default: drawn per game)
  --games <n>              games (per configuration with all; default 1)
  --seed <g>               seed of game 0; game k uses g + k (default 1)
  --max-decisions <n>      decisions after which a game is stuck (default 10000)
  --threads <n>            games played in parallel (default: number of cores)
  --json                   write the report as one line of JSON
  --traces <dir>           write one JSONL file per game into this directory
  --trace-games <n|p%>     only trace the first n games, or the first p percent
  --help                   show this help

Exit code: 0 without anomaly, 1 with at least one, 2 for refused arguments.";

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let _ = args;
    todo!()
}

/// Prépare le dossier des traces avant de jouer : refus si c'est un fichier ou s'il ne peut pas
/// être créé (L2).
pub fn prepare_traces(dir: &Path) -> Result<(), String> {
    let _ = dir;
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{SeatSpec, TraceGames};
    use arcanum_core::{AiLevel, Hero, ScenarioId};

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

    // Spec #299 : `all` donne les 16 configurations, `--level` en fixe le niveau.
    #[test]
    fn scenario_all_gives_every_configuration() {
        let (configs, _) = run("--scenario all --games 20 --trace-games 2 --traces t");
        assert_eq!(configs.len(), 16);
        assert!(configs.iter().all(|config| config.games == 20));
        assert_eq!(
            configs[0].traces.as_ref().map(|t| t.games),
            Some(TraceGames::First(2))
        );
        assert_eq!(run("--scenario all --level random").0.len(), 16);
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
        let dir = base.join("new");
        assert_eq!(prepare_traces(&dir), Ok(()));
        assert!(dir.is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }
}
