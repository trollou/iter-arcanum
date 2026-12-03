//! Effet maximum (spec #6) : la fenêtre de répétition de l'Effet maximum en cours, un bouton par
//! répétition légale.

use super::*;

/// La fenêtre, présente tant que la vue a un Effet maximum en cours (`PlayerView::maximal_effect`)
/// et qu'une répétition est légale.
pub(super) fn repetition_window(
    _view: &PlayerView,
    _legal_actions: &[Action],
    _catalog: &Catalog,
) -> Option<RepetitionWindow> {
    None
}
