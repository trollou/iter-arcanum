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
    has(&text, "| s | hard | Took a city | 2 | 0 % | 100 % | +100 ± 0 pts |");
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
