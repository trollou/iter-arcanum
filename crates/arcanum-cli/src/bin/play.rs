//! Issue #422 : l'exécutable `play`, voir `arcanum_cli::game`.

use std::io::Write;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use arcanum_cli::game::{Clock, Outcome, run};
use jiff::ZonedDateTime;

fn main() -> ExitCode {
    let args: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect();
    let args = match args {
        Ok(args) => args,
        Err(arg) => {
            eprintln!("not a valid text argument: {}", arg.display());
            return ExitCode::from(2);
        }
    };
    let clock = Clock {
        // Comme les sauvegardes du client (`arcanum_ui::saved_at`).
        saved_at: ZonedDateTime::now()
            .strftime("%Y-%m-%dT%H:%M:%S%:z")
            .to_string(),
        nanos: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos()),
    };
    let mut lines = Vec::new();
    let result = run(&args, &clock, &mut lines);
    let mut stdout = std::io::stdout().lock();
    for line in &lines {
        // Sortie coupée par le lecteur (`play … | head`) : la partie est déjà écrite.
        if writeln!(stdout, "{line}").is_err() {
            break;
        }
    }
    match result {
        Ok(Outcome::Done) => ExitCode::SUCCESS,
        Ok(Outcome::Refused) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
