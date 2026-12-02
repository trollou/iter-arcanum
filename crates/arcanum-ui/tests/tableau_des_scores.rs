//! Scénarios de la spec #74 (tableau des scores) côté UI, sans fenêtre : dossier des scores,
//! identifiant et temps de jeu de la partie, inscription à la fin.
//! Aucune règle du livret ici : chaque test cite le cas de la spec.

use std::ffi::OsString;
use std::path::PathBuf;

use arcanum_ui::choose_scores_dir;

#[test]
fn scores_dir_choice() {
    // Spec #74 C6, même forme que `saves_dir_choice` (spec 024).
    let user = PathBuf::from("donnees");
    let repo = PathBuf::from("depot");
    let manifest = OsString::from(repo.join("crates").join("arcanum-ui"));

    assert_eq!(
        choose_scores_dir(
            Some(OsString::from("ailleurs")),
            Some(manifest.clone()),
            Some(user.clone())
        ),
        Some(PathBuf::from("ailleurs"))
    );
    assert_eq!(
        choose_scores_dir(Some(OsString::new()), Some(manifest), Some(user.clone())),
        Some(repo.join("scores"))
    );
    assert_eq!(
        choose_scores_dir(None, None, Some(user.clone())),
        Some(user.join("scores"))
    );
    assert_eq!(choose_scores_dir(None, None, None), None);
}
