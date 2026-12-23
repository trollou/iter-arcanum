//! Aides des tests à plusieurs de l'écran (conquêtes, coopérations) : catalogue, écran de nouvelle
//! partie, fiches de scénario et partie rejouée d'un journal posé (issue #268).

use arcanum_core::{Event, EventLog, GameRunner, Player, RngPositions, ScenarioId};
use arcanum_i18n::{Catalog, Language};
use arcanum_ui::{
    ClientSession, Command, GameSession, NewGameScreen, ScoreRow, ScoreWindow, human_player,
    repository_assets_dir, sheet_keys_of_scenario,
};

pub fn catalog(language: &str) -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language(language.into()),
    )
    .expect("catalogue du dépôt")
}

pub fn french() -> Catalog {
    catalog("fr")
}

/// L'écran de lancement, tutoriel décoché (spec #156 : coché, il impose un joueur).
pub fn launch() -> ClientSession {
    let mut client = ClientSession::launch(None).with_seed_source(|| 7);
    client.command(Command::ToggleTutorial);
    client
}

pub fn form_screen(client: &ClientSession, catalog: &Catalog) -> NewGameScreen {
    client
        .new_game_screen(catalog)
        .expect("écran de nouvelle partie")
}

/// Spec 078 : chaque rubrique de la fiche de chaque scénario de `scenarios` existe dans les deux
/// langues (9 rubriques, aucune vide).
pub fn assert_sheets_complete(scenarios: &[ScenarioId]) {
    for &scenario in scenarios {
        let keys = sheet_keys_of_scenario(scenario);
        assert_eq!(keys.len(), 9, "{scenario:?}");
        for language in ["fr", "en"] {
            let catalog = catalog(language);
            for key in &keys {
                let text = catalog.text(key);
                assert!(!text.contains('⟦'), "{language} : {key}");
                assert!(!text.trim().is_empty(), "{language} : {key}");
                assert!(
                    text.lines().all(|line| !line.trim().is_empty()),
                    "{language} : {key}"
                );
            }
        }
    }
}

/// Une partie de `players` joueurs rejouée d'événements posés.
pub fn session_of_log(events: Vec<Event>, players: usize) -> GameSession {
    let mut log = EventLog::default();
    for event in events {
        log.push(0, event);
    }
    let (seats, humans): (Vec<_>, Vec<_>) = (0..players)
        .map(|_| {
            let (player, human) = human_player();
            (Box::new(player) as Box<dyn Player>, human)
        })
        .unzip();
    let runner = GameRunner::resume(log, RngPositions::new(), seats).expect("journal valide");
    GameSession::with_runner_players(runner, humans)
}

/// Spec #307 : la partie finie `session` s'inscrit ; sa fenêtre de fin, et sa ligne dépliée du
/// tableau des scores.
pub fn end_window_and_score_row(
    mut session: GameSession,
    catalog: &Catalog,
) -> (ScoreWindow, ScoreRow) {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    session.run_frame();
    let end = session
        .screen(catalog)
        .score_window
        .expect("fenêtre de fin");
    let mut client = ClientSession::launch(None)
        .with_scores_dir(Some(dir.path().to_path_buf()))
        .with_game(session);
    client.run_frame();
    client.command(Command::OpenScores);
    client.command(Command::ToggleScoreDetail(0));
    let mut rows = client.scores_window(catalog).expect("tableau ouvert").rows;
    (end, rows.remove(0))
}
