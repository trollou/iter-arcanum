//! Parties préparées écrites depuis une session (tutoriel, explications) : rien n'y dépend de
//! l'heure de la génération, et le fichier du dépôt doit être celui qu'on écrirait aujourd'hui
//! (issue #379).

use std::path::Path;

/// Date des parties préparées, celle de `parties_preparees.rs` (arcanum-persistance).
const SAVED_AT: &str = "2026-01-01T00:00:00+00:00";

/// Vérifie que `path` est la sauvegarde `saved`, sans ce que la session tire de l'horloge (la
/// date, l'identifiant de partie, dérivé du journal au chargement, et le temps de jeu) ;
/// l'écrit d'abord si `ARCANUM_REGENERER_DOCS` est posée. `saved` est retirée.
pub fn check_prepared(saved: &Path, path: &Path) {
    let mut game = arcanum_persistance::load(saved).expect("sauvegarde lue");
    // Consommée : la partie suivante n'en trouve qu'une. La session réécrit sa sauvegarde
    // automatique quand il le faut.
    std::fs::remove_file(saved).expect("sauvegarde retirée");
    game.summary.saved_at = SAVED_AT.to_string();
    game.game_id = None;
    game.played_seconds = 0;
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let written = arcanum_persistance::save(dir.path(), "prepared", &game).expect("réécrite");
    let expected = std::fs::read_to_string(written).expect("partie attendue");
    if std::env::var_os("ARCANUM_REGENERER_DOCS").is_some() {
        std::fs::write(path, &expected).expect("partie préparée écrite");
    }
    // Sans `assert_eq!` : deux fichiers de deux mille lignes dans le message n'aident pas.
    assert!(
        std::fs::read_to_string(path).is_ok_and(|text| text == expected),
        "{} périmée : ARCANUM_REGENERER_DOCS=1 cargo test -p arcanum-ui",
        path.display()
    );
}
