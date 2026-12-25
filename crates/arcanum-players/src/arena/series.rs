//! Issue #371 : un fichier de séries longues, et son découpage en lots de durées voisines.

use super::ArenaConfig;

/// Une ligne du fichier : une série nommée, et la durée d'une de ses parties (pour équilibrer les lots).
#[derive(Clone, Debug)]
pub struct Series {
    pub name: String,
    pub config: ArenaConfig,
    pub seconds_per_game: u64,
}

/// Lit un fichier de séries : `nom scénario sièges premier..dernier [secondes]`, `#` en commentaire.
pub fn parse(text: &str) -> Result<Vec<Series>, String> {
    todo!("{text}")
}

/// Les parties du lot `batch` (compté de 1) sur `batches`, une configuration par partie.
pub fn batch(series: &[Series], batch: usize, batches: usize) -> Vec<ArenaConfig> {
    todo!("{series:?} {batch}/{batches}")
}
