//! Spec #304 : le garde-fou, qui signale un niveau devenu plus faible que dans la version de référence.

use arcanum_players::arena::merge::check;

/// Une partie finie : le score et la victoire de chaque siège.
fn game(scenario: &str, players: &[&str], seed: u64, seats: &[(i64, bool)]) -> String {
    let seats: Vec<serde_json::Value> = seats
        .iter()
        .map(|&(score, won)| {
            serde_json::json!({"fame": 10, "score": score, "won": won, "cities_conquered": 0})
        })
        .collect();
    serde_json::json!({
        "series": "s", "scenario": scenario, "players": players, "seed": seed,
        "outcome": "Finished", "seats": seats,
    })
    .to_string()
}

/// Cent parties seul, dont la partie n° k marque `score(k)`.
fn solo(score: impl Fn(u64) -> i64) -> Vec<String> {
    (0..100)
        .map(|seed| game("solo-conquest", &["hard"], seed, &[(score(seed), false)]))
        .collect()
}

/// Cent duels de `hard` contre `normal`, dont `hard` gagne les `wins` premiers.
fn duels(wins: u64) -> Vec<String> {
    (0..100)
        .map(|seed| {
            let won = seed < wins;
            game(
                "blitz-conquest",
                &["hard", "normal"],
                seed,
                &[(10, won), (10, !won)],
            )
        })
        .collect()
}

// C18 — Une baisse de plus de 2,5 erreurs se signale, avec la série et le joueur ; une baisse plus faible ou
// une hausse, non.
#[test]
fn check_reports_a_drop() {
    let before = solo(|_| 50);
    // Écart de -d ± 1 : la moitié des parties 10 plus bas que l'autre, soit une erreur de 1,005.
    let shifted = |drop: i64| solo(move |k| 50 - drop + if k % 2 == 0 { 10 } else { -10 });
    let alerts = check(&before, &shifted(3));
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].contains("s, hard: Score 50.0 → 47.0"),
        "{alerts:?}"
    );
    assert!(check(&before, &shifted(2)).is_empty());
    assert!(check(&before, &shifted(-3)).is_empty());
    assert!(check(&before, &before).is_empty());
    // De part et d'autre du seuil : 2,4 erreurs, puis 2,6.
    let near = |drop: i64| solo(move |k| 500 - drop + if k % 2 == 0 { 100 } else { -100 });
    let before = solo(|_| 500);
    assert!(check(&before, &near(24)).is_empty());
    assert_eq!(check(&before, &near(26)).len(), 1);

    let alerts = check(&duels(65), &duels(50));
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].contains("s, hard: Wins 65 % → 50 %"),
        "{alerts:?}"
    );
    assert!(check(&duels(65), &duels(62)).is_empty());
    // Difficile plus fort : Normal gagne moins, sans être devenu plus faible.
    assert!(check(&duels(50), &duels(65)).is_empty());
}

// C18 — Un fichier de paramètres, dont le niveau est inconnu, est jugé, et non son adversaire.
#[test]
fn check_judges_a_parameter_file() {
    let named = |wins| -> Vec<String> {
        let lines = duels(wins).into_iter();
        lines
            .map(|line| line.replace("\"hard\"", "\"x.ron\""))
            .collect()
    };
    let alerts = check(&named(80), &named(40));
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(alerts[0].contains("s, x.ron: Wins"), "{alerts:?}");
    assert!(check(&named(40), &named(80)).is_empty());
}

// C18 — Un duel se juge aux victoires, une partie seul au score.
#[test]
fn check_reads_one_measure_per_series() {
    let lower = |seed| {
        game(
            "blitz-conquest",
            &["hard", "normal"],
            seed,
            &[(5, true), (1, false)],
        )
    };
    let higher = |seed| {
        game(
            "blitz-conquest",
            &["hard", "normal"],
            seed,
            &[(9, true), (1, false)],
        )
    };
    let (before, after): (Vec<_>, Vec<_>) = (0..100).map(|k| (higher(k), lower(k))).unzip();
    assert!(check(&before, &after).is_empty());
    let alone = |seed, won| game("solo-conquest", &["hard"], seed, &[(10, won)]);
    let (before, after): (Vec<_>, Vec<_>) =
        (0..100).map(|k| (alone(k, true), alone(k, false))).unzip();
    assert!(check(&before, &after).is_empty());
}

// C19 — Une anomalie que la référence n'avait pas se signale, avec sa graine ; une ancienne, non.
#[test]
fn check_reports_a_new_anomaly() {
    let good = solo(|_| 50);
    let mut bad = good.clone();
    bad[7] = bad[7].replace("Finished", "DecisionCap");
    let alerts = check(&good, &bad);
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].contains("s, hard: new anomaly, seed 7"),
        "{alerts:?}"
    );
    assert!(check(&bad, &bad).is_empty());
    assert!(check(&bad, &good).is_empty());
}

// C18 — L'exécutable finit avec le code 3 et nomme la mesure ; sinon avec 0.
#[test]
fn arena_check_exits_with_code_three() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("garde-fou-304");
    std::fs::create_dir_all(&dir).expect("dossier");
    let (high, low) = (dir.join("high.jsonl"), dir.join("low.jsonl"));
    std::fs::write(&high, duels(80).join("\n")).expect("résultats");
    std::fs::write(&low, duels(40).join("\n")).expect("résultats");
    let arena = |after: &std::path::Path, options: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_arena"))
            .arg("--merge")
            .arg(after)
            .args(options)
            .arg("--before")
            .arg(&high)
            .output()
            .expect("arena");
        let text = String::from_utf8(output.stdout).expect("UTF-8");
        (output.status.code(), text)
    };
    let (code, text) = arena(&low, &["--check"]);
    assert_eq!(code, Some(3), "{text}");
    assert!(text.contains("s, hard: Wins 80 % → 40 %"), "{text}");
    let (code, text) = arena(&high, &["--check"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("Check: no drop"), "{text}");
    // Sans `--check`, le bilan ne juge pas.
    let (code, text) = arena(&low, &[]);
    assert_eq!((code, text.contains("Check")), (Some(0), false), "{text}");
    // Le classement s'ajoute au bilan à la demande.
    let (_, text) = arena(&low, &["--ranking"]);
    assert!(text.contains("| normal | 1000 |"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
