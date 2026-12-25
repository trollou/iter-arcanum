//! Parties préparées écrites depuis une session (tutoriel, explications) : rien n'y dépend de
//! l'heure de la génération, pour que deux régénérations donnent le même fichier (issue #379).

use std::path::Path;

/// Date des parties préparées, celle de `parties_preparees.rs` (arcanum-persistance).
const SAVED_AT: &str = "2026-01-01T00:00:00+00:00";

/// Range la sauvegarde `saved` sous `path`, sans ce que la session tire de l'horloge : la date,
/// l'identifiant de partie (dérivé du journal au chargement) et le temps de jeu.
pub fn write_prepared(saved: &Path, path: &Path) {
    let mut game = arcanum_persistance::load(saved).expect("sauvegarde lue");
    game.summary.saved_at = SAVED_AT.to_string();
    game.game_id = None;
    game.played_seconds = 0;
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let written = arcanum_persistance::save(dir.path(), "prepared", &game).expect("réécrite");
    std::fs::copy(written, path).expect("partie préparée écrite");
}

/// Le fichier `path` ne porte rien de l'heure de sa génération.
pub fn assert_stable(path: &Path) {
    let game = arcanum_persistance::load(path).expect("partie préparée lue");
    let name = path.display();
    assert_eq!(game.summary.saved_at, SAVED_AT, "{name}");
    assert_eq!(game.game_id, None, "{name}");
    assert_eq!(game.played_seconds, 0, "{name}");
}
