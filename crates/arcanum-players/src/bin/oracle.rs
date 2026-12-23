//! Issue #333 : l'exécutable `oracle` lit ses arguments, écrit chaque ligne dès qu'elle est connue
//! (JSON, sortie standard), puis le résumé (sortie d'erreur).

use std::io::Write;
use std::process::ExitCode;

use arcanum_players::oracle::{self, Finding, args};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let config = match args::parse(&argv) {
        Ok(args::Command::Help) => {
            println!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(args::Command::Run(config)) => config,
        Err(message) => {
            eprintln!("{message}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    let print = |finding: &Finding| match serde_json::to_string(finding) {
        // Vidée à chaque ligne : la suivre dans un tube ou un fichier. Un tube fermé n'arrête pas la
        // série, qui finit par son résumé.
        Ok(line) => {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{line}").and_then(|()| out.flush());
        }
        Err(error) => eprintln!("{error}"),
    };
    let report = oracle::run(&config, &print);
    eprintln!("{}", oracle::summary(&config, &report));
    ExitCode::SUCCESS
}
