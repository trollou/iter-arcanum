//! Issue #371 : le bilan de plusieurs fichiers de résultats (`--results`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::series::Series;

/// Le nom d'une série au bilan : avec et sans `--interactions`, ce ne sont pas les mêmes parties.
fn label(series: &str, interactions: bool) -> String {
    if interactions {
        format!("{series} (interactions)")
    } else {
        series.to_string()
    }
}

/// Une ligne de résultats, réduite à ce que le bilan lit.
#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    series: Option<String>,
    scenario: String,
    players: Vec<String>,
    #[serde(default)]
    interactions: bool,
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
                let series = label(&series, line.interactions);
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
    let mut players: BTreeMap<(&str, &str), Vec<Sample>> = BTreeMap::new();
    let mut played: BTreeMap<&str, u64> = BTreeMap::new();
    let mut anomalies: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for ((series, ..), line) in &games {
        *played.entry(series).or_default() += 1;
        if line.outcome != "Finished" {
            anomalies.entry(series).or_default().push(line.seed);
            continue;
        }
        let mut names: Vec<&str> = line.players.iter().map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        for name in names {
            players
                .entry((series, name))
                .or_default()
                .push(Sample::of(line, name));
        }
    }
    let mut text = vec![
        "| Series | Player | Games | Wins | Fame | Score | Took a city |".to_string(),
        "|---|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), samples) in &players {
        let wins: Vec<f64> = samples.iter().filter_map(|sample| sample.won).collect();
        let fames: Vec<f64> = samples.iter().map(|sample| sample.fame).collect();
        let scores: Vec<f64> = samples.iter().filter_map(|sample| sample.score).collect();
        let cities = samples.iter().filter(|sample| sample.city).count();
        text.push(format!(
            "| {series} | {player} | {} | {} | {} | {} | {:.0} % |",
            samples.len(),
            rate(&wins),
            mean(&fames),
            mean(&scores),
            100.0 * cities as f64 / samples.len() as f64,
        ));
    }
    text.push(String::new());
    let mut wanted: BTreeMap<String, u64> = BTreeMap::new();
    for series in expected {
        let name = label(&series.name, series.config.interactions);
        *wanted.entry(name).or_default() += series.config.games;
    }
    for (series, wanted) in wanted {
        let played = played.get(series.as_str()).copied().unwrap_or(0);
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

/// Issue #398 : la comparaison, en Markdown, de deux versions de l'ordinateur sur les mêmes parties.
pub fn compare(_before: &[String], _after: &[String]) -> String {
    todo!()
}

/// Ce qu'une partie dit d'un joueur : une seule observation, car ses sièges n'y sont pas
/// indépendants (en coopération, la victoire est commune).
struct Sample {
    won: Option<f64>,
    fame: f64,
    score: Option<f64>,
    city: bool,
}

impl Sample {
    /// Les sièges de `name` dans `line`, en moyenne ; une cité prise en coopération l'est par
    /// l'équipe, quel que soit le Seigneur.
    fn of(line: &Line, name: &str) -> Sample {
        let seats: Vec<&Seat> = line
            .players
            .iter()
            .zip(&line.seats)
            .filter(|(player, _)| *player == name)
            .map(|(_, seat)| seat)
            .collect();
        let average = |values: Vec<f64>| {
            let n = values.len() as f64;
            (!values.is_empty()).then(|| values.iter().sum::<f64>() / n)
        };
        let team = line.scenario.ends_with("cooperation");
        let took = |seat: &Seat| seat.cities_conquered > 0;
        Sample {
            won: average(
                seats
                    .iter()
                    .filter_map(|seat| seat.won)
                    .map(|won| f64::from(u8::from(won)))
                    .collect(),
            ),
            fame: average(seats.iter().map(|seat| f64::from(seat.fame)).collect()).unwrap_or(0.0),
            score: average(
                seats
                    .iter()
                    .filter_map(|seat| seat.score)
                    .map(|score| score as f64)
                    .collect(),
            ),
            city: if team {
                line.seats.iter().any(took)
            } else {
                seats.iter().any(|seat| took(seat))
            },
        }
    }
}

/// Le taux de victoire et son erreur type ; « — » si la victoire est sans objet. Une partie vaut la
/// part des sièges du joueur qui la gagnent.
fn rate(wins: &[f64]) -> String {
    if wins.is_empty() {
        return "—".to_string();
    }
    let n = wins.len() as f64;
    let rate = wins.iter().sum::<f64>() / n;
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
