//! Issue #422 : jouer en ligne de commande. P1 à P7 renvoient aux points de l'issue.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use arcanum_cli::game::{Clock, Outcome, PlayError, run};
use arcanum_cli::text::action_text;
use arcanum_core::{
    Action, AiLevel, AiSeat, Event, GameConfig, GameRunner, Hero, PlayerId, PlayerView, Scenario,
    ScenarioId, Seat, StepOutcome, legal_actions, view,
};
use arcanum_persistance::{GameId, SaveGame, load};
use arcanum_players::ai_player;
use arcanum_players::grouping::{GroupingRules, group_actions_with};
use tempfile::TempDir;

/// Joue `args` sur `file` : le résultat et tout ce qui s'affiche.
fn play(file: &Path, args: &[&str]) -> (Result<Outcome, PlayError>, String) {
    let mut line = vec![file.to_string_lossy().into_owned()];
    line.extend(args.iter().map(|a| a.to_string()));
    let clock = Clock {
        saved_at: "2026-12-27T21:00:00+01:00".into(),
        nanos: 7,
    };
    let mut out = Vec::new();
    let result = run(&line, &clock, &mut out);
    (result, out.join("\n"))
}

/// Une préparation du test : elle doit réussir.
fn setup(file: &Path, args: &[&str]) {
    let (result, out) = play(file, args);
    assert_eq!(result, Ok(Outcome::Done), "{out}");
}

fn prepared_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/parties")
}

/// Une copie de la partie préparée `name`, à jouer sans toucher à l'originale.
fn prepared(dir: &TempDir, name: &str) -> PathBuf {
    let file = dir.path().join("game.json");
    fs::copy(prepared_dir().join(format!("{name}.json")), &file).unwrap();
    file
}

fn events(file: &Path) -> usize {
    load(file).unwrap().events.len()
}

// P1

#[test]
fn new_starts_a_solo_conquest() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    let (result, out) = play(&file, &["new", "tovak", "95000"]);
    assert_eq!(result, Ok(Outcome::Done));
    let game = load(&file).unwrap();
    assert_eq!(game.summary.scenario, ScenarioId::SoloConquest);
    assert_eq!(game.summary.heroes, vec![Hero::Tovak]);
    assert_eq!(game.summary.saved_at, "2026-12-27T21:00:00+01:00");
    assert_eq!(game.game_id, Some(GameId::fresh(7, 95000, 0)));
    // La carte et les offres s'affichent d'office au départ.
    assert!(out.contains("OFFER Spells") && out.contains("MAP"), "{out}");
    assert!(out.contains("ChooseTactic"), "{out}");
}

#[test]
fn new_never_replaces_a_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    fs::write(&file, "precious").unwrap();
    let (result, _) = play(&file, &["new", "Tovak", "1"]);
    assert!(matches!(result, Err(PlayError::AlreadyExists(_))));
    assert_eq!(fs::read_to_string(&file).unwrap(), "precious");
}

// P2

#[test]
fn commands_in_one_or_several_runs_give_the_same_game() {
    let dir = TempDir::new().unwrap();
    let (once, twice) = (dir.path().join("a.json"), dir.path().join("b.json"));
    setup(
        &once,
        &["new", "Tovak", "5", "EarlyBird", "Swiftness side Move"],
    );
    setup(&twice, &["new", "Tovak", "5", "EarlyBird"]);
    let before = events(&twice);
    let (result, out) = play(&twice, &["Swiftness side Move"]);
    assert_eq!(result, Ok(Outcome::Done), "{out}");
    assert!(events(&twice) > before);
    assert_eq!(load(&once).unwrap(), load(&twice).unwrap());
}

#[test]
fn a_game_from_the_client_keeps_its_identity() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    let game = load(&file)
        .unwrap()
        .with_game(GameId("abc".into()), 90)
        .with_explained(Some(vec!["first_night".into()]));
    fs::write(&file, serde_json::to_string(&game).unwrap()).unwrap();
    let (result, out) = play(&file, &["end[March]"]);
    assert_eq!(result, Ok(Outcome::Done), "{out}");
    let saved = load(&file).unwrap();
    assert!(saved.events.len() > game.events.len());
    assert_eq!(saved.game_id, Some(GameId("abc".into())));
    assert_eq!(saved.played_seconds, 90);
    assert_eq!(saved.explained, Some(vec!["first_night".to_string()]));
}

#[test]
fn an_old_game_keeps_the_identity_of_its_journal() {
    // L'identifiant d'une sauvegarde sans identifiant se déduit du journal, qui s'allonge.
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    let id = load(&file).unwrap().game_id();
    setup(&file, &["end[March]"]);
    assert_eq!(load(&file).unwrap().game_id(), id);
}

#[test]
fn looking_does_not_rewrite_the_file() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    let before = fs::read_to_string(&file).unwrap();
    let (result, _) = play(&file, &["map", "?move", "quiet"]);
    assert_eq!(result, Ok(Outcome::Done));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn games_with_other_players_are_refused() {
    let dir = TempDir::new().unwrap();
    for name in ["ecran-partage-tour", "ordinateur-solo"] {
        let file = prepared(&dir, name);
        let before = fs::read_to_string(&file).unwrap();
        let (result, _) = play(&file, &["end[March]"]);
        assert_eq!(result, Err(PlayError::NotSolo), "{name}");
        assert_eq!(fs::read_to_string(&file).unwrap(), before, "{name}");
    }
}

#[test]
fn a_game_played_by_the_computer_alone_is_refused() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    let mut game = load(&file).unwrap();
    if let Event::GameStarted { config } = &mut game.events[0].event {
        let level = AiLevel::Normal;
        config.seats = vec![Seat::Ai(AiSeat { level, seed: 1 })];
    }
    fs::write(&file, serde_json::to_string(&game).unwrap()).unwrap();
    assert_eq!(play(&file, &[]).0, Err(PlayError::NotSolo));
}

#[test]
fn an_unreadable_file_is_an_error() {
    let dir = TempDir::new().unwrap();
    let (result, _) = play(&dir.path().join("absent.json"), &[]);
    assert!(matches!(result, Err(PlayError::Load(_))));
}

#[test]
fn a_tutorial_in_progress_becomes_an_ordinary_game() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "tutoriel-tour-2");
    assert!(load(&file).unwrap().tutorial_step.is_some());
    let runner = load(&file).unwrap().resume(Vec::new()).unwrap();
    let card = arcanum_cli::text::compact(&view(runner.state(), PlayerId(0)).hand[0]);
    setup(&file, &[&format!("end[{card}]")]);
    assert_eq!(load(&file).unwrap().tutorial_step, None);
}

// P3

#[test]
fn an_unclear_command_stops_the_run_and_keeps_what_was_played() {
    let dir = TempDir::new().unwrap();
    let (stopped, played) = (dir.path().join("a.json"), dir.path().join("b.json"));
    setup(&played, &["new", "Tovak", "5", "EarlyBird"]);
    let (result, out) = play(
        &stopped,
        &[
            "new",
            "Tovak",
            "5",
            "EarlyBird",
            "side",
            "Swiftness side Move",
        ],
    );
    assert_eq!(result, Ok(Outcome::Refused));
    assert!(
        out.contains("Swiftness side Move"),
        "les choix sont cités : {out}"
    );
    assert_eq!(load(&stopped).unwrap(), load(&played).unwrap());

    let (result, out) = play(&stopped, &["fly to the moon"]);
    assert_eq!(result, Ok(Outcome::Refused));
    assert!(out.contains("no action"), "{out}");
}

#[test]
fn an_end_of_turn_is_never_chosen_for_the_player() {
    // Le tour fini ne se reprend pas : `end` cite les défausses, même celles que le regroupement
    // écarte de la liste courte.
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    let (result, out) = play(&file, &["end"]);
    assert_eq!(result, Ok(Outcome::Refused));
    let refused = out
        .lines()
        .find(|line| line.starts_with("REFUSED"))
        .unwrap();
    assert!(refused.contains("end[March] | "), "{refused}");
    assert!(refused.ends_with("| …"), "{refused}");
    assert_eq!(refused.matches(" | ").count(), 12, "{refused}");
}

#[test]
fn a_die_color_is_never_chosen_for_the_player() {
    // Tirage du mana renforcé : la règle des dés posés, faite pour les ordinateurs, n'en garderait
    // qu'un choix (spec #300, D5).
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    setup(&file, &["new", "Tovak", "4", "EarlyBird"]);
    let (result, out) = play(&file, &["ManaDraw strong"]);
    assert_eq!(result, Ok(Outcome::Refused), "{out}");
    assert!(out.contains("set_dice=[color=Red die=0]"), "{out}");
}

/// Les textes communs à deux choix différents.
fn same_texts(view: &PlayerView, legal: &[Action]) -> Vec<String> {
    let groups = group_actions_with(view, legal, &GroupingRules::EXACT);
    let mut texts: Vec<String> = groups
        .iter()
        .map(|group| action_text(&legal[group.representative]))
        .collect();
    texts.sort();
    let twins = texts.windows(2).filter(|pair| pair[0] == pair[1]);
    twins.map(|pair| pair[0].clone()).collect()
}

#[test]
fn different_choices_have_different_texts() {
    let mut games = 0;
    for entry in fs::read_dir(prepared_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let runner = load(&path).unwrap().resume(Vec::new()).unwrap();
        for player in 0..runner.state().scenario().map_or(1, |_| 4) {
            let player = PlayerId(player);
            if runner.state().hero(player).is_none() {
                continue;
            }
            let legal = legal_actions(runner.state(), player);
            let twins = same_texts(&view(runner.state(), player), &legal);
            assert!(twins.is_empty(), "{} : {twins:?}", path.display());
        }
        games += 1;
    }
    assert!(games > 50);
}

#[test]
fn different_choices_have_different_texts_all_game_long() {
    for (seed, hero) in (0..).zip(Hero::ALL) {
        let seat = AiSeat {
            level: AiLevel::Random,
            seed,
        };
        let mut runner = GameRunner::new(
            GameConfig::solo(seed, Scenario::solo_conquest(), hero),
            vec![ai_player(&seat, 0)],
        );
        while runner.step().unwrap() != StepOutcome::Finished {}
        for record in runner.decision_log().entries() {
            let twins = same_texts(&record.view, &record.legal_actions);
            assert!(twins.is_empty(), "{hero:?} : {twins:?}");
        }
    }
}

#[test]
fn asking_lists_every_action_the_short_list_leaves_out() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    setup(&file, &["new", "Tovak", "5", "EarlyBird"]);
    let swiftness = |args: &[&str]| {
        let out = play(&file, args).1;
        let line = out.lines().find(|line| line.starts_with("  Swiftness"));
        line.unwrap().to_string()
    };
    // Le regroupement de la spec #300 écarte ce coup, dominé ; il reste jouable.
    assert!(!swiftness(&[]).contains("side Move"));
    assert!(swiftness(&["?swiftness"]).contains("side Move"));
}

// P4

#[test]
fn undo_takes_back_the_last_decision_even_from_an_earlier_run() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    setup(&file, &["new", "Tovak", "5", "EarlyBird"]);
    let before = load(&file).unwrap();
    setup(&file, &["Swiftness side Move"]);
    let (result, out) = play(&file, &["undo"]);
    assert_eq!(result, Ok(Outcome::Done));
    assert!(out.starts_with("> undo"), "{out}");
    assert_eq!(load(&file).unwrap(), before);
}

#[test]
fn a_refused_undo_stops_the_run() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "forteresse");
    setup(&file, &["end[March]"]);
    let before = load(&file).unwrap();
    let (result, _) = play(&file, &["undo", "end[March]"]);
    assert_eq!(result, Ok(Outcome::Refused));
    assert_eq!(load(&file).unwrap(), before);
}

// P5

#[test]
fn a_run_shows_events_situation_and_actions() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    setup(&file, &["new", "Tovak", "5"]);
    let (_, out) = play(&file, &["EarlyBird"]);
    // La mise en place, elle, ne se raconte pas de nouveau.
    assert!(
        out.starts_with("> ChooseTactic(EarlyBird)\n  . TacticChosen"),
        "{out}"
    );
    assert!(!out.contains("GameStarted"), "{out}");
    assert!(out.contains("TacticChosen"), "{out}");
    assert!(out.contains("R1 T1 Day"), "{out}");
    assert!(out.contains("HAND "), "{out}");
    assert!(out.contains("ACTIONS"), "{out}");
    assert!(!out.contains("MAP"), "{out}");
}

#[test]
fn quiet_and_filter_replace_the_final_list() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    setup(&file, &["new", "Tovak", "5", "EarlyBird"]);
    assert!(!play(&file, &["quiet"]).1.contains("ACTIONS"));
    let (_, out) = play(&file, &["?swiftness side"]);
    assert_eq!(out.matches("ACTIONS").count(), 1, "{out}");
    assert!(out.contains("side Move") && !out.contains("end["), "{out}");
    assert!(play(&file, &["map"]).1.contains("MAP"));
}

#[test]
fn lists_are_cut_later_when_asked() {
    // Une main d'artefacts : des centaines de fins de tour.
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "artefacts");
    let ends = |args: &[&str]| {
        let out = play(&file, args).1;
        let line = out.lines().find(|line| line.starts_with("  end")).unwrap();
        assert!(line.contains(" more, add words to ?end"), "{line}");
        line.matches(" | ").count() + 1
    };
    assert_eq!(ends(&["?end"]), 60);
    let out = play(&file, &["?"]).1;
    let short = play(&file, &[]).1;
    assert!(short.len() < out.len() / 2, "{short}");
}

#[test]
fn a_combat_shows_its_enemies_as_the_actions_name_them() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "explications-combat");
    let state = load(&file).unwrap().resume(Vec::new()).unwrap();
    let combat = view(state.state(), PlayerId(0)).combat.unwrap();
    let (_, out) = play(&file, &["quiet"]);
    for enemy in &combat.enemies {
        let name = arcanum_cli::text::compact(&enemy.token);
        assert!(out.contains(&format!("{name}[")), "{name} : {out}");
    }
}

#[test]
fn a_finished_game_shows_its_score() {
    let dir = TempDir::new().unwrap();
    let file = prepared(&dir, "conquete-echouee");
    let (result, out) = play(&file, &["quiet"]);
    let mut game: SaveGame = load(&file).unwrap();
    let mut last = out;
    // La partie préparée s'arrête juste avant sa fin.
    for _ in 0..5 {
        if last.contains("GAME OVER") {
            break;
        }
        last = play(&file, &["end[March]"]).1;
        game = load(&file).unwrap();
    }
    assert_eq!(result, Ok(Outcome::Done));
    let runner = game.resume(Vec::new()).unwrap();
    let score = view(runner.state(), PlayerId(0)).final_score.unwrap();
    assert!(
        last.contains(&format!("GAME OVER score {}", score.total())),
        "{last}"
    );
    let (result, out) = play(&file, &["end[March]"]);
    assert_eq!(result, Ok(Outcome::Refused));
    assert!(!out.contains("ACTIONS"), "{out}");
}

// P7

#[test]
fn exit_codes_tell_success_refusal_and_error() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("game.json");
    let code = |args: &[&str]| {
        let run = Command::new(env!("CARGO_BIN_EXE_play"))
            .arg(&file)
            .args(args)
            .output()
            .unwrap();
        (
            run.status.code(),
            run.stdout.is_empty(),
            run.stderr.is_empty(),
        )
    };
    assert_eq!(code(&["new", "Tovak", "5"]), (Some(0), false, true));
    assert_eq!(code(&["fly"]), (Some(1), false, true));
    assert_eq!(code(&["new", "Tovak", "5"]), (Some(2), true, false));
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_text_is_an_error() {
    use std::os::unix::ffi::OsStrExt;
    let run = Command::new(env!("CARGO_BIN_EXE_play"))
        .arg(std::ffi::OsStr::from_bytes(b"\xff.json"))
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2));
}
