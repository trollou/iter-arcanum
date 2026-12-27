//! Issue #422 : l'exécutable `play`, voir `arcanum_cli::game`.

use std::io::Write;
use std::process::ExitCode;

use arcanum_cli::game::{Clock, Outcome, run};
use jiff::ZonedDateTime;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let clock = Clock {
        saved_at: String::new(),
        nanos: 0,
    };
    let mut lines = Vec::new();
    let result = run(&args, &clock, &mut lines);
    let _ = (std::io::stdout().flush(), ZonedDateTime::now());
    match result {
        Ok(Outcome::Done) => ExitCode::SUCCESS,
        Ok(Outcome::Refused) => ExitCode::from(1),
        Err(_) => ExitCode::from(2),
    }
}
