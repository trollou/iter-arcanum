//! Partie préparée ouverte au lancement par `--load <nom>` (issue #348), sans fenêtre.
//! Aucune règle du livret ici.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    ClientSession, PreparedGameError, prepare_game, repository_assets_dir, take_load_argument,
};
use tempfile::TempDir;

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// Un dépôt factice avec deux parties, dont une avec un fichier des scores de démonstration.
fn repository() -> TempDir {
    let root = tempfile::tempdir().expect("dossier temporaire");
    let parties = root.path().join("scripts").join("parties");
    fs::create_dir_all(parties.join("scores")).expect("dossiers");
    fs::write(parties.join("donjon.json"), "partie").expect("partie");
    fs::write(parties.join("combat.json"), "partie").expect("partie");
    fs::write(parties.join("scores").join("donjon.json"), "démo").expect("scores");
    root
}

/// Ce que `cargo run` met dans `CARGO_MANIFEST_DIR`.
fn manifest(root: &Path) -> Option<OsString> {
    Some(root.join("crates").join("arcanum-ui").into())
}

#[test]
fn load_argument_is_taken_out_of_the_others() {
    for load in [&["--load", "donjon"][..], &["--load=donjon"][..]] {
        let given = [&["--lang", "fr"][..], load, &["--autre"][..]].concat();
        assert_eq!(
            take_load_argument(args(&given)),
            (Some("donjon".into()), args(&["--lang", "fr", "--autre"]))
        );
    }
}

#[test]
fn without_load_argument_nothing_is_asked() {
    assert_eq!(
        take_load_argument(args(&["--lang", "fr"])),
        (None, args(&["--lang", "fr"]))
    );
}

#[test]
fn load_argument_without_value_asks_for_an_empty_name() {
    // Le nom vide n'existe pas : le lancement affiche la liste des parties.
    assert_eq!(
        take_load_argument(args(&["--load"])),
        (Some(String::new()), Vec::new())
    );
}

#[test]
fn prepared_game_writes_outside_the_player_folders() {
    let root = repository();
    let game = prepare_game("donjon", manifest(root.path())).expect("partie préparée");
    assert_eq!(game.path, root.path().join("scripts/parties/donjon.json"));
    let own = root.path().join("target/parties-preparees/donjon");
    assert_eq!(game.saves_dir, own.join("saves"));
    assert_eq!(game.scores_dir, own.join("scores"));
}

#[test]
fn prepared_scores_start_afresh_at_each_launch() {
    let root = repository();
    for (name, expected) in [("donjon", Some("démo")), ("combat", None)] {
        let game = prepare_game(name, manifest(root.path())).expect("premier lancement");
        fs::create_dir_all(&game.scores_dir).expect("dossier des scores");
        let scores = game.scores_dir.join("scores.json");
        fs::write(&scores, "parties finies").expect("scores");
        prepare_game(name, manifest(root.path())).expect("second lancement");
        assert_eq!(
            fs::read_to_string(&scores).ok().as_deref(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn unknown_name_lists_the_prepared_games() {
    let root = repository();
    // Un chemin n'est pas un nom : rien ne se lit hors de `scripts/parties/`.
    for name in ["dragon", "", "scores/donjon", "../parties/donjon"] {
        let error = prepare_game(name, manifest(root.path())).expect_err("nom inconnu");
        let PreparedGameError::Unknown { known, .. } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(known, &["combat", "donjon"], "{name}");
    }
}

#[test]
fn prepared_games_need_the_repository() {
    // Le jeu livré n'a pas les parties préparées.
    assert!(matches!(
        prepare_game("donjon", None),
        Err(PreparedGameError::NotInRepository)
    ));
}

#[test]
fn prepared_game_opens_without_the_new_game_screen() {
    let root = repository_assets_dir().join("..");
    let saves = tempfile::tempdir().expect("dossier temporaire");
    let path = root.join("scripts/parties/combat-deux-ennemis.json");
    let client = ClientSession::launch(Some(saves.path().into())).open_at_launch(Some(&path));
    assert!(client.game().is_some());
    assert!(client.new_game_screen(&english()).is_none());
}

#[test]
fn failed_opening_is_told_on_the_new_game_screen() {
    let client = ClientSession::launch(None).open_at_launch(None);
    let catalog = english();
    let screen = client.new_game_screen(&catalog).expect("écran");
    assert_eq!(screen.notice, Some(catalog.text("load.failed")));
}

fn english() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("fichier de langue du dépôt")
}
