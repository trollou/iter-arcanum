//! Issue #457 : le bilan donne l'attente d'un tour, avant et après.

use std::process::Command;

use arcanum_players::arena::merge;

/// Une partie finie de la série `s`, jouée par `hard`, avec l'attente de chacun de ses tours (µs).
fn game(seed: u64, waits: &[u64]) -> serde_json::Value {
    serde_json::json!({
        "series": "s", "scenario": "solo-conquest", "players": ["hard"], "seed": seed,
        "outcome": "Finished",
        "seats": [{
            "fame": 10, "score": 10, "won": false, "cities_conquered": 0,
            "max_turn_wait_us": waits.iter().copied().max().unwrap_or(0),
            "turn_waits_us": waits,
        }],
    })
}

/// La même, écrite par une version d'avant l'issue #457 : le pire tour seulement.
fn old_game(seed: u64, worst: u64) -> serde_json::Value {
    let mut game = game(seed, &[worst]);
    if let Some(seat) = game["seats"][0].as_object_mut() {
        seat.remove("turn_waits_us");
    }
    game
}

fn lines(games: &[serde_json::Value]) -> Vec<String> {
    games.iter().map(ToString::to_string).collect()
}

fn has(text: &str, row: &str) {
    assert!(text.lines().any(|line| line == row), "{row}\n{text}");
}

/// 100 tours : 98 d'une seconde, un de 2 s (le 99e centile) et un de 4 s à la graine 2.
fn games() -> Vec<serde_json::Value> {
    let mut first = vec![1_000_000; 49];
    first.push(2_000_000);
    let mut second = vec![1_000_000; 49];
    second.push(4_000_000);
    vec![game(1, &first), game(2, &second)]
}

// Moyenne, 99e centile et pire tour, avec la graine qui le rejoue.
#[test]
fn waits_are_summed_up_by_series_and_player() {
    let text = merge::merge(&lines(&games()), &[]);
    has(&text, "| s | hard | 100 | 1.04 | 2.00 | 4.00 (seed 2) |");
}

// Sans aucune attente dans les lignes, pas de tableau.
#[test]
fn no_wait_table_without_waits() {
    let mut bare = game(1, &[]);
    bare["seats"][0] = serde_json::json!(
        {"fame": 10, "score": 10, "won": false, "cities_conquered": 0}
    );
    let text = merge::merge(&lines(&[bare.clone()]), &[]);
    assert!(!text.contains("Wait per turn"), "{text}");
    let compared = merge::compare(&lines(&[bare.clone()]), &lines(&[bare]));
    assert!(!compared.contains("Wait per turn"), "{compared}");
}

// Avant et après côte à côte, sur les parties finies des deux côtés seulement.
#[test]
fn waits_are_compared_on_the_same_games() {
    let after = [
        game(1, &[1_500_000, 1_500_000]),
        game(2, &[3_000_000, 6_000_000]),
        game(3, &[90_000_000]),
    ];
    let before = [
        game(1, &[1_000_000, 1_000_000]),
        game(2, &[2_000_000, 4_000_000]),
    ];
    let text = merge::compare(&lines(&before), &lines(&after));
    has(&text, "| s | hard | Mean | 2.00 | 3.00 | +50 % |");
    has(&text, "| s | hard | p99 | 4.00 | 6.00 | +50 % |");
    has(
        &text,
        "| s | hard | Longest | 4.00 (seed 2) | 6.00 (seed 2) | +50 % |",
    );
}

// Une référence qui n'écrivait que le pire tour : la moyenne et le centile restent inconnus.
#[test]
fn old_reference_only_gives_the_longest_turn() {
    let text = merge::compare(
        &lines(&[old_game(1, 2_000_000)]),
        &lines(&[game(1, &[1_000_000, 1_000_000])]),
    );
    has(&text, "| s | hard | Mean | — | 1.00 | — |");
    has(&text, "| s | hard | p99 | — | 1.00 | — |");
    has(
        &text,
        "| s | hard | Longest | 2.00 (seed 1) | 1.00 (seed 1) | -50 % |",
    );
}

// L'arène écrit l'attente de chaque tour dans les résultats, sans quoi le bilan n'a rien à lire.
#[test]
fn results_keep_every_turn_wait() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("bilan-attente");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    let file = dir.join("results.jsonl");
    let output = Command::new(env!("CARGO_BIN_EXE_arena"))
        .args(["--scenario", "first-reconnaissance", "--seats", "random"])
        .args(["--games", "1", "--results"])
        .arg(&file)
        .output()
        .expect("arena");
    assert!(output.status.success(), "{output:?}");
    let line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("résultats")).expect("JSON");
    let _ = std::fs::remove_dir_all(&dir);
    let seat = &line["seats"][0];
    let waits: Vec<u64> = seat["turn_waits_us"]
        .as_array()
        .expect("attentes")
        .iter()
        .filter_map(serde_json::Value::as_u64)
        .collect();
    assert!(waits.len() > 1, "{seat}");
    assert_eq!(
        seat["max_turn_wait_us"].as_u64(),
        waits.iter().copied().max()
    );
}
