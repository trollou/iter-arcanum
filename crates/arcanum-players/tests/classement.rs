//! Spec #304 : le classement des niveaux de l'ordinateur.

use arcanum_players::arena::ranking::{Ranking, ranking};

/// Une partie finie : `won` dit qui gagne, `None` si le scénario n'a pas de vainqueur.
fn game(scenario: &str, players: &[&str], seed: u64, won: &[Option<bool>]) -> String {
    let seats: Vec<serde_json::Value> = won
        .iter()
        .map(|won| serde_json::json!({"fame": 10, "score": 10, "won": won, "cities_conquered": 0}))
        .collect();
    serde_json::json!({
        "series": players.join("-"), "scenario": scenario, "players": players, "seed": seed,
        "outcome": "Finished", "seats": seats,
    })
    .to_string()
}

/// `games` duels, dont `first` gagne les `wins` premiers et partage les `shared` suivants.
fn duels(first: &str, second: &str, games: u64, wins: u64, shared: u64) -> Vec<String> {
    (0..games)
        .map(|seed| {
            let won = if seed < wins {
                [Some(true), Some(false)]
            } else if seed < wins + shared {
                [Some(true), Some(true)]
            } else {
                [Some(false), Some(true)]
            };
            game("blitz-conquest", &[first, second], seed, &won)
        })
        .collect()
}

fn elo(ranking: &Ranking, player: &str) -> f64 {
    let rank = ranking.ranks.iter().find(|rank| rank.player == player);
    rank.unwrap_or_else(|| panic!("{player} : {ranking:?}")).elo
}

// C13 — 64 victoires sur 100 valent 99 points ; Normal est à 1000, sans erreur.
#[test]
fn ranking_follows_win_rates() {
    let ranking = ranking(&duels("hard", "normal", 100, 64, 0));
    assert_eq!(elo(&ranking, "normal"), 1000.0);
    let hard = elo(&ranking, "hard");
    assert!((hard - 1099.0).abs() < 1.0, "{hard}");
    let players: Vec<&str> = ranking.ranks.iter().map(|r| r.player.as_str()).collect();
    assert_eq!(players, ["hard", "normal"]);
    assert_eq!(ranking.ranks[1].error, None);
    // 400 / ln 10 / √(n p (1 − p)).
    let error = ranking.ranks[0].error.expect("une erreur");
    assert!((error - 36.0).abs() < 1.0, "{error}");
}

// C14 — Une victoire partagée vaut une moitié à chacun, à quelque place que ce soit.
#[test]
fn shared_victory_counts_half() {
    let even = duels("hard", "normal", 60, 20, 20);
    assert!((elo(&ranking(&even), "hard") - 1000.0).abs() < 1e-6);
    // Les mêmes chiffres, une fois `hard` à la seconde place.
    let mut swapped = duels("hard", "normal", 60, 40, 0);
    swapped.extend(duels("normal", "hard", 60, 40, 0));
    assert!((elo(&ranking(&swapped), "hard") - 1000.0).abs() < 1e-6);
}

// C15 — Gagner toutes ses parties ne donne pas un écart infini.
#[test]
fn unbeaten_player_has_a_finite_rank() {
    let ranking = ranking(&duels("normal", "random", 100, 100, 0));
    let random = elo(&ranking, "random");
    // Une partie nulle fictive : 100,5 victoires contre 0,5.
    assert!((random - (1000.0 - 921.3)).abs() < 1.0, "{random}");
    assert!(ranking.ranks[1].error.expect("une erreur").is_finite());
}

// C16 — A bat B, B bat C, C bat A : les points ne le résument pas, chaque paire est signalée.
#[test]
fn surprising_pairs_are_listed() {
    let mut lines = duels("easy", "normal", 100, 70, 0);
    lines.extend(duels("normal", "hard", 100, 70, 0));
    lines.extend(duels("hard", "easy", 100, 70, 0));
    let circle = ranking(&lines);
    assert_eq!(circle.pairs.len(), 3);
    assert!(
        circle.pairs.iter().all(|pair| pair.surprising()),
        "{circle:?}"
    );
    assert_eq!(
        circle.to_string().matches("- surprising: ").count(),
        3,
        "{circle}"
    );
    // Une échelle régulière ne surprend pas.
    let mut lines = duels("normal", "easy", 100, 64, 0);
    lines.extend(duels("hard", "normal", 100, 64, 0));
    lines.extend(duels("hard", "easy", 100, 76, 0));
    let ladder = ranking(&lines);
    assert!(
        !ladder.pairs.iter().any(|pair| pair.surprising()),
        "{ladder:?}"
    );
    assert!(!ladder.to_string().contains("surprising"), "{ladder}");
}

// C17 — Seuls comptent les duels, de joueurs reliés à Normal, fût-ce par un intermédiaire.
#[test]
fn ranking_only_reads_connected_duels() {
    let mut lines = duels("easy", "normal", 20, 5, 0);
    lines.extend(duels("random", "easy", 20, 5, 0));
    let expected = ranking(&lines);
    assert_eq!(expected.ranks.len(), 3);
    // À trois, en équipe, contre soi-même, sans vainqueur, ou inachevée : rien ne change.
    let (won, lost) = (Some(true), Some(false));
    lines.extend([
        game(
            "blitz-conquest",
            &["normal", "easy", "hard"],
            1,
            &[won, lost, lost],
        ),
        game("blitz-cooperation", &["expert", "normal"], 1, &[won, won]),
        game("blitz-conquest", &["normal", "normal"], 1, &[won, lost]),
        game(
            "first-reconnaissance",
            &["expert", "normal"],
            1,
            &[None, None],
        ),
        game("blitz-conquest", &["expert", "normal"], 1, &[won, lost])
            .replace("Finished", "DecisionCap"),
    ]);
    assert_eq!(ranking(&lines), expected);
    // Deux joueurs qui ne se mesurent qu'entre eux ne sont pas classés.
    lines.extend(duels("a.ron", "b.ron", 10, 5, 0));
    let apart = ranking(&lines);
    assert_eq!(apart.unranked, ["a.ron", "b.ron"]);
    assert_eq!(apart.ranks, expected.ranks);
    assert!(
        apart.to_string().contains("- unranked: a.ron, b.ron"),
        "{apart}"
    );
}

// Le classement — Points, erreur, écart avec le joueur en dessous, et victoires par paire.
#[test]
fn ranking_is_written_in_markdown() {
    let mut lines = duels("normal", "easy", 100, 64, 0);
    lines.extend(duels("hard", "normal", 100, 64, 0));
    let text = ranking(&lines).to_string();
    for row in [
        "| hard | 1099 ± 36 | 99 |",
        "| normal | 1000 | 99 |",
        "| easy | 901 ± 36 | |",
        "| **hard** | | 64 % ± 5 | — |",
        "| **normal** | 36 % ± 5 | | 64 % ± 5 |",
    ] {
        assert!(text.lines().any(|line| line == row), "{row}\n{text}");
    }
}
