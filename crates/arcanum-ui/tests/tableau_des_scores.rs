//! Scénarios de la spec #74 (tableau des scores) côté UI, sans fenêtre : dossier des scores,
//! identifiant et temps de jeu de la partie, inscription à la fin.
//! Aucune règle du livret ici : chaque test cite le cas de la spec.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use arcanum_core::{BasicAction, Event, GameConfig, Hero, Scenario};
use arcanum_persistance::load;
use arcanum_ui::{ClientSession, Command, GameSession, choose_scores_dir};
use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;

mod support;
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
        hero: Hero::Tovak,
        dummy_hero: Default::default(),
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
