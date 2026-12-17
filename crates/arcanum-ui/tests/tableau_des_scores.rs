//! Scénarios de la spec #74 (tableau des scores) côté UI, sans fenêtre : dossier des scores,
//! identifiant et temps de jeu de la partie, inscription à la fin.
//! Aucune règle du livret ici : chaque test cite le cas de la spec.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use arcanum_core::{
    Action, BasicAction, ConquestScore, Event, FinalScore, GameConfig, Hero, Scenario, ScenarioId,
};
use arcanum_i18n::{Catalog, Language};
use arcanum_persistance::scores::{self, Outcome, SCORES_FILE, ScoreRecord, ScoreRecordPlayer};
use arcanum_persistance::{GameId, load};
use arcanum_ui::{
    ClientSession, Command, GameSession, MenuItem, ScoreColumn, ScoreHeader, ScoresWindow,
    Shortcut, choose_scores_dir, repository_assets_dir, saved_at,
};
use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use log::Level;

mod support;
use support::logs::logged;
use support::{play, session_of};

// L'arène des tests d'arcanum-core, partagée plutôt que recopiée.
#[path = "../../arcanum-core/tests/arene/mod.rs"]
mod arene;
use arene::*;

use BasicAction::*;

fn fixed_clock() -> ZonedDateTime {
    date(2026, 12, 1)
        .at(21, 14, 5, 0)
        .to_zoned_datetime(TimeZone::system())
        .expect("date valide")
}

/// Bac à sable au tour 1, figurine au village, une main de Marches.
fn sandbox_events() -> Vec<Event> {
    Sandbox {
        figure: Some(VILLAGE),
        hand: vec![
            card(March, 1),
            card(March, 2),
            card(Stamina, 1),
            card(Rage, 1),
            card(Promise, 1),
        ],
        ..Sandbox::default()
    }
    .events()
}

fn sandbox_config(seed: u64) -> GameConfig {
    GameConfig {
        seed,
        scenario: Scenario::sandbox(),
        heroes: vec![Hero::Tovak],
        dummy_hero: Default::default(),
        player_names: Vec::new(),
        seats: Vec::new(),
    }
}

const MINUTE: Duration = Duration::from_secs(60);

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

#[test]
fn new_games_get_distinct_ids() {
    // Spec #74 C9 : la graine ne suffit pas, le joueur peut la saisir et rejouer la même.
    let first = GameSession::new(sandbox_config(7));
    let second = GameSession::new(sandbox_config(7));
    assert_eq!(first.game_id().as_str().len(), 32, "{:?}", first.game_id());
    assert!(
        first
            .game_id()
            .as_str()
            .chars()
            .all(|digit| digit.is_ascii_hexdigit()),
        "{:?}",
        first.game_id()
    );
    assert_ne!(first.game_id(), second.game_id());
}

#[test]
fn play_time_counts_focused_window_only() {
    // Spec #74 C10 (Q2) : une fenêtre réduite ou en arrière-plan ne compte pas.
    let mut session = session_of(sandbox_events());
    session.advance_play_time(Duration::from_secs(90), true);
    session.advance_play_time(MINUTE, false);
    assert_eq!(session.played_seconds(), 90);
}

#[test]
fn play_time_stops_at_game_end() {
    // Spec #74 C11
    let mut events = sandbox_events();
    events.push(Event::GameEnded {
        reason: arcanum_core::GameEndReason::LastRound,
    });
    let mut session = session_of(events);
    assert!(session.is_finished());
    session.advance_play_time(MINUTE, true);
    assert_eq!(session.played_seconds(), 0);
}

#[test]
fn undo_keeps_play_time() {
    // Spec #74 C12
    let mut session = session_of(sandbox_events());
    play(&mut session, &basic(card(March, 1)));
    session.advance_play_time(Duration::from_secs(50), true);
    session.command(Command::Undo);
    session.run_frame();
    assert_eq!(
        session.runner().log().len(),
        session_of(sandbox_events()).runner().log().len()
    );
    assert_eq!(session.played_seconds(), 50);
}

#[test]
fn session_save_keeps_game_id_and_play_time() {
    // Spec #74 C7, côté session : la sauvegarde porte l'identifiant et le temps, le chargement
    // les reprend.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = session_of(sandbox_events())
        .with_saves_dir(Some(dir.path().to_path_buf()))
        .with_clock(fixed_clock);
    session.advance_play_time(Duration::from_secs(125), true);
    let name = session.save_copy().expect("sauvegarde écrite");
    let path = dir.path().join(format!("{name}.json"));
    let saved = load(&path).expect("sauvegarde lue");
    assert_eq!(&saved.game_id(), session.game_id());
    assert_eq!(saved.played_seconds, 125);

    let reloaded = GameSession::from_save(&path).expect("partie chargée");
    assert_eq!(reloaded.game_id(), session.game_id());
    assert_eq!(reloaded.played_seconds(), 125);
}

#[test]
fn client_passes_play_time_to_game() {
    // Spec #74 : l'application donne à chaque image le temps écoulé et l'état de la fenêtre.
    let mut client = ClientSession::launch(None).with_game(session_of(sandbox_events()));
    client.advance_play_time(Duration::from_secs(90), true);
    client.advance_play_time(MINUTE, false);
    assert_eq!(client.game().expect("partie").played_seconds(), 90);
}

// --- Inscription ---

fn french() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("fr".into()),
    )
    .expect("fr.json du dépôt")
}

/// Une partie préparée du dépôt (`scripts/parties/`, `docs/verification-manuelle.md`).
fn prepared(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/parties")
        .join(format!("{name}.json"))
}

/// La partie préparée `name`, avec un dossier des scores et des sauvegardes, horloge fixée.
fn loaded(name: &str, dir: &Path) -> GameSession {
    let mut session = GameSession::from_save(&prepared(name))
        .expect("partie préparée")
        .with_saves_dir(Some(dir.join("saves")))
        .with_scores_dir(Some(dir.join("scores")))
        .with_clock(fixed_clock);
    session.run_frame();
    session
}

fn recorded(dir: &Path) -> Vec<ScoreRecord> {
    scores::load(&dir.join("scores").join(SCORES_FILE))
        .expect("fichier des scores")
        .games
}

fn end_turn(session: &mut GameSession) {
    let action = session
        .legal_actions()
        .into_iter()
        .find(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    play(session, &action);
}

#[test]
fn finished_game_is_recorded() {
    // Spec #74 C13 : Conquête en solitaire au dernier tour, fantôme Goldyx ; finir le tour finit
    // la partie, qui s'inscrit avec le temps de jeu donné et la date de l'horloge.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = loaded("conquete-echouee", dir.path());
    assert!(recorded(dir.path()).is_empty(), "pas encore finie");
    session.advance_play_time(Duration::from_secs(300), true);
    end_turn(&mut session);
    let view = session.view();
    let score = view.final_score.expect("décompte final");

    assert_eq!(
        recorded(dir.path()),
        vec![ScoreRecord {
            game_id: session.game_id().clone(),
            ended_at: saved_at(&fixed_clock()),
            scenario: ScenarioId::SoloConquest,
            played_seconds: 300,
            dummy_hero: Some(Hero::Goldyx),
            outcome: Some(Outcome::Failed),
            players: vec![ScoreRecordPlayer {
                name: String::new(),
                hero: Hero::Arythea,
                rank: 1,
                total: score.total(),
                score,
            }],
        }]
    );
}

#[test]
fn accomplished_conquest_is_recorded_as_accomplished() {
    // Spec #74 C13 : la mission accomplie, d'après `ConquestScore::all_conquered` ; une partie
    // chargée déjà finie s'inscrit par le même chemin.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    loaded("conquete-accomplie", dir.path());
    let games = recorded(dir.path());
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].outcome, Some(Outcome::Accomplished));
}

#[test]
fn first_reconnaissance_has_no_outcome() {
    // Spec #74 C14
    let dir = tempfile::tempdir().expect("dossier temporaire");
    loaded("fin-de-partie", dir.path());
    let games = recorded(dir.path());
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].scenario, ScenarioId::FirstReconnaissance);
    assert_eq!(games[0].outcome, None);
}

#[test]
fn reloaded_game_is_not_recorded_twice() {
    // Spec #74 C15
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut session = loaded("conquete-echouee", dir.path());
    let before_end = session.save_copy().expect("sauvegarde d'avant la fin");
    end_turn(&mut session);
    assert_eq!(recorded(dir.path()).len(), 1);

    // Partie finie, sauvegardée, rechargée : rien ne s'ajoute.
    let after_end = session.save_copy().expect("sauvegarde d'après la fin");
    let path = dir.path().join("saves").join(format!("{after_end}.json"));
    let mut reloaded = GameSession::from_save(&path)
        .expect("partie chargée")
        .with_scores_dir(Some(dir.path().join("scores")));
    reloaded.run_frame();
    assert_eq!(recorded(dir.path()).len(), 1);

    // Sauvegarde d'avant la fin, rechargée par « Charger… » (même liste que la fenêtre) et finie
    // de nouveau : rien non plus.
    session.command(Command::OpenLoad);
    let entries = arcanum_persistance::list(&dir.path().join("saves"));
    let index = entries
        .iter()
        .position(|entry| entry.path.file_stem().and_then(|s| s.to_str()) == Some(&before_end))
        .expect("sauvegarde d'avant la fin listée");
    session.command(Command::Load(index));
    session.run_frame();
    assert!(!session.is_finished(), "rechargée avant la fin");
    end_turn(&mut session);
    assert!(session.is_finished());
    assert_eq!(recorded(dir.path()).len(), 1);
}

#[test]
fn sandbox_is_not_recorded() {
    // Spec #74 C16 (Q1) : le bac à sable n'a pas de décompte.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut events = sandbox_events();
    events.push(Event::GameEnded {
        reason: arcanum_core::GameEndReason::LastRound,
    });
    let mut session = session_of(events).with_scores_dir(Some(dir.path().join("scores")));
    session.run_frame();
    assert!(session.is_finished());
    assert!(!dir.path().join("scores").exists());
}

#[test]
fn score_write_failure_shows_notice() {
    // Spec #74 C17 : un fichier à la place du dossier des scores.
    logged(Level::Error); // installe la capture avant l'écriture
    let dir = tempfile::tempdir().expect("dossier temporaire");
    fs::write(dir.path().join("scores"), "un fichier").expect("fichier");
    let session = loaded("fin-de-partie", dir.path());
    assert!(session.is_finished());
    assert_eq!(
        session.menu_bar(&french()).notice.as_deref(),
        Some("Score non enregistré (voir les logs).")
    );
    assert!(
        logged(Level::Error)
            .iter()
            .any(|line| line.contains("scores")),
        "{:?}",
        logged(Level::Error)
    );
}

#[test]
fn client_gives_scores_dir_to_game() {
    // Spec #74 : le dossier des scores choisi au lancement suit la partie.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = GameSession::from_save(&prepared("fin-de-partie")).expect("partie préparée");
    let mut client = ClientSession::launch(None)
        .with_scores_dir(Some(dir.path().join("scores")))
        .with_game(game);
    client.run_frame();
    assert_eq!(recorded(dir.path()).len(), 1);
}

// --- La fenêtre ---

fn english() -> Catalog {
    Catalog::load(
        &repository_assets_dir().join("i18n"),
        &Language("en".into()),
    )
    .expect("en.json du dépôt")
}

fn final_score(fame: u32, conquest: Option<ConquestScore>) -> FinalScore {
    FinalScore {
        fame,
        crystals: 4,
        wounds: 2,
        advanced_actions: 1,
        spells: 1,
        unit_levels: 3,
        artifacts: 0,
        shields: 1,
        adventure_shields: 0,
        conquest,
        cities: None,
    }
}

fn conquest(all_conquered: bool) -> ConquestScore {
    ConquestScore {
        conquered: if all_conquered { 2 } else { 1 },
        cities: 2,
        unplayed_rounds: 1,
        dummy_deck: 3,
        round_announced: false,
        all_conquered,
        everyone_leader: None,
    }
}

/// Trois parties : dates, scénarios, héros, fantômes et résultats différents. Le tri par texte
/// et le tri par valeur diffèrent pour le Score (« 95 » après « 187 ») et la Durée (« 10 h 05 »
/// avant « 12 min »).
fn three_games() -> Vec<ScoreRecord> {
    let record = |id: &str, ended_at: &str, scenario, seconds, dummy, outcome, hero, total| {
        let conquest = match outcome {
            Some(Outcome::Accomplished) => Some(conquest(true)),
            Some(Outcome::Failed) => Some(conquest(false)),
            None => None,
        };
        ScoreRecord {
            game_id: GameId(id.to_owned()),
            ended_at: ended_at.to_owned(),
            scenario,
            played_seconds: seconds,
            dummy_hero: dummy,
            outcome,
            players: vec![ScoreRecordPlayer {
                name: String::new(),
                hero,
                rank: 1,
                total,
                score: final_score(120, conquest),
            }],
        }
    };
    vec![
        record(
            "a",
            "2026-11-30T20:00:00+01:00",
            ScenarioId::SoloConquest,
            9420,
            Some(Hero::Goldyx),
            Some(Outcome::Accomplished),
            Hero::Tovak,
            187,
        ),
        record(
            "b",
            "2026-12-01T10:05:00+01:00",
            ScenarioId::FirstReconnaissance,
            720,
            None,
            None,
            Hero::Arythea,
            95,
        ),
        record(
            "c",
            "2025-06-10T18:00:00+02:00",
            ScenarioId::SoloConquest,
            36300,
            Some(Hero::Norowas),
            Some(Outcome::Failed),
            Hero::Goldyx,
            150,
        ),
    ]
}

/// Le lancement, avec un dossier des scores garni de `games`, horloge fixée au 2026-12-01.
fn client_with(dir: &Path, games: &[ScoreRecord]) -> ClientSession {
    let path = dir.join("scores").join(SCORES_FILE);
    for game in games {
        scores::append(&path, game).expect("partie inscrite");
    }
    ClientSession::launch(None)
        .with_scores_dir(Some(dir.join("scores")))
        .with_clock(fixed_clock)
}

fn opened(client: &mut ClientSession, catalog: &Catalog) -> ScoresWindow {
    if client.scores_window(catalog).is_none() {
        client.command(Command::OpenScores);
    }
    client
        .scores_window(catalog)
        .expect("tableau des scores ouvert")
}

fn column(window: &ScoresWindow, column: ScoreColumn) -> Vec<String> {
    let index = ScoreColumn::ALL
        .iter()
        .position(|c| *c == column)
        .expect("colonne");
    window
        .rows
        .iter()
        .map(|row| row.cells[index].clone())
        .collect()
}

fn header(window: &ScoresWindow, column: ScoreColumn) -> &ScoreHeader {
    window
        .columns
        .iter()
        .find(|header| header.column == column)
        .expect("en-tête")
}

#[test]
fn scores_window_lists_games_newest_first() {
    // Spec #74 C19 : une ligne par joueur humain, colonnes dans l'ordre, date décroissante.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    let window = opened(&mut client, &catalog);
    assert_eq!(window.title, "Tableau des scores");
    let headers: Vec<&str> = window.columns.iter().map(|h| h.label.as_str()).collect();
    assert_eq!(
        headers,
        [
            "Date ⏷",
            "Scénario",
            "Héros",
            "Joueur fantôme",
            "Résultat",
            "Score",
            "Durée"
        ]
    );
    let columns: Vec<ScoreColumn> = window.columns.iter().map(|h| h.column).collect();
    assert_eq!(columns, ScoreColumn::ALL);
    assert_eq!(column(&window, ScoreColumn::Score), ["95", "187", "150"]);
    assert_eq!(window.message, None);
}

#[test]
fn score_cells_text() {
    // Spec #74 C20 ; L3 : la ligne ne garde que des identifiants, retraduits dans la langue
    // affichée.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    let window = opened(&mut client, &catalog);
    let conquest = catalog.text(ScenarioId::SoloConquest.label_key());
    let reconnaissance = catalog.text(ScenarioId::FirstReconnaissance.label_key());
    assert_eq!(
        window.rows[0].cells,
        [
            "2026-12-01 10:05",
            reconnaissance.as_str(),
            "Arythea",
            "—",
            "Terminée",
            "95",
            "12 min"
        ]
    );
    assert_eq!(
        window.rows[1].cells,
        [
            "2026-11-30 20:00",
            conquest.as_str(),
            "Tovak",
            "Goldyx",
            "Mission accomplie",
            "187",
            "2 h 37"
        ]
    );
    assert_eq!(column(&window, ScoreColumn::Result)[2], "Mission échouée");
    assert_eq!(column(&window, ScoreColumn::Duration)[2], "10 h 05");

    let english = client.scores_window(&english()).expect("ouvert");
    assert_eq!(
        column(&english, ScoreColumn::Result),
        ["Finished", "Mission accomplished", "Mission failed"]
    );
    assert_eq!(english.columns[6].label, "Time played");
}

#[test]
fn score_tooltip_repeats_final_score() {
    // Spec #74 C21 : mêmes lignes que la fenêtre de fin de la partie.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = GameSession::from_save(&prepared("conquete-accomplie")).expect("partie préparée");
    let mut client = ClientSession::launch(None)
        .with_scores_dir(Some(dir.path().join("scores")))
        .with_clock(fixed_clock)
        .with_game(game);
    client.run_frame();
    let end = client
        .game_screen(&catalog)
        .and_then(|screen| screen.score_window)
        .expect("fenêtre de fin");
    let window = opened(&mut client, &catalog);
    assert_eq!(window.rows.len(), 1);
    assert_eq!(window.rows[0].tooltip, end.lines);
}

#[test]
fn sorting_by_each_column() {
    // Spec #74 C22 : croissant au premier clic, décroissant au second ; Score, Durée et Date par
    // valeur, les autres par texte.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    let sort = |client: &mut ClientSession, column: ScoreColumn| {
        let command = header(&opened(client, &catalog), column).sort;
        assert_eq!(command, Command::SortScores(column));
        client.command(command);
        opened(client, &catalog)
    };

    let window = sort(&mut client, ScoreColumn::Score);
    assert_eq!(column(&window, ScoreColumn::Score), ["95", "150", "187"]);
    assert_eq!(header(&window, ScoreColumn::Score).label, "Score ⏶");
    assert_eq!(header(&window, ScoreColumn::Date).label, "Date");
    let window = sort(&mut client, ScoreColumn::Score);
    assert_eq!(column(&window, ScoreColumn::Score), ["187", "150", "95"]);
    assert_eq!(header(&window, ScoreColumn::Score).label, "Score ⏷");

    let window = sort(&mut client, ScoreColumn::Duration);
    assert_eq!(
        column(&window, ScoreColumn::Duration),
        ["12 min", "2 h 37", "10 h 05"]
    );
    let window = sort(&mut client, ScoreColumn::Date);
    assert_eq!(column(&window, ScoreColumn::Score), ["150", "187", "95"]);
    let window = sort(&mut client, ScoreColumn::Hero);
    assert_eq!(
        column(&window, ScoreColumn::Hero),
        ["Arythea", "Goldyx", "Tovak"]
    );
    let window = sort(&mut client, ScoreColumn::Result);
    assert_eq!(
        column(&window, ScoreColumn::Result),
        ["Mission accomplie", "Mission échouée", "Terminée"]
    );
}

#[test]
fn filters_combine() {
    // Spec #74 C23 (Q3) : listes de valeurs présentes, ou de périodes et de seuils ; les filtres
    // se cumulent.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    let window = opened(&mut client, &catalog);
    let conquest = catalog.text(ScenarioId::SoloConquest.label_key());
    let reconnaissance = catalog.text(ScenarioId::FirstReconnaissance.label_key());
    // Valeurs présentes dans l'ordre des identifiants (`ScenarioId::ALL`, `Hero::ALL`), sans
    // fantôme et « Terminée » en dernier : le même ordre dans toutes les langues.
    let expected_scenarios = vec![reconnaissance.clone(), conquest.clone()];
    let options = |column| header(&window, column).filter_options.clone();
    assert_eq!(
        options(ScoreColumn::Scenario),
        [vec!["Tous".to_owned()], expected_scenarios.clone()].concat()
    );
    assert_eq!(
        options(ScoreColumn::Hero),
        ["Tous", "Arythea", "Goldyx", "Tovak"]
    );
    assert_eq!(
        options(ScoreColumn::Dummy),
        ["Tous", "Goldyx", "Norowas", "—"]
    );
    assert_eq!(
        options(ScoreColumn::Result),
        ["Tous", "Mission accomplie", "Mission échouée", "Terminée"]
    );
    assert_eq!(
        options(ScoreColumn::Date),
        [
            "Toutes",
            "7 derniers jours",
            "30 derniers jours",
            "Cette année"
        ]
    );
    assert_eq!(
        options(ScoreColumn::Score),
        ["Tous", "100 et plus", "150 et plus", "200 et plus"]
    );
    assert_eq!(
        options(ScoreColumn::Duration),
        ["Tous", "1 h et plus", "2 h et plus", "3 h et plus"]
    );
    assert!(window.columns.iter().all(|h| h.filter_selected == 0));

    // Conquête en solitaire : A et C.
    let scenario_option = 1 + expected_scenarios
        .iter()
        .position(|name| *name == conquest)
        .expect("conquête");
    client.command(header(&window, ScoreColumn::Scenario).filter_command(scenario_option));
    let window = opened(&mut client, &catalog);
    assert_eq!(column(&window, ScoreColumn::Score), ["187", "150"]);
    assert_eq!(
        header(&window, ScoreColumn::Scenario).filter_selected,
        scenario_option
    );
    // Et 30 derniers jours : A seule.
    client.command(Command::FilterScores(ScoreColumn::Date, Some(1)));
    let window = opened(&mut client, &catalog);
    assert_eq!(column(&window, ScoreColumn::Score), ["187"]);
    // Cette année et 1 h et plus, scénario remis à « Tous » : A seule (B dure 12 min).
    client.command(Command::FilterScores(ScoreColumn::Scenario, None));
    client.command(Command::FilterScores(ScoreColumn::Date, Some(2)));
    client.command(Command::FilterScores(ScoreColumn::Duration, Some(0)));
    assert_eq!(
        column(&opened(&mut client, &catalog), ScoreColumn::Score),
        ["187"]
    );
    // Toutes les dates, 3 h et plus : C ; sans fantôme (« — ») : aucune.
    client.command(Command::FilterScores(ScoreColumn::Date, None));
    client.command(Command::FilterScores(ScoreColumn::Duration, Some(2)));
    assert_eq!(
        column(&opened(&mut client, &catalog), ScoreColumn::Score),
        ["150"]
    );
    client.command(Command::FilterScores(ScoreColumn::Duration, None));
    client.command(Command::FilterScores(ScoreColumn::Dummy, Some(2)));
    assert_eq!(
        column(&opened(&mut client, &catalog), ScoreColumn::Score),
        ["95"]
    );
    // 7 derniers jours : A et B.
    client.command(Command::FilterScores(ScoreColumn::Dummy, None));
    client.command(Command::FilterScores(ScoreColumn::Date, Some(0)));
    assert_eq!(
        column(&opened(&mut client, &catalog), ScoreColumn::Score),
        ["95", "187"]
    );
}

#[test]
fn empty_scores_window_shows_message() {
    // Spec #74 C24
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &[]);
    let window = opened(&mut client, &catalog);
    assert!(window.rows.is_empty());
    assert_eq!(
        window.message.as_deref(),
        Some("Aucune partie terminée pour l'instant.")
    );

    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    client.command(Command::OpenScores);
    client.command(Command::FilterScores(ScoreColumn::Score, Some(2)));
    let window = opened(&mut client, &catalog);
    assert!(window.rows.is_empty());
    assert_eq!(
        window.message.as_deref(),
        Some("Aucune partie ne correspond aux filtres.")
    );
}

#[test]
fn unreadable_scores_file_shows_message() {
    // Spec #74 L2 : le fichier n'est pas réécrit (C5).
    logged(Level::Error);
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join("scores").join(SCORES_FILE);
    fs::create_dir_all(dir.path().join("scores")).expect("dossier");
    fs::write(&path, "pas du JSON").expect("fichier");
    let mut client = client_with(dir.path(), &[]);
    let window = opened(&mut client, &catalog);
    assert!(window.rows.is_empty());
    assert_eq!(
        window.message.as_deref(),
        Some("Tableau des scores illisible.")
    );
    assert_eq!(fs::read_to_string(&path).expect("fichier"), "pas du JSON");
    assert!(
        logged(Level::Error)
            .iter()
            .any(|line| line.contains("scores")),
        "{:?}",
        logged(Level::Error)
    );
}

#[test]
fn open_scores_window_shows_new_game() {
    // Spec #74 L1 : la fenêtre ouverte se relit quand la partie en cours s'inscrit.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let game = GameSession::from_save(&prepared("conquete-echouee")).expect("partie préparée");
    let mut client = ClientSession::launch(None)
        .with_scores_dir(Some(dir.path().join("scores")))
        .with_clock(fixed_clock)
        .with_game(game);
    client.run_frame();
    assert!(opened(&mut client, &catalog).rows.is_empty());
    let index = client
        .game()
        .expect("partie")
        .legal_actions()
        .iter()
        .position(|action| matches!(action, Action::EndTurn { .. }))
        .expect("finir le tour");
    client.command(Command::Play(index));
    client.run_frame();
    assert!(client.game().expect("partie").is_finished());
    assert_eq!(opened(&mut client, &catalog).rows.len(), 1);
}

// --- L'accès ---

#[test]
fn scores_window_is_reachable() {
    // Spec #74 C18 : le Menu, l'écran de lancement et la fenêtre de fin.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");

    // Écran de lancement : à côté de « Préférences… ».
    let mut client = client_with(dir.path(), &three_games());
    let button = client
        .new_game_screen(&catalog)
        .expect("écran de lancement")
        .scores
        .expect("bouton du lancement");
    assert_eq!(button.label, "Tableau des scores…");
    assert_eq!(button.command, Command::OpenScores);
    assert_eq!(button.shortcut, None);
    client.command(button.command);
    assert_eq!(
        client.scores_window(&catalog).expect("ouvert").rows.len(),
        3
    );
    // Le second clic la referme ; l'écran de lancement reste.
    client.command(button.command);
    assert!(client.scores_window(&catalog).is_none());
    assert!(client.new_game_screen(&catalog).is_some());

    // Fenêtre de fin : à côté de « Nouvelle partie… ».
    let game = GameSession::from_save(&prepared("fin-de-partie")).expect("partie préparée");
    let mut client = ClientSession::launch(None)
        .with_scores_dir(Some(dir.path().join("scores")))
        .with_clock(fixed_clock)
        .with_game(game);
    client.run_frame();
    let end = client
        .game_screen(&catalog)
        .and_then(|screen| screen.score_window)
        .expect("fenêtre de fin");
    assert_eq!(end.scores.label, "Tableau des scores…");
    client.command(end.scores.command);
    assert_eq!(
        client.scores_window(&catalog).expect("ouvert").rows.len(),
        4
    );

    // Menu : après « À propos… », toujours actif, sans touche.
    let bar = client.menu_bar(&catalog).expect("barre de menu");
    let entries: Vec<_> = bar
        .items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Entry(entry) => Some(entry),
            MenuItem::Separator => None,
        })
        .collect();
    let about = entries
        .iter()
        .position(|entry| entry.command == Command::OpenAbout)
        .expect("À propos…");
    let scores = entries[about + 1];
    assert_eq!(scores.label, "Tableau des scores…");
    assert_eq!(scores.command, Command::OpenScores);
    assert!(scores.enabled);
    assert_eq!(scores.shortcut, None);
    client.command(Command::CloseScores);
    assert!(client.scores_window(&catalog).is_none());
}

#[test]
fn escape_closes_scores_window() {
    // Spec #74 C25 : Échap ferme le tableau, pas l'écran de lancement derrière.
    let catalog = french();
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mut client = client_with(dir.path(), &three_games());
    client.command(Command::OpenScores);
    client.shortcut(Shortcut::Cancel);
    assert!(client.scores_window(&catalog).is_none());
    assert!(client.new_game_screen(&catalog).is_some());
}

// Spec #74, Libellés : la flèche de l'en-tête trié s'affiche avec les polices par défaut d'egui.
// « ▲ » et « ▼ » n'y sont pas : « ⏶ » et « ⏷ », qu'egui emploie pour ses propres tableaux.
#[test]
fn default_fonts_draw_sort_arrows() {
    use eframe::egui;
    let ctx = egui::Context::default();
    let mut output = ctx.run_pass(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let found = ctx.fonts_mut(|fonts| fonts.has_glyphs(&egui::FontId::proportional(14.0), "⏶⏷"));
    assert!(found);
}
