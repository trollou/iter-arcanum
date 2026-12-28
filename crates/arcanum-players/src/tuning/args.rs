//! Spec #304 : lecture des arguments de `tune`, à la main comme ceux de l'arène, messages en anglais.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// Ce que demande la ligne de commande.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Help,
    Tune {
        plan: PathBuf,
        games: u64,
        seed: u64,
        threads: usize,
        out: PathBuf,
    },
    Average(Vec<PathBuf>),
}

/// L'usage de `tune`.
pub const USAGE: &str = "\
Usage: tune --plan <file.ron> --games <n> --out <file.ron> [options]
       tune --average <file.ron> [--average <file.ron>...]

  --plan <file.ron>     what to tune: scenario, weights, spread, step, planner (scripts/reglage/)
  --games <n>           games to play
  --out <file.ron>      the tuned weights, written at every tenth of the run
  --seed <n>            another seed, another run (default 1)
  --threads <n>         games played in parallel (default: number of cores); same result with any number
  --average <file.ron>  geometric mean of several runs, and how well they agree; repeatable
  --help                show this help

Exit code: 0, or 2 for refused arguments or files.";

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    let mut average: Vec<PathBuf> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let name = arg.as_str();
        let mut value = || iter.next().ok_or_else(|| format!("{name} needs a value."));
        match name {
            "--help" | "-h" => return Ok(Command::Help),
            "--average" => average.push(value()?.into()),
            "--plan" | "--games" | "--out" | "--seed" | "--threads" => {
                values.insert(name, value()?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if !average.is_empty() {
        return match values.keys().next() {
            Some(name) => Err(format!("{name} is not allowed with --average.")),
            None => Ok(Command::Average(average)),
        };
    }
    let given = |name: &str| values.get(name).copied();
    let required = |name: &str| given(name).ok_or_else(|| format!("{name} is required."));
    let positive = |name: &str, text: &str| {
        text.parse::<u64>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| format!("{name} must be a positive integer: {text}"))
    };
    let threads = match given("--threads") {
        Some(text) => usize::try_from(positive("--threads", text)?).unwrap_or(1),
        None => std::thread::available_parallelism().map_or(1, usize::from),
    };
    Ok(Command::Tune {
        plan: required("--plan")?.into(),
        games: positive("--games", required("--games")?)?,
        seed: positive("--seed", given("--seed").unwrap_or("1"))?,
        threads,
        out: required("--out")?.into(),
    })
}
