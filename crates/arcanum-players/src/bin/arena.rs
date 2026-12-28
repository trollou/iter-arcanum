//! Spec #299 : l'exécutable `arena` lit ses arguments, joue les séries et écrit le rapport.

use std::path::PathBuf;
use std::process::ExitCode;

use arcanum_players::arena::{self, args, merge, ranking, series};

/// Les lignes des fichiers de résultats de l'argument `argument`.
fn read_lines(argument: &str, files: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("{argument} cannot read {}: {error}", file.display()))?;
        lines.extend(text.lines().map(str::to_string));
    }
    Ok(lines)
}

/// Ce que `--merge` réunit, et ce qu'il ajoute au bilan.
struct Merge {
    files: Vec<PathBuf>,
    before: Vec<PathBuf>,
    series: Option<PathBuf>,
    interactions: bool,
    ranking: bool,
    check: bool,
}

/// Issue #371 : écrit le bilan des fichiers de résultats. Spec #304 : code 3 si `--check` signale une baisse.
fn merge_files(options: Merge) -> ExitCode {
    let read = || -> Result<(String, bool), String> {
        let mut expected = options
            .series
            .map_or(Ok(Vec::new()), |file| series::load(&file))?;
        for one in &mut expected {
            one.config.interactions = options.interactions;
        }
        let lines = read_lines("--merge", &options.files)?;
        let mut text = merge::merge(&lines, &expected);
        if options.ranking {
            text = format!("{text}\n\n{}", ranking::ranking(&lines));
        }
        let mut dropped = false;
        if !options.before.is_empty() {
            let reference = read_lines("--before", &options.before)?;
            text = format!("{text}\n\n{}", merge::compare(&reference, &lines));
            if options.check {
                let alerts = merge::check(&reference, &lines);
                dropped = !alerts.is_empty();
                text = if dropped {
                    format!("{text}\n\nCheck: weaker\n\n- {}", alerts.join("\n- "))
                } else {
                    format!("{text}\n\nCheck: no drop")
                };
            }
        }
        Ok((text, dropped))
    };
    match read() {
        Ok((text, dropped)) => {
            println!("{text}");
            if dropped {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            }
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
            before,
            series,
            interactions,
            ranking,
            check,
        }) => {
            return merge_files(Merge {
                files,
                before,
                series,
                interactions,
                ranking,
                check,
            });
        }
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
