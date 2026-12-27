//! Spec #304 : lecture des arguments de `tune`, à la main comme ceux de l'arène, messages en anglais.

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
pub fn parse(_args: &[String]) -> Result<Command, String> {
    todo!()
}
