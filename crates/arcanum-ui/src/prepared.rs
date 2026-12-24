//! Partie préparée ouverte au lancement (issue #348) : `--load <nom>` charge
//! `scripts/parties/<nom>.json` du dépôt, sans toucher aux sauvegardes ni aux scores du joueur.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use arcanum_persistance::scores::SCORES_FILE;

/// Une partie préparée, et où écrire ce que son lancement produit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedGame {
    pub path: PathBuf,
    pub saves_dir: PathBuf,
    pub scores_dir: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum PreparedGameError {
    #[error("les parties préparées ne s'ouvrent que depuis le dépôt, avec cargo run")]
    NotInRepository,
    #[error("partie préparée inconnue : « {name} ». Parties préparées :\n  {}", known.join("\n  "))]
    Unknown { name: String, known: Vec<String> },
    #[error("préparation du dossier de la partie impossible : {0}")]
    Io(#[from] io::Error),
}

const LOAD_ARGUMENT: &str = "--load";

/// Retire `--load <nom>` (ou `--load=<nom>`) des arguments du lancement : le nom demandé, vide si
/// la valeur manque, et les autres arguments.
pub fn take_load_argument(args: Vec<String>) -> (Option<String>, Vec<String>) {
    let mut name = None;
    let mut others = Vec::new();
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        if arg == LOAD_ARGUMENT {
            name = Some(rest.next().unwrap_or_default());
        } else if let Some(value) = arg.strip_prefix("--load=") {
            name = Some(value.to_owned());
        } else {
            others.push(arg);
        }
    }
    (name, others)
}

/// Cherche la partie `name` et prépare ses dossiers. Le tableau des scores repart de zéro, ou du
/// fichier de démonstration de la partie ; les sauvegardes des lancements précédents restent.
pub fn prepare_game(
    name: &str,
    cargo_manifest_dir: Option<OsString>,
) -> Result<PreparedGame, PreparedGameError> {
    // `cargo run` définit CARGO_MANIFEST_DIR = <racine>/crates/arcanum-ui.
    let root = cargo_manifest_dir
        .map(PathBuf::from)
        .and_then(|manifest| manifest.parent()?.parent().map(Path::to_path_buf))
        .ok_or(PreparedGameError::NotInRepository)?;
    let games = root.join("scripts").join("parties");
    let known = names_in(&games)?;
    if !known.iter().any(|known| known == name) {
        return Err(PreparedGameError::Unknown {
            name: name.to_owned(),
            known,
        });
    }
    let file = format!("{name}.json");
    let own = root.join("target").join("parties-preparees").join(name);
    let game = PreparedGame {
        path: games.join(&file),
        saves_dir: own.join("saves"),
        scores_dir: own.join("scores"),
    };
    reset_scores(&game.scores_dir, &games.join("scores").join(&file))?;
    Ok(game)
}

fn names_in(games: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(games)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
            && let Some(stem) = path.file_stem()
        {
            names.push(stem.to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn reset_scores(scores_dir: &Path, demo: &Path) -> io::Result<()> {
    let scores = scores_dir.join(SCORES_FILE);
    if demo.is_file() {
        fs::create_dir_all(scores_dir)?;
        fs::copy(demo, scores)?;
    } else if scores.exists() {
        fs::remove_file(scores)?;
    }
    Ok(())
}
