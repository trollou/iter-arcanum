//! Scénarios de la spec #74 (tableau des scores), fichier des scores (C1 à C5).
//! Aucune règle du livret ici : chaque test cite le cas de la spec.

use std::fs;

use arcanum_core::{
    Achievement, AiLevel, CityPoints, ConquestScore, FinalScore, Hero, PlayerId, ScenarioId,
    TeamAchievement, TeamScore,
};
use arcanum_persistance::GameId;
use arcanum_persistance::scores::{
    Appended, CityLevelRecord, Outcome, PortalPlace, SCORES_FILE, ScoreRecord, ScoreRecordPlayer,
    ScoresError, append, load,
};
use log::Level;

// Logger de capture partagé avec arcanum-ui (issue privée 358).
#[path = "../../arcanum-ui/tests/support/logs.rs"]
mod logs;
use logs::logged;

fn record(id: &str) -> ScoreRecord {
    let score = FinalScore {
        fame: 120,
        crystals: 4,
        wounds: 2,
        advanced_actions: 3,
        spells: 1,
        unit_levels: 5,
        artifacts: 1,
        shields: 2,
        adventure_shields: 1,
        conquest: Some(ConquestScore {
            conquered: 2,
            cities: 2,
            unplayed_rounds: 1,
            dummy_deck: 4,
            round_announced: false,
            all_conquered: true,
            everyone_leader: None,
        }),
        cities: None,
    };
    ScoreRecord {
        game_id: GameId(id.to_owned()),
        ended_at: "2026-12-01T21:14:05+01:00".to_owned(),
        scenario: ScenarioId::SoloConquest,
        played_seconds: 9420,
        dummy_hero: Some(Hero::Goldyx),
        outcome: Some(Outcome::Accomplished),
        team: None,
        city_level: None,
        random_cities: false,
        megapolis: None,
        epic_version: false,
        players: vec![ScoreRecordPlayer {
            name: String::new(),
            hero: Hero::Tovak,
            rank: 1,
            total: score.total(),
            score,
            player: None,
            ai: None,
            titles: Vec::new(),
            city_title: None,
            portal: None,
        }],
    }
}

fn names_in(dir: &std::path::Path) -> Vec<String> {
    fs::read_dir(dir)
        .expect("dossier")
        .map(|entry| {
            entry
                .expect("entrée")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn appending_to_missing_file_creates_it() {
    // Spec #74 C1
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let scores = dir.path().join("scores");
    let path = scores.join(SCORES_FILE);
    assert_eq!(append(&path, &record("a")), Ok(Appended::Added));
    let table = load(&path).expect("lecture");
    assert_eq!(table.games, vec![record("a")]);
    assert!(table.unreadable.is_empty());
    assert_eq!(names_in(&scores), vec![SCORES_FILE.to_owned()]);
}

#[test]
fn city_options_are_kept_in_the_file() {
    // Spec #438 C20, C21 : écrits seulement quand la partie les a.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    append(&path, &record("a")).expect("sans option");
    let text = fs::read_to_string(&path).expect("fichier");
    assert!(!text.contains("city_level") && !text.contains("random_cities"));
    let adjusted = ScoreRecord {
        city_level: Some(CityLevelRecord {
            change: 2,
            levels: vec![7, 10],
        }),
        random_cities: true,
        ..record("b")
    };
    append(&path, &adjusted).expect("avec options");
    let games = load(&path).expect("lecture").games;
    assert_eq!(games, vec![record("a"), adjusted]);
}

#[test]
fn megapolis_level_is_kept_in_the_file() {
    // Spec #502 C35 : écrit seulement quand la partie en a une.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    append(&path, &record("a")).expect("sans Mégapole");
    let text = fs::read_to_string(&path).expect("fichier");
    assert!(!text.contains("megapolis"));
    let megapolis = ScoreRecord {
        megapolis: Some(9),
        ..record("b")
    };
    append(&path, &megapolis).expect("avec Mégapole");
    let games = load(&path).expect("lecture").games;
    assert_eq!(games, vec![record("a"), megapolis]);
}

#[test]
fn portal_places_are_kept_in_the_file() {
    // Spec #439 C39 : écrits seulement pour Un seul reviendra ; une partie d'avant se lit sans eux.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    append(&path, &record("a")).expect("autre scénario");
    let text = fs::read_to_string(&path).expect("fichier");
    assert!(!text.contains("epic_version") && !text.contains("portal"));
    let mut one_to_return = ScoreRecord {
        epic_version: true,
        ..record("b")
    };
    one_to_return.players[0].portal = Some(PortalPlace::Eliminated);
    append(&path, &one_to_return).expect("Un seul reviendra");
    let games = load(&path).expect("lecture").games;
    assert_eq!(games, vec![record("a"), one_to_return]);
}

#[test]
fn same_game_is_recorded_once() {
    // Spec #74 C2
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    append(&path, &record("a")).expect("premier ajout");
    let before = fs::read_to_string(&path).expect("fichier");
    let mut again = record("a");
    again.played_seconds = 1;
    assert_eq!(append(&path, &again), Ok(Appended::AlreadyRecorded));
    assert_eq!(fs::read_to_string(&path).expect("fichier"), before);
}

#[test]
fn scores_file_is_read_tolerantly() {
    // Spec #74 C3
    logged(Level::Warn); // installe la capture avant la lecture
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    fs::write(
        &path,
        r#"{"version": 2, "games": [{"game_id": "b", "ended_at": "2026-12-01T10:00:00+01:00",
            "scenario": "FirstReconnaissance", "played_seconds": 60, "inconnu": true,
            "players": []}]}"#,
    )
    .expect("fichier");
    let table = load(&path).expect("lecture");
    assert_eq!(
        table.games,
        vec![ScoreRecord {
            game_id: GameId("b".to_owned()),
            ended_at: "2026-12-01T10:00:00+01:00".to_owned(),
            scenario: ScenarioId::FirstReconnaissance,
            played_seconds: 60,
            dummy_hero: None,
            outcome: None,
            team: None,
            city_level: None,
            random_cities: false,
            megapolis: None,
            epic_version: false,
            players: Vec::new(),
        }]
    );
    assert!(
        logged(Level::Warn)
            .iter()
            .any(|line| line.contains("version 2")),
        "un warn nomme la version"
    );
}

#[test]
fn unreadable_record_is_kept_on_append() {
    // Spec #74 C4
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    let future =
        r#"{"game_id": "z", "ended_at": "2027-01-01T10:00:00+01:00", "scenario": "GrandConquest"}"#;
    fs::write(&path, format!(r#"{{"version": 1, "games": [{future}]}}"#)).expect("fichier");
    let table = load(&path).expect("lecture");
    assert!(table.games.is_empty());
    assert_eq!(table.unreadable.len(), 1);

    append(&path, &record("a")).expect("ajout");
    let table = load(&path).expect("relecture");
    assert_eq!(table.games, vec![record("a")]);
    let kept: serde_json::Value = serde_json::from_str(future).expect("JSON");
    assert_eq!(table.unreadable, vec![kept]);
}

#[test]
fn invalid_scores_file_is_not_overwritten() {
    // Spec #74 C5
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    fs::write(&path, "pas du JSON").expect("fichier");
    assert!(matches!(load(&path), Err(ScoresError::Invalid(_))));
    assert!(matches!(
        append(&path, &record("a")),
        Err(ScoresError::Invalid(_))
    ));
    assert_eq!(fs::read_to_string(&path).expect("fichier"), "pas du JSON");
}

#[test]
fn new_fields_round_trip_and_default() {
    // Spec #307 C4 : tous les champs nouveaux, écrits puis relus.
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let path = dir.path().join(SCORES_FILE);
    let mut full = record("a");
    let conquest = full.players[0].score.conquest.expect("conquête");
    full.team = Some(TeamScore {
        base_fame: 33,
        base_player: PlayerId(1),
        achievements: Achievement::ALL
            .map(|achievement| TeamAchievement {
                achievement,
                points: 4,
                player: PlayerId(0),
            })
            .to_vec(),
        conquest: ConquestScore {
            everyone_leader: Some(true),
            ..conquest
        },
        total: 156,
        success: true,
    });
    full.players[0].player = Some(PlayerId(1));
    full.players[0].ai = Some(AiLevel::Normal);
    full.players[0].titles = vec![(Achievement::Leader, 3), (Achievement::Beating, -3)];
    full.players[0].city_title = Some(5);
    full.players[0].score.cities = Some(CityPoints {
        leader: 1,
        contributor: 0,
    });
    append(&path, &full).expect("ajout");
    assert_eq!(load(&path).expect("lecture").games, vec![full]);

    // Sans ces champs, une partie ne les écrit pas ; le fichier d'avant se lit, champs absents.
    let old = dir.path().join("avant.json");
    append(&old, &record("b")).expect("ajout");
    let text = fs::read_to_string(&old).expect("fichier");
    for field in ["team", "player\"", "ai\"", "titles", "city_title"] {
        assert!(!text.contains(&format!("\"{field}")), "{field} : {text}");
    }
    assert_eq!(load(&old).expect("lecture").games, vec![record("b")]);
}
