//! Spec #426 : lecture des arguments de `train`, à la main comme ceux de l'arène, messages en anglais.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// Ce que demande la ligne de commande.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Help,
    Play {
        plan: PathBuf,
        seed: u64,
        threads: usize,
        out: PathBuf,
    },
    Merge(Vec<PathBuf>),
}

/// L'usage de `train`.
pub const USAGE: &str = "\
Usage: train --plan <file.ron> --out <sums.ron> [options]
       train --merge <sums.ron> [--merge <sums.ron>...]

  --plan <file.ron>    the games to learn from: scenario, players, number (scripts/entrainement/)
  --out <sums.ron>     what they teach, written at every tenth of the run
  --seed <n>           another seed, other games (default 1)
  --threads <n>        games played in parallel (default: number of cores); same result with any number
  --merge <sums.ron>   trains a judge from one or several runs, and prints it; repeatable
  --help               show this help

Exit code: 0, or 2 for refused arguments or files.";

/// Lit les arguments (sans le nom de l'exécutable) ; un refus est un message en anglais.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    let mut merge: Vec<PathBuf> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let name = arg.as_str();
        let mut value = || iter.next().ok_or_else(|| format!("{name} needs a value."));
        match name {
            "--help" | "-h" => return Ok(Command::Help),
            "--merge" => merge.push(value()?.into()),
            "--plan" | "--out" | "--seed" | "--threads" => {
                values.insert(name, value()?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if !merge.is_empty() {
        return match values.keys().next() {
            Some(name) => Err(format!("{name} is not allowed with --merge.")),
            None => Ok(Command::Merge(merge)),
        };
    }
    let required = |name: &str| {
        let value = values.get(name).copied();
        value.ok_or_else(|| format!("{name} is required."))
    };
    let positive = |name: &str| {
        let read = |text: &&str| {
            let number = text.parse::<u64>().ok().filter(|&n| n > 0);
            number.ok_or_else(|| format!("{name} must be a positive integer: {text}"))
        };
        values.get(name).map(read).transpose()
    };
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = positive("--threads")?.map(|n| usize::try_from(n).unwrap_or(1));
    Ok(Command::Play {
        plan: required("--plan")?.into(),
        seed: positive("--seed")?.unwrap_or(1),
        threads: threads.unwrap_or(cores),
        out: required("--out")?.into(),
    })
}
