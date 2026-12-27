//! Issue #371 : le bilan de plusieurs fichiers de résultats (`--results`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::metrics::TeamCityFights;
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
    /// Absent des résultats d'avant la spec #402.
    #[serde(default)]
    team_city_fights: Option<TeamCityFights>,
}

/// Une partie : série, scénario, joueurs et graine. Deux versions jouent les mêmes clés.
type Key = (String, String, Vec<String>, u64);

/// Les parties des lignes de résultats, et le nombre de lignes illisibles. Une partie écrite deux
/// fois ne compte qu'une fois.
fn read(lines: &[String]) -> (BTreeMap<Key, Line>, usize) {
    let mut games = BTreeMap::new();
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
    (games, unreadable)
}

/// Le bilan, en Markdown, des lignes de résultats : par série et par joueur, victoires, Gloire,
/// score et cités, avec l'erreur type de la moyenne. `expected` : les séries voulues, pour compter
/// les parties manquantes.
pub fn merge(lines: &[String], expected: &[Series]) -> String {
    let (games, unreadable) = read(lines);
    let mut players: BTreeMap<(&str, &str), Vec<Sample>> = BTreeMap::new();
    let mut played: BTreeMap<&str, u64> = BTreeMap::new();
    let mut anomalies: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for ((series, ..), line) in &games {
        *played.entry(series).or_default() += 1;
        if line.outcome != "Finished" {
            anomalies.entry(series).or_default().push(line.seed);
            continue;
        }
        for name in line.names() {
            players
                .entry((series, name))
                .or_default()
                .push(Sample::of(line, name));
        }
    }
    let mut text = vec![
        "| Series | Player | Games | Wins | Fame | Score | Took a city | Team city fights | None \
         defeated | Wounds per fight |"
            .to_string(),
        "|---|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), samples) in &players {
        let wins: Vec<f64> = samples.iter().filter_map(|sample| sample.won).collect();
        let fames: Vec<f64> = samples.iter().map(|sample| sample.fame).collect();
        let scores: Vec<f64> = samples.iter().filter_map(|sample| sample.score).collect();
        let cities = samples.iter().filter(|sample| sample.city).count();
        text.push(format!(
            "| {series} | {player} | {} | {} | {} | {} | {:.0} % | {} |",
            samples.len(),
            rate(&wins),
            mean(&fames),
            mean(&scores),
            100.0 * cities as f64 / samples.len() as f64,
            team_fights(samples),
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

impl Line {
    fn finished(&self) -> bool {
        self.outcome == "Finished"
    }

    /// Les joueurs de la partie, une fois chacun.
    fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.players.iter().map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

/// Une mesure d'une partie pour un joueur, et si elle se lit en pourcentage.
type Measure = (&'static str, bool, fn(&Sample) -> Option<f64>);

const MEASURES: [Measure; 4] = [
    ("Fame", false, |sample| Some(sample.fame)),
    ("Score", false, |sample| sample.score),
    ("Wins", true, |sample| sample.won),
    ("Took a city", true, |sample| {
        Some(f64::from(u8::from(sample.city)))
    }),
];

/// Issue #398 : la comparaison, en Markdown, de deux versions de l'ordinateur sur les mêmes parties,
/// finies des deux côtés. L'écart est la moyenne des différences partie par partie, avec son erreur
/// type.
pub fn compare(before: &[String], after: &[String]) -> String {
    let (before, unreadable) = read(before);
    let (after, _) = read(after);
    let mut pairs: BTreeMap<(&str, &str), Vec<(Sample, Sample)>> = BTreeMap::new();
    // Parties finies sans homologue : avant seulement, après seulement.
    let mut alone: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    let mut anomalies: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for (key, old) in &before {
        if !old.finished() {
            anomalies.entry(&key.0).or_default().push(old.seed);
        } else if !after.get(key).is_some_and(Line::finished) {
            alone.entry(&key.0).or_default().0 += 1;
        }
    }
    for (key, new) in after.iter().filter(|(_, line)| line.finished()) {
        let Some(old) = before.get(key).filter(|line| line.finished()) else {
            alone.entry(&key.0).or_default().1 += 1;
            continue;
        };
        for name in new.names() {
            pairs
                .entry((&key.0, name))
                .or_default()
                .push((Sample::of(old, name), Sample::of(new, name)));
        }
    }
    let mut text = vec![
        "Before → after on the same games (gap: after − before, game by game)".to_string(),
        String::new(),
        "| Series | Player | Measure | Games | Before | After | Gap |".to_string(),
        "|---|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), samples) in &pairs {
        for (name, percent, value) in MEASURES {
            let values: Vec<(f64, f64)> = samples
                .iter()
                .filter_map(|(old, new)| Some((value(old)?, value(new)?)))
                .collect();
            if values.is_empty() {
                continue;
            }
            let n = values.len() as f64;
            let before = values.iter().map(|pair| pair.0).sum::<f64>() / n;
            let after = values.iter().map(|pair| pair.1).sum::<f64>() / n;
            let gaps: Vec<f64> = values.iter().map(|(old, new)| new - old).collect();
            let (before, after, gap) = if percent {
                (
                    format!("{:.0} %", 100.0 * before),
                    format!("{:.0} %", 100.0 * after),
                    gap(&gaps, 100.0, 0) + " pts",
                )
            } else {
                (
                    format!("{before:.1}"),
                    format!("{after:.1}"),
                    gap(&gaps, 1.0, 1),
                )
            };
            text.push(format!(
                "| {series} | {player} | {name} | {} | {before} | {after} | {gap} |",
                values.len()
            ));
        }
    }
    text.push(String::new());
    for (series, (old, new)) in alone {
        text.push(format!(
            "- {series}: {old} game(s) only before, {new} only after"
        ));
    }
    for (series, seeds) in anomalies {
        text.push(format!(
            "- {series}: {} anomalies before, seeds {seeds:?}",
            seeds.len()
        ));
    }
    if unreadable > 0 {
        text.push(format!("- {unreadable} unreadable line(s) left out before"));
    }
    text.join("\n")
}

/// Spec #304 : le garde-fou. Ce qui s'est dégradé de `before` à `after`, une ligne par alerte.
pub fn check(_before: &[String], _after: &[String]) -> Vec<String> {
    todo!()
}

/// L'écart moyen, signé, et son erreur type ; sans erreur pour une seule partie.
fn gap(gaps: &[f64], scale: f64, decimals: usize) -> String {
    let (mean, error) = mean_error(gaps);
    let mean = format!("{:+.decimals$}", scale * mean);
    match error {
        Some(error) => format!("{mean} ± {:.decimals$}", scale * error),
        None => mean,
    }
}

/// Ce qu'une partie dit d'un joueur : une seule observation, car ses sièges n'y sont pas
/// indépendants (en coopération, la victoire est commune).
struct Sample {
    won: Option<f64>,
    fame: f64,
    score: Option<f64>,
    city: bool,
    /// En tout, tous ses sièges ensemble.
    fights: TeamCityFights,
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
            fights: total(seats.iter().filter_map(|seat| seat.team_city_fights)),
        }
    }
}

fn total(fights: impl Iterator<Item = TeamCityFights>) -> TeamCityFights {
    fights.fold(TeamCityFights::default(), |sum, one| TeamCityFights {
        started: sum.started + one.started,
        fruitless: sum.fruitless + one.fruitless,
        wounds: sum.wounds + one.wounds,
    })
}

/// Spec #402 : les combats de cité à plusieurs, la part sans défenseur vaincu et les Blessures par
/// combat ; « — » sans combat.
fn team_fights(samples: &[Sample]) -> String {
    let all = total(samples.iter().map(|sample| sample.fights));
    if all.started == 0 {
        return "— | — | —".to_string();
    }
    let per_fight = |count: u32| f64::from(count) / f64::from(all.started);
    format!(
        "{} | {:.0} % | {:.1}",
        all.started,
        100.0 * per_fight(all.fruitless),
        per_fight(all.wounds)
    )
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
fn mean_error(values: &[f64]) -> (f64, Option<f64>) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let error = (values.len() > 1).then(|| {
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
        (variance / n).sqrt()
    });
    (mean, error)
}

fn mean(values: &[f64]) -> String {
    if values.is_empty() {
        return "—".to_string();
    }
    match mean_error(values) {
        (mean, Some(error)) => format!("{mean:.1} ± {error:.1}"),
        (mean, None) => format!("{mean:.1}"),
    }
}
