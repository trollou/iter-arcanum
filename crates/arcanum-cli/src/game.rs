//! Une invocation de `play` : lire la partie, jouer les commandes, l'écrire.

use arcanum_persistance::{LoadError, SaveError};
use thiserror::Error;

/// L'heure de l'invocation, donnée par l'appelant.
#[derive(Clone, Debug)]
pub struct Clock {
    /// Date et heure locales, RFC 3339.
    pub saved_at: String,
    /// Pour l'identifiant d'une partie neuve.
    pub nanos: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Une commande n'a pas été jouée, ni celles d'après.
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PlayError {
    #[error("{0}\n\n{usage}", usage = crate::args::USAGE)]
    Arguments(String),
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("cannot read the game: {0}")]
    Load(#[from] LoadError),
    #[error("cannot write the game: {0}")]
    Save(#[from] SaveError),
    #[error("only a game with a single human player can be played here")]
    NotSolo,
}

/// Joue `args` et ajoute à `out` les lignes à afficher.
pub fn run(_args: &[String], _clock: &Clock, _out: &mut Vec<String>) -> Result<Outcome, PlayError> {
    todo!()
}
