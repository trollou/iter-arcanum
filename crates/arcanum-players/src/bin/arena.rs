//! Spec #299 : l'exécutable `arena` lit ses arguments, joue les séries et écrit le rapport.

use std::path::PathBuf;
use std::process::ExitCode;

use arcanum_players::arena::{self, args, merge, series};

/// Issue #371 : écrit le bilan des fichiers de résultats.
fn merge_files(files: &[PathBuf], series: Option<PathBuf>, interactions: bool) -> ExitCode {
    let read = || -> Result<String, String> {
        let mut expected = series.map_or(Ok(Vec::new()), |file| series::load(&file))?;
        for one in &mut expected {
            one.config.interactions = interactions;
        }
        let mut lines = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(file)
                .map_err(|error| format!("--merge cannot read {}: {error}", file.display()))?;
            lines.extend(text.lines().map(str::to_string));
        }
        Ok(merge::merge(&lines, &expected))
    };
    match read() {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (configs, json) = match args::parse(&argv) {
        Ok(args::Command::Help) => {
            println!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(args::Command::Run { configs, json }) => (configs, json),
        Ok(args::Command::Merge {
            files,
            series,
            interactions,
            ..
        }) => return merge_files(&files, series, interactions),
        Err(message) => {
            eprintln!("{message}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    for trace in configs.iter().filter_map(|config| config.traces.as_ref()) {
        if let Err(message) = args::prepare_traces(&trace.dir) {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    }
    for file in configs.iter().filter_map(|config| config.results.as_ref()) {
        if let Err(message) = args::prepare_results(file) {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    }
    let threads = configs.first().map_or(1, |config| config.threads);
    let mut anomalies = false;
    for report in arena::run_many(&configs, threads) {
        anomalies |= !report.anomalies.is_empty();
        if json {
            match serde_json::to_string(&report) {
                Ok(line) => println!("{line}"),
                Err(error) => eprintln!("{error}"),
            }
        } else {
            println!("{}", arena::summary(&report));
        }
    }
    if anomalies {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
