//! Partie préparée ouverte au lancement (issue #348) : `--load <nom>` charge
//! `scripts/parties/<nom>.json` du dépôt, sans toucher aux sauvegardes ni aux scores du joueur.

use std::ffi::OsString;
use std::path::PathBuf;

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
    Io(#[from] std::io::Error),
}

/// Retire `--load <nom>` (ou `--load=<nom>`) des arguments du lancement : le nom demandé, vide si
/// la valeur manque, et les autres arguments.
pub fn take_load_argument(args: Vec<String>) -> (Option<String>, Vec<String>) {
    todo!("{args:?}")
}

/// Cherche la partie `name` et prépare ses dossiers.
pub fn prepare_game(
    name: &str,
    cargo_manifest_dir: Option<OsString>,
) -> Result<PreparedGame, PreparedGameError> {
    todo!("{name} {cargo_manifest_dir:?}")
}
