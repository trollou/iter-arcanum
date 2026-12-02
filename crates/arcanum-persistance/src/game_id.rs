//! L'identifiant de partie (spec #74) : tiré à la nouvelle partie, écrit dans ses sauvegardes ;
//! une partie ne s'inscrit qu'une fois au tableau des scores.

use serde::{Deserialize, Serialize};

/// Texte opaque : 32 chiffres hexadécimaux, ou `legacy-…` pour une sauvegarde qui n'en avait pas.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameId(pub String);

impl GameId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
