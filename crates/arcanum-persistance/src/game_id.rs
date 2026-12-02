//! L'identifiant de partie (spec #74) : tiré à la nouvelle partie, écrit dans ses sauvegardes ;
//! une partie ne s'inscrit qu'une fois au tableau des scores.

use serde::{Deserialize, Serialize};

use crate::SavedEvent;

/// Texte opaque : 32 chiffres hexadécimaux, ou `legacy-…` pour une sauvegarde qui n'en avait pas.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameId(pub String);

impl GameId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Un identifiant neuf : 32 chiffres hexadécimaux tirés de l'horloge en nanosecondes, de la
    /// graine et d'un compteur que l'appelant incrémente, pour que deux parties lancées à la même
    /// heure d'horloge en aient deux (C9).
    pub fn fresh(nanos: u128, seed: u64, counter: u64) -> GameId {
        let mut bytes = Vec::with_capacity(32);
        bytes.extend_from_slice(&nanos.to_le_bytes());
        bytes.extend_from_slice(&counter.to_le_bytes());
        let high = fnv1a(&bytes);
        bytes.extend_from_slice(&seed.to_le_bytes());
        let low = fnv1a(&bytes);
        GameId(format!("{high:016x}{low:016x}"))
    }

    /// L'identifiant d'une sauvegarde qui n'en a pas (v0.1.0) : l'empreinte de son journal. Le même
    /// fichier donne toujours le même ; deux parties distinctes, même de même graine, deux.
    pub fn legacy(events: &[SavedEvent]) -> GameId {
        // Le journal se sérialise toujours (types du jeu, clés texte) ; vide sinon, sans paniquer.
        let json = serde_json::to_vec(events).unwrap_or_default();
        GameId(format!("legacy-{:016x}", fnv1a(&json)))
    }
}

/// FNV-1a 64 bits : stable d'une version de Rust à l'autre, contrairement à `DefaultHasher`.
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}
