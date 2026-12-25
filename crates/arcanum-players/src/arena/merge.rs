//! Issue #371 : le bilan de plusieurs fichiers de résultats (`--results`).

use super::series::Series;

/// Le bilan, en Markdown, des lignes de résultats : par série et par joueur, victoires, Gloire,
/// score et cités, avec l'erreur type de la moyenne. `expected` : les séries voulues, pour compter
/// les parties manquantes.
pub fn merge(lines: &[String], expected: &[Series]) -> String {
    todo!("{lines:?} {expected:?}")
}
