//! Spec #304 : le classement des joueurs d'après leurs duels, en points Elo (modèle de Bradley-Terry), et
//! son Markdown.

use super::merge;

/// Un joueur classé.
#[derive(Clone, Debug, PartialEq)]
pub struct Rank {
    pub player: String,
    pub elo: f64,
    /// L'erreur type ; `None` pour Normal, qui fixe l'échelle.
    pub error: Option<f64>,
}

/// Les duels de deux joueurs, une victoire partagée comptant pour moitié.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub players: [String; 2],
    pub games: f64,
    /// Les victoires du premier.
    pub wins: f64,
    /// La part de victoires du premier que prédisent les points.
    pub predicted: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranking {
    /// Du plus fort au plus faible.
    pub ranks: Vec<Rank>,
    /// Les paires de joueurs classés.
    pub pairs: Vec<Pair>,
    /// Les joueurs que rien ne relie à Normal.
    pub unranked: Vec<String>,
}

impl Pair {
    /// Vrai si le résultat s'écarte de plus de deux erreurs types de ce que prédisent les points.
    pub fn surprising(&self) -> bool {
        todo!()
    }
}

/// Le classement des duels des lignes de résultats (`--results`).
pub fn ranking(_lines: &[String]) -> Ranking {
    let _ = merge::merge;
    todo!()
}

impl std::fmt::Display for Ranking {
    fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}
