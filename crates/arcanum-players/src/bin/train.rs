//! Spec #426 : l'exécutable `train` joue les parties dont le juge apprend, ou l'entraîne sur plusieurs lots.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use arcanum_players::output;
use arcanum_players::training::{self, Sums, TrainingPlan, args};

fn play(plan: &Path, seed: u64, threads: usize, out: &Path) -> Result<(), String> {
    let plan =
        TrainingPlan::load(plan).map_err(|error| format!("--plan {}: {error}", plan.display()))?;
    output::check_writable(out)?;
    let start = Instant::now();
    let mut saved = Ok(());
    training::train(&plan, seed, threads, |sums| {
        println!(
            "{} games, {} turns, {} anomalies, {:.0} s",
            sums.games,
            sums.turns,
            sums.anomalies.len(),
            start.elapsed().as_secs_f64()
        );
        saved = ron::to_string(sums)
            .map_err(|error| error.to_string())
            .and_then(|text| output::save(out, &text));
    });
    saved
}

/// Le juge appris, à copier dans `content/ai/juge-*.ron`, et ce qu'il explique.
fn merge(files: &[PathBuf]) -> Result<(), String> {
    let mut all: Option<Sums> = None;
    for file in files {
        let refused = |error: String| format!("--merge {}: {error}", file.display());
        let text = std::fs::read_to_string(file).map_err(|error| refused(error.to_string()))?;
        let sums: Sums = ron::from_str(&text).map_err(|error| refused(error.to_string()))?;
        match &mut all {
            None => all = Some(sums),
            Some(all) => all
                .merge(&sums)
                .map_err(|error| refused(error.to_string()))?,
        }
    }
    let sums = all.ok_or("--merge: no run")?;
    let trained = sums.train().map_err(|error| format!("--merge: {error}"))?;
    println!(
        "// {:?}: {} games, {} turns, ridge {}",
        sums.scenario, sums.games, sums.turns, trained.ridge
    );
    let shares: Vec<String> = trained
        .explained
        .iter()
        .map(|(round, share)| format!("round {round}: {:.0} %", 100.0 * share))
        .collect();
    println!(
        "// Explained share of the outcome, on games not seen: {}",
        shares.join(", ")
    );
    for (seed, anomaly) in &sums.anomalies {
        println!("// anomaly left out, seed {seed}: {anomaly}");
    }
    print!("{}", trained.judge.to_ron());
    Ok(())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let done = match args::parse(&argv) {
        Ok(args::Command::Help) => {
            println!("{}", args::USAGE);
            Ok(())
        }
        Ok(args::Command::Play {
            plan,
            seed,
            threads,
            out,
        }) => play(&plan, seed, threads, &out),
        Ok(args::Command::Merge(files)) => merge(&files),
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
