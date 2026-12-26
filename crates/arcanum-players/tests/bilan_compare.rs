//! Issue #398 : le bilan compare deux versions de l'ordinateur sur les mêmes parties.

use arcanum_players::arena::merge;

/// Une partie finie de la série `s` : le siège 1 est le joueur mesuré (`hard`).
fn game(seed: u64, fame: u32, score: Option<i64>, won: bool, cities: u32) -> serde_json::Value {
    serde_json::json!({
        "series": "s", "scenario": "solo-conquest", "players": ["hard"], "seed": seed,
        "outcome": "Finished",
        "seats": [{"fame": fame, "score": score, "won": won, "cities_conquered": cities}],
    })
}

fn lines(games: &[serde_json::Value]) -> Vec<String> {
    games.iter().map(ToString::to_string).collect()
}

fn compare(before: &[serde_json::Value], after: &[serde_json::Value]) -> String {
    merge::compare(&lines(before), &lines(after))
}

fn has(text: &str, row: &str) {
    assert!(text.lines().any(|line| line == row), "{row}\n{text}");
}

// L'écart est la moyenne des différences partie par partie, avec son erreur type : deux parties
// très différentes l'une de l'autre, mais décalées pareillement, donnent un écart sans erreur.
#[test]
fn gap_is_computed_game_by_game() {
    let before = [
        game(1, 10, Some(40), false, 0),
        game(2, 50, Some(90), false, 0),
    ];
    let after = [
        game(2, 54, Some(84), true, 1),
        game(1, 14, Some(36), false, 1),
    ];
    let text = compare(&before, &after);
    has(&text, "| s | hard | Fame | 2 | 30.0 | 34.0 | +4.0 ± 0.0 |");
    has(&text, "| s | hard | Score | 2 | 65.0 | 60.0 | -5.0 ± 1.0 |");
    has(&text, "| s | hard | Wins | 2 | 0 % | 50 % | +50 ± 50 pts |");
    has(
        &text,
        "| s | hard | Took a city | 2 | 0 % | 100 % | +100 ± 0 pts |",
    );
}

// Seules les parties finies des deux côtés se comparent ; les autres sont comptées à part.
#[test]
fn games_without_a_finished_counterpart_are_left_out() {
    let mut capped = game(3, 900, Some(900), true, 1);
    capped["outcome"] = "DecisionCap".into();
    let before = [
        game(1, 10, Some(10), false, 0),
        capped,
        game(4, 70, Some(70), false, 0),
    ];
    let after = [
        game(1, 12, Some(12), false, 0),
        game(2, 800, Some(800), true, 1),
        game(3, 30, Some(30), false, 0),
    ];
    let text = compare(&before, &after);
    has(&text, "| s | hard | Fame | 1 | 10.0 | 12.0 | +2.0 |");
    has(&text, "- s: 1 game(s) only before, 2 only after");
    has(&text, "- s: 1 anomalies before, seeds [3]");
}

// Sans score (bac à sable, Première reconnaissance), la mesure n'a pas de ligne.
#[test]
fn measure_without_values_has_no_row() {
    let text = compare(
        &[game(1, 10, None, false, 0)],
        &[game(1, 10, None, false, 0)],
    );
    assert!(!text.contains("| Score |"), "{text}");
    has(&text, "| s | hard | Fame | 1 | 10.0 | 10.0 | +0.0 |");
}

// Une partie anormale après la modification ne se compare pas : sa référence reste seule.
#[test]
fn anomaly_after_is_not_compared() {
    let mut capped = game(2, 900, Some(900), true, 1);
    capped["outcome"] = "DecisionCap".into();
    let before = [
        game(1, 10, Some(10), false, 0),
        game(2, 20, Some(20), false, 0),
    ];
    let text = compare(&before, &[game(1, 12, Some(12), false, 0), capped]);
    has(&text, "| s | hard | Fame | 1 | 10.0 | 12.0 | +2.0 |");
    has(&text, "- s: 1 game(s) only before, 0 only after");
}

// Une ligne coupée de la référence est signalée.
#[test]
fn unreadable_reference_line_is_reported() {
    let text = merge::compare(&["{\"series\": \"s".to_string()], &[]);
    has(&text, "- 1 unreadable line(s) left out before");
}

// L'exécutable ne compare que si `--before` est donné : sans lui, le bilan ne change pas.
#[test]
fn arena_compares_only_with_before() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("arena-compare");
    std::fs::create_dir_all(&dir).expect("dossier");
    let (before, after) = (dir.join("before.jsonl"), dir.join("after.jsonl"));
    std::fs::write(&before, game(1, 10, None, false, 0).to_string()).expect("référence");
    std::fs::write(&after, game(1, 13, None, false, 0).to_string()).expect("résultats");
    let bilan = |with_before: bool| {
        let mut arena = std::process::Command::new(env!("CARGO_BIN_EXE_arena"));
        arena.arg("--merge").arg(&after);
        if with_before {
            arena.arg("--before").arg(&before);
        }
        let output = arena.output().expect("arena");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).expect("UTF-8")
    };
    let (alone, compared) = (bilan(false), bilan(true));
    // Une référence illisible ne donne pas un tableau vide.
    std::fs::remove_file(&before).expect("référence");
    let refused = std::process::Command::new(env!("CARGO_BIN_EXE_arena"))
        .arg("--merge")
        .arg(&after)
        .arg("--before")
        .arg(&before)
        .output()
        .expect("arena");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!alone.contains("Before → after"), "{alone}");
    assert!(compared.starts_with(alone.trim_end()), "{compared}");
    has(&compared, "| s | hard | Fame | 1 | 10.0 | 13.0 | +3.0 |");
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("--before cannot read"), "{error}");
}
