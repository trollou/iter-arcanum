//! Spec #304 : l'exécutable `tune` règle des poids par auto-jeu, ou fait la moyenne de plusieurs réglages.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use arcanum_players::tuning::{self, Trial, Tuning, TuningPlan, args};

/// Écrit les poids réglés d'un coup : un réglage interrompu garde le dernier dixième en entier.
fn save(out: &Path, tuning: &Tuning) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(tuning, ron::ser::PrettyConfig::default())
        .map_err(|error| error.to_string())?;
    let partial = out.with_extension("partial");
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, out))
        .map_err(|error| format!("--out cannot be written: {} ({error})", out.display()))
}

fn tune(plan: &Path, games: u64, seed: u64, threads: usize, out: &Path) -> Result<(), String> {
    let plan =
        TuningPlan::load(plan).map_err(|error| format!("--plan {}: {error}", plan.display()))?;
    // Un fichier impossible à écrire se dit avant de jouer.
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|error| format!("--out cannot be written: {} ({error})", out.display()))?;
    let start = Instant::now();
    let judge = |trials: &[Trial]| tuning::play(plan.scenario, trials, threads);
    let mut saved = Ok(());
    tuning::tune(&plan, games, seed, judge, |tuning| {
        println!(
            "{} games, {} anomalies, {:.0} s",
            tuning.games,
            tuning.anomalies.len(),
            start.elapsed().as_secs_f64()
        );
        saved = save(out, tuning);
    });
    saved
}

/// Les poids moyens, à coller dans `duel` d'un fichier de recherche, et l'accord des réglages.
fn average(files: &[PathBuf]) -> Result<(), String> {
    let mut runs: Vec<Tuning> = Vec::new();
    for file in files {
        let refused = |error: String| format!("--average {}: {error}", file.display());
        let text = std::fs::read_to_string(file).map_err(|error| refused(error.to_string()))?;
        runs.push(ron::from_str(&text).map_err(|error| refused(error.to_string()))?);
    }
    let weights = tuning::average(&runs).map_err(|error| format!("--average: {error}"))?;
    let games: u64 = runs.iter().map(|run| run.games).sum();
    println!("// {} runs, {games} games", runs.len());
    println!("// The runs agree within the factor on the right (standard deviation).");
    for weight in weights {
        let spread = weight
            .spread
            .map_or(String::new(), |spread| format!(" // x/ {spread:.2}"));
        println!("\"{}\": {:.4},{spread}", weight.name, weight.value);
    }
    for (seed, anomaly) in runs.iter().flat_map(|run| &run.anomalies) {
        println!("// anomaly left out, seed {seed}: {anomaly}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let done = match args::parse(&argv) {
        Ok(args::Command::Help) => {
            println!("{}", args::USAGE);
            Ok(())
        }
        Ok(args::Command::Tune {
            plan,
            games,
            seed,
            threads,
            out,
        }) => tune(&plan, games, seed, threads, &out),
        Ok(args::Command::Average(files)) => average(&files),
        Err(message) => Err(format!("{message}\n\n{}", args::USAGE)),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
