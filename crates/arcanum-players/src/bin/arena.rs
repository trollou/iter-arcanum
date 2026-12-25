//! Spec #299 : l'exécutable `arena` lit ses arguments, joue les séries et écrit le rapport.

use std::process::ExitCode;

use arcanum_players::arena::{self, args};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (configs, json) = match args::parse(&argv) {
        Ok(args::Command::Help) => {
            println!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(args::Command::Run { configs, json }) => (configs, json),
        Ok(args::Command::Merge { .. }) => return ExitCode::from(2),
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
