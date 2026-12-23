//! Issue #333 : lecture des arguments de `oracle`, à la main comme ceux de `arena`, en anglais.

use std::path::Path;

use arcanum_core::AiLevel;

use super::{OracleConfig, Question};
use crate::heuristic::AiParams;

/// Ce que demande la ligne de commande.
#[derive(Debug)]
pub enum Command {
    Help,
    Run(Box<OracleConfig>),
}

/// L'usage de `oracle`.
pub const USAGE: &str = "\
Usage: oracle <fights|sites|cities> [options]

Replays solo conquest games of a computer player and, at each opportunity, plays the fight on a
copy of the game with a much larger search. One line of JSON per opportunity on standard output,
as soon as it is known; the summary on standard error.

  fights                   rampaging enemies next to the hero, not challenged all turn
  sites                    adventure sites the hero stood on without entering, once per site
  cities                   a city placed next to the hero at the start of each late round

  --games <n>              games (default 50)
  --seed <g>               seed of game 0; game k uses g + k, as in arena (default 1)
  --threads <n>            games played in parallel (default: number of cores)
  --level <easy|normal>    the observed player (default normal)
  --params <file.ron>      its parameters, instead of those of its level
  --same-budget            the oracle searches no wider than the player: what it wins, the player
                           could find but does not choose
  --city-levels <l>,...    cities: levels of the city, from 1 to 11 (default 5)
  --defenders <n>          cities: only n defenders of the garrison
  --help                   show this help

Exit code: 0, or 2 for refused arguments.";

/// La première manche où une cité est posée : celles d'avant n'en voient pas.
const FIRST_CITY_ROUND: u32 = 4;

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }
    let (question, options) = args
        .split_first()
        .ok_or("a question is required: fights, sites or cities.")?;
    let cities = question == "cities";
    if !cities && question != "fights" && question != "sites" {
        return Err(format!(
            "unknown question: {question} (fights, sites or cities)."
        ));
    }
    let mut games = 50;
    let mut seed = 1;
    let mut threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut level = AiLevel::Normal;
    let mut file = None;
    let mut same_budget = false;
    let mut levels = vec![5];
    let mut defenders = None;
    let mut options = options.iter().map(String::as_str);
    while let Some(name) = options.next() {
        let mut value = || options.next().ok_or(format!("{name} needs a value."));
        match name {
            "--games" => games = positive(name, value()?)?,
            "--seed" => seed = number(name, value()?)?,
            "--threads" => threads = positive(name, value()?)?,
            "--level" => level = heuristic_level(value()?)?,
            "--params" => file = Some(value()?),
            "--same-budget" => same_budget = true,
            "--city-levels" if cities => levels = city_levels(value()?)?,
            "--defenders" if cities => defenders = Some(positive(name, value()?)?),
            "--city-levels" | "--defenders" => {
                return Err(format!("{name} only goes with cities."));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    let params = match file {
        Some(file) => {
            AiParams::load(Path::new(file)).map_err(|error| format!("--params {file}: {error}"))?
        }
        None => AiParams::embedded(level).ok_or("--level must be easy or normal.")?,
    };
    let question = match question.as_str() {
        "fights" => Question::Fights,
        "sites" => Question::Sites,
        _ => Question::Cities {
            levels,
            defenders,
            from_round: FIRST_CITY_ROUND,
        },
    };
    let mut config = OracleConfig {
        games,
        seed,
        threads,
        ..OracleConfig::new(question, params)
    };
    if same_budget {
        config.strong = config.params.clone();
    }
    Ok(Command::Run(Box::new(config)))
}

fn number<T: std::str::FromStr>(name: &str, value: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{name} must be an integer: {value}"))
}

fn positive<T: std::str::FromStr + PartialOrd + From<u8>>(
    name: &str,
    value: &str,
) -> Result<T, String> {
    number(name, value)
        .ok()
        .filter(|n| *n >= T::from(1))
        .ok_or_else(|| format!("{name} must be a positive integer: {value}"))
}

fn heuristic_level(name: &str) -> Result<AiLevel, String> {
    match name {
        "easy" => Ok(AiLevel::Easy),
        "normal" => Ok(AiLevel::Normal),
        _ => Err(format!("--level must be easy or normal: {name}")),
    }
}

fn city_levels(list: &str) -> Result<Vec<u8>, String> {
    list.split(',')
        .map(|level| {
            level
                .parse()
                .ok()
                .filter(|level| (1..=11).contains(level))
                .ok_or_else(|| format!("--city-levels must be levels from 1 to 11: {list}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Command, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse(&args)
    }

    fn config(line: &str) -> OracleConfig {
        match parsed(line) {
            Ok(Command::Run(config)) => *config,
            other => panic!("{line} : {other:?}"),
        }
    }

    // Issue #333 : la question, puis les options, avec leurs défauts.
    #[test]
    fn oracle_arguments_are_read() {
        let normal = AiParams::embedded(AiLevel::Normal).expect("Normal");
        let fights = config("fights");
        assert_eq!(fights.question, Question::Fights);
        assert_eq!((fights.games, fights.seed), (50, 1));
        assert!(fights.threads >= 1);
        assert_eq!(fights.params, normal);
        assert!(fights.strong.planner.max_nodes > normal.planner.max_nodes);

        let sites = config("sites --games 5 --seed 7 --threads 2 --level easy --same-budget");
        assert_eq!(sites.question, Question::Sites);
        assert_eq!((sites.games, sites.seed, sites.threads), (5, 7, 2));
        assert_eq!(
            Some(&sites.params),
            AiParams::embedded(AiLevel::Easy).as_ref()
        );
        assert_eq!(sites.strong, sites.params);

        let cities = |levels: &[u8], defenders| Question::Cities {
            levels: levels.to_vec(),
            defenders,
            from_round: 4,
        };
        assert_eq!(config("cities").question, cities(&[5], None));
        assert_eq!(
            config("cities --city-levels 5,8 --defenders 1").question,
            cities(&[5, 8], Some(1))
        );
        assert!(matches!(parsed("--help"), Ok(Command::Help)));
    }

    // Issue #333 : `--params` remplace les paramètres du joueur observé.
    #[test]
    fn oracle_reads_a_parameter_file() {
        let mut params = AiParams::embedded(AiLevel::Normal).expect("Normal");
        params.planner.horizon = Some(1);
        let file = std::env::temp_dir().join(format!("oracle-params-{}.ron", std::process::id()));
        std::fs::write(&file, ron::to_string(&params).expect("RON")).expect("fichier");
        assert_eq!(
            config(&format!("fights --params {}", file.display())).params,
            params
        );
        let _ = std::fs::remove_file(&file);
    }

    // Issue #333 : un refus nomme l'argument fautif.
    #[test]
    fn bad_oracle_arguments_are_refused() {
        for (line, expected) in [
            ("", "fights, sites or cities"),
            ("duels", "duels"),
            ("fights --games 0", "--games"),
            ("fights --games", "--games"),
            ("fights --seed x", "--seed"),
            ("fights --level random", "random"),
            ("fights --params missing.ron", "missing.ron"),
            ("fights --city-levels 5", "--city-levels"),
            ("sites --defenders 1", "--defenders"),
            ("cities --city-levels 12", "--city-levels"),
            ("cities --defenders 0", "--defenders"),
            ("fights --colour red", "--colour"),
        ] {
            match parsed(line) {
                Err(message) => assert!(message.contains(expected), "{line} : {message}"),
                Ok(command) => panic!("{line} accepté : {command:?}"),
            }
        }
    }
}
