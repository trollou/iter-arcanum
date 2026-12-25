//! Issue #371 : le bilan de plusieurs fichiers de résultats (`--results`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::series::Series;

/// Une ligne de résultats, réduite à ce que le bilan lit.
#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    series: Option<String>,
    scenario: String,
    players: Vec<String>,
    seed: u64,
    outcome: serde_json::Value,
    seats: Vec<Seat>,
}

#[derive(Deserialize)]
struct Seat {
    fame: u32,
    score: Option<i64>,
    won: Option<bool>,
    cities_conquered: u32,
}

/// Le bilan, en Markdown, des lignes de résultats : par série et par joueur, victoires, Gloire,
/// score et cités, avec l'erreur type de la moyenne. `expected` : les séries voulues, pour compter
/// les parties manquantes. Une partie écrite deux fois ne compte qu'une fois.
pub fn merge(lines: &[String], expected: &[Series]) -> String {
    let mut games: BTreeMap<(String, String, Vec<String>, u64), Line> = BTreeMap::new();
    let mut unreadable = 0;
    for text in lines.iter().filter(|line| !line.trim().is_empty()) {
        match serde_json::from_str::<Line>(text) {
            Ok(line) => {
                // Sans fichier de séries, le scénario en tient lieu.
                let series = line.series.clone().unwrap_or_else(|| line.scenario.clone());
                let key = (
                    series,
                    line.scenario.clone(),
                    line.players.clone(),
                    line.seed,
                );
                games.insert(key, line);
            }
            Err(_) => unreadable += 1,
        }
    }
    let mut players: BTreeMap<(&str, &str), Vec<&Seat>> = BTreeMap::new();
    let mut played: BTreeMap<&str, u64> = BTreeMap::new();
    let mut anomalies: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for ((series, ..), line) in &games {
        *played.entry(series).or_default() += 1;
        if line.outcome != "Finished" {
            anomalies.entry(series).or_default().push(line.seed);
            continue;
        }
        for (player, seat) in line.players.iter().zip(&line.seats) {
            players.entry((series, player)).or_default().push(seat);
        }
    }
    let mut text = vec![
        "| Series | Player | Seats | Wins | Fame | Score | Took a city |".to_string(),
        "|---|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), seats) in &players {
        let wins: Vec<bool> = seats.iter().filter_map(|seat| seat.won).collect();
        let fames: Vec<f64> = seats.iter().map(|seat| f64::from(seat.fame)).collect();
        let scores: Vec<f64> = seats
            .iter()
            .filter_map(|seat| seat.score)
            .map(|score| score as f64)
            .collect();
        let cities = seats
            .iter()
            .filter(|seat| seat.cities_conquered > 0)
            .count();
        text.push(format!(
            "| {series} | {player} | {} | {} | {} | {} | {:.0} % |",
            seats.len(),
            rate(&wins),
            mean(&fames),
            mean(&scores),
            100.0 * cities as f64 / seats.len() as f64,
        ));
    }
    text.push(String::new());
    let mut wanted: BTreeMap<&str, u64> = BTreeMap::new();
    for series in expected {
        *wanted.entry(&series.name).or_default() += series.config.games;
    }
    for (series, wanted) in wanted {
        let played = played.get(series).copied().unwrap_or(0);
        text.push(format!("- {series}: {played} of {wanted} games"));
    }
    for (series, seeds) in anomalies {
        text.push(format!(
            "- {series}: {} anomalies left out, seeds {seeds:?}",
            seeds.len()
        ));
    }
    if unreadable > 0 {
        text.push(format!("- {unreadable} unreadable line(s) left out"));
    }
    text.join("\n")
}

/// Le taux de victoire et son erreur type ; « — » si la victoire est sans objet.
fn rate(wins: &[bool]) -> String {
    if wins.is_empty() {
        return "—".to_string();
    }
    let n = wins.len() as f64;
    let rate = wins.iter().filter(|&&won| won).count() as f64 / n;
    let error = (rate * (1.0 - rate) / n).sqrt();
    format!("{:.0} % ± {:.0}", 100.0 * rate, 100.0 * error)
}

/// La moyenne et son erreur type (écart type d'échantillon), sans erreur pour une seule valeur.
fn mean(values: &[f64]) -> String {
    if values.is_empty() {
        return "—".to_string();
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    if values.len() < 2 {
        return format!("{mean:.1}");
    }
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    format!("{mean:.1} ± {:.1}", (variance / n).sqrt())
}
