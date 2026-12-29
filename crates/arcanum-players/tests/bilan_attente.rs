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

// Un tour qui ne finit pas compte dans le tableau, comme au résumé de l'arène, mais pas dans la
// comparaison : l'autre version n'a pas de partie à mettre en face.
#[test]
fn anomalies_count_in_the_table_but_are_not_compared() {
    let mut capped = game(2, &[9_000_000]);
    capped["outcome"] = "DecisionCap".into();
    let after = [game(1, &[1_000_000]), capped.clone()];
    let finished = [game(1, &[1_000_000]), game(2, &[1_000_000])];
    let table = merge::merge(&lines(&after), &[]);
    has(&table, "| s | hard | 2 | 5.00 | 9.00 | 9.00 (seed 2) |");
    for (before, after) in [(&finished, &after), (&after, &finished)] {
        let text = merge::compare(&lines(before), &lines(after));
        has(
            &text,
            "| s | hard | Longest | 1.00 (seed 1) | 1.00 (seed 1) | +0 % |",
        );
    }
}

// À égalité, la première graine.
#[test]
fn longest_turn_keeps_the_first_seed() {
    let text = merge::merge(&lines(&[game(7, &[3_000_000]), game(5, &[3_000_000])]), &[]);
    has(&text, "| s | hard | 2 | 3.00 | 3.00 | 3.00 (seed 5) |");
}

// Sans attente avant, pas d'écart.
#[test]
fn no_gap_from_a_null_wait() {
    let text = merge::compare(&lines(&[game(1, &[0])]), &lines(&[game(1, &[1_000_000])]));
    has(&text, "| s | hard | Mean | 0.00 | 1.00 | — |");
}

// Chaque joueur a les attentes de ses sièges seulement.
#[test]
fn each_player_has_its_own_waits() {
    let mut duel = game(1, &[1_000_000]);
    duel["players"] = serde_json::json!(["hard", "normal"]);
    duel["seats"] = serde_json::json!([
        duel["seats"][0],
        {"fame": 1, "score": 1, "won": false, "cities_conquered": 0,
         "max_turn_wait_us": 5_000_000, "turn_waits_us": [5_000_000]},
    ]);
    let text = merge::merge(&lines(&[duel]), &[]);
    has(
        &text,
        "| s | hard | 1 | 1.00 | 1.00 | 1.00 (seed 1, hard,normal) |",
    );
    has(
        &text,
        "| s | normal | 1 | 5.00 | 5.00 | 5.00 (seed 1, hard,normal) |",
    );
}

/// La même partie à deux, `players` dans l'ordre des sièges.
fn duel(seed: u64, players: [&str; 2], wait: u64) -> serde_json::Value {
    let mut duel = game(seed, &[wait]);
    duel["players"] = serde_json::json!(players);
    duel["seats"] = serde_json::json!([duel["seats"][0], duel["seats"][0]]);
    duel
}

// Une série joue souvent les mêmes graines dans les deux ordres de sièges : la graine seule ne dit
// pas quelle partie rejouer.
#[test]
fn longest_turn_of_a_duel_names_its_seats() {
    let games = [
        duel(7, ["hard", "normal"], 3_000_000),
        duel(5, ["normal", "hard"], 3_000_000),
    ];
    let text = merge::merge(&lines(&games), &[]);
    has(
        &text,
        "| s | hard | 2 | 3.00 | 3.00 | 3.00 (seed 5, normal,hard) |",
    );
}

#[test]
fn each_series_has_its_own_waits() {
    let mut other = game(1, &[5_000_000]);
    other["series"] = "t".into();
    let games = [game(1, &[1_000_000]), other];
    let table = merge::merge(&lines(&games), &[]);
    let changes = merge::compare(&lines(&games), &lines(&games));
    for (series, wait) in [("s", "1.00"), ("t", "5.00")] {
        has(
            &table,
            &format!("| {series} | hard | 1 | {wait} | {wait} | {wait} (seed 1) |"),
        );
        has(
            &changes,
            &format!("| {series} | hard | Mean | {wait} | {wait} | +0 % |"),
        );
    }
}

// Une référence sans aucune attente : la version mesurée se lit quand même.
#[test]
fn reference_without_any_wait_still_shows_the_measured_one() {
    let mut bare = game(1, &[]);
    bare["seats"][0] = serde_json::json!(
        {"fame": 10, "score": 10, "won": false, "cities_conquered": 0}
    );
    let text = merge::compare(&lines(&[bare]), &lines(&[game(1, &[1_000_000])]));
    has(&text, "| s | hard | Longest | — | 1.00 (seed 1) | — |");
}
