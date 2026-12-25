//! Parties préparées écrites depuis une session (tutoriel, explications) : rien n'y dépend de
//! l'heure de la génération, pour que deux régénérations donnent le même fichier (issue #379).

use std::path::Path;

/// Date des parties préparées, celle de `parties_preparees.rs` (arcanum-persistance).
const SAVED_AT: &str = "2026-01-01T00:00:00+00:00";

/// Range la sauvegarde `saved` sous `path`, sans ce que la session tire de l'horloge : la date,
/// l'identifiant de partie (dérivé du journal au chargement) et le temps de jeu.
pub fn write_prepared(saved: &Path, path: &Path) {
    std::fs::copy(saved, path).expect("partie préparée écrite");
}

/// Le fichier `path` ne porte rien de l'heure de sa génération.
pub fn assert_stable(path: &Path) {
    let game = arcanum_persistance::load(path).expect("partie préparée lue");
    let name = path.display();
    assert_eq!(game.summary.saved_at, SAVED_AT, "{name}");
    assert_eq!(game.game_id, None, "{name}");
    assert_eq!(game.played_seconds, 0, "{name}");
}
