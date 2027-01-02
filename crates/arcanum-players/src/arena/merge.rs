//! Issue #371 : le bilan de plusieurs fichiers de résultats (`--results`).

use std::collections::BTreeMap;

use arcanum_core::AiLevel;
use serde::Deserialize;

use super::level_name;
use super::metrics::TeamCityFights;
use super::report::percentile_99;
use super::series::Series;

/// Le nom d'une série au bilan : avec et sans `--interactions`, `--epic` ou `--megapolis`, ce ne sont pas
/// les mêmes parties.
fn label(series: &str, interactions: bool, epic: bool, megapolis: Option<u8>) -> String {
    let mut label = series.to_string();
    if interactions {
        label += " (interactions)";
    }
    if epic {
        label += " (epic)";
    }
    if let Some(level) = megapolis {
        label += &format!(" (megapolis {level})");
    }
    label
}

/// Une ligne de résultats, réduite à ce que le bilan lit.
#[derive(Deserialize)]
pub(super) struct Line {
    #[serde(default)]
    series: Option<String>,
    pub(super) scenario: String,
    pub(super) players: Vec<String>,
    #[serde(default)]
    interactions: bool,
    #[serde(default)]
    epic: bool,
    #[serde(default)]
    megapolis: Option<u8>,
    seed: u64,
    outcome: serde_json::Value,
    pub(super) seats: Vec<Seat>,
}

#[derive(Deserialize)]
pub(super) struct Seat {
    fame: u32,
    score: Option<i64>,
    pub(super) won: Option<bool>,
    cities_conquered: u32,
    /// Absent des résultats d'avant la spec #402.
    #[serde(default)]
    team_city_fights: Option<TeamCityFights>,
    /// Issue #457 : le pire tour, et chaque tour (absent d'une version d'avant).
    #[serde(default)]
    max_turn_wait_us: Option<u64>,
    #[serde(default)]
    turn_waits_us: Vec<u64>,
}

/// Une partie : série, scénario, joueurs et graine. Deux versions jouent les mêmes clés.
pub(super) type Key = (String, String, Vec<String>, u64);

/// Les parties des lignes de résultats, et le nombre de lignes illisibles. Une partie écrite deux
/// fois ne compte qu'une fois.
pub(super) fn read(lines: &[String]) -> (BTreeMap<Key, Line>, usize) {
    let mut games = BTreeMap::new();
    let mut unreadable = 0;
    for text in lines.iter().filter(|line| !line.trim().is_empty()) {
        match serde_json::from_str::<Line>(text) {
            Ok(line) => {
                // Sans fichier de séries, le scénario en tient lieu.
                let series = line.series.clone().unwrap_or_else(|| line.scenario.clone());
                let series = label(&series, line.interactions, line.epic, line.megapolis);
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
    text.extend(wait_table(&games));
    text.push(String::new());
    let mut wanted: BTreeMap<String, u64> = BTreeMap::new();
    for series in expected {
        let name = label(
            &series.name,
            series.config.interactions,
            series.config.epic,
            series.config.megapolis,
        );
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
    pub(super) fn finished(&self) -> bool {
        self.outcome == "Finished"
    }

    /// Une partie en équipe, dont la victoire est commune.
    pub(super) fn team(&self) -> bool {
        self.scenario.ends_with("cooperation")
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

const SCORE: Measure = ("Score", false, |sample| sample.score);
const WINS: Measure = ("Wins", true, |sample| sample.won);
const MEASURES: [Measure; 4] = [
    ("Fame", false, |sample| Some(sample.fame)),
    SCORE,
    WINS,
    ("Took a city", true, |sample| {
        Some(f64::from(u8::from(sample.city)))
    }),
];

/// Une mesure avant et après, sur les mêmes parties.
struct Change {
    games: usize,
    before: String,
    after: String,
    gap: String,
    /// La baisse, en erreurs types, négative pour une hausse ; `None` pour une seule partie, dont l'erreur est inconnue.
    drop: Option<f64>,
}

impl Change {
    /// `None` si aucune des parties n'a cette mesure.
    fn of(samples: &[(Sample, Sample)], (_, percent, value): Measure) -> Option<Change> {
        let values: Vec<(f64, f64)> = samples
            .iter()
            .filter_map(|(old, new)| Some((value(old)?, value(new)?)))
            .collect();
        if values.is_empty() {
            return None;
        }
        let n = values.len() as f64;
        let before = values.iter().map(|pair| pair.0).sum::<f64>() / n;
        let after = values.iter().map(|pair| pair.1).sum::<f64>() / n;
        let gaps: Vec<f64> = values.iter().map(|(old, new)| new - old).collect();
        let show = |value: f64| {
            if percent {
                format!("{:.0} %", 100.0 * value)
            } else {
                format!("{value:.1}")
            }
        };
        let (mean, error) = mean_error(&gaps);
        Some(Change {
            games: values.len(),
            before: show(before),
            after: show(after),
            gap: if percent {
                gap(&gaps, 100.0, 0) + " pts"
            } else {
                gap(&gaps, 1.0, 1)
            },
            drop: error.map(|error| -mean / error),
        })
    }
}

/// Les parties finies des deux côtés, par série et par joueur.
type Pairs<'a> = BTreeMap<(&'a str, &'a str), Vec<(Sample, Sample)>>;

fn pairs<'a>(before: &BTreeMap<Key, Line>, after: &'a BTreeMap<Key, Line>) -> Pairs<'a> {
    let mut pairs = Pairs::new();
    for (key, new) in after.iter().filter(|(_, line)| line.finished()) {
        let Some(old) = before.get(key).filter(|line| line.finished()) else {
            continue;
        };
        for name in new.names() {
            pairs
                .entry((&key.0, name))
                .or_default()
                .push((Sample::of(old, name), Sample::of(new, name)));
        }
    }
    pairs
}

/// Issue #398 : la comparaison, en Markdown, de deux versions de l'ordinateur sur les mêmes parties,
/// finies des deux côtés. L'écart est la moyenne des différences partie par partie, avec son erreur
/// type.
pub fn compare(before: &[String], after: &[String]) -> String {
    let (before, unreadable) = read(before);
    let (after, _) = read(after);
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
    for (key, _) in after.iter().filter(|(_, line)| line.finished()) {
        if !before.get(key).is_some_and(Line::finished) {
            alone.entry(&key.0).or_default().1 += 1;
        }
    }
    let mut text = vec![
        "Before → after on the same games (gap: after − before, game by game)".to_string(),
        String::new(),
        "| Series | Player | Measure | Games | Before | After | Gap |".to_string(),
        "|---|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), samples) in &pairs(&before, &after) {
        for measure in MEASURES {
            if let Some(change) = Change::of(samples, measure) {
                text.push(format!(
                    "| {series} | {player} | {} | {} | {} | {} | {} |",
                    measure.0, change.games, change.before, change.after, change.gap
                ));
            }
        }
    }
    text.extend(wait_changes(&before, &after));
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

/// Les attentes d'un joueur sur une série, en microsecondes.
#[derive(Default)]
struct Waits {
    turns: Vec<u64>,
    longest: Option<Longest>,
}

/// Le plus long tour et de quoi retrouver sa partie : sa graine et, à plusieurs, l'ordre des
/// sièges, car une série rejoue ses graines dans chaque ordre.
struct Longest {
    wait: u64,
    seed: u64,
    seats: Option<String>,
}

impl Waits {
    /// Tous les sièges de `name` dans `line`.
    fn add(&mut self, line: &Line, name: &str) {
        for (_, seat) in line
            .players
            .iter()
            .zip(&line.seats)
            .filter(|(player, _)| *player == name)
        {
            self.turns.extend(&seat.turn_waits_us);
            // À égalité, la première graine.
            if let Some(wait) = seat.max_turn_wait_us
                && self.longest.as_ref().is_none_or(|worst| {
                    wait > worst.wait || (wait == worst.wait && line.seed < worst.seed)
                })
            {
                self.longest = Some(Longest {
                    wait,
                    seed: line.seed,
                    seats: (line.players.len() > 1).then(|| line.players.join(",")),
                });
            }
        }
    }

    fn mean(&self) -> Option<f64> {
        let n = self.turns.len();
        (n > 0).then(|| self.turns.iter().sum::<u64>() as f64 / n as f64)
    }

    fn p99(&self) -> Option<f64> {
        percentile_99(self.turns.clone()).map(|wait| wait as f64)
    }
}

fn seconds(us: Option<f64>) -> String {
    us.map_or_else(|| "—".to_string(), |us| format!("{:.2}", us / 1_000_000.0))
}

fn longest(turn: Option<&Longest>) -> String {
    let Some(turn) = turn else {
        return "—".to_string();
    };
    let seats = turn
        .seats
        .as_ref()
        .map_or_else(String::new, |seats| format!(", {seats}"));
    format!(
        "{} (seed {}{seats})",
        seconds(Some(turn.wait as f64)),
        turn.seed
    )
}

/// Issue #457 : l'attente d'un tour par série et par joueur, anomalies comprises (un tour qui ne
/// finit pas est le pire), comme au résumé de l'arène. Rien si les résultats n'en ont aucune.
fn wait_table(games: &BTreeMap<Key, Line>) -> Vec<String> {
    let mut players: BTreeMap<(&str, &str), Waits> = BTreeMap::new();
    for ((series, ..), line) in games {
        for name in line.names() {
            players.entry((series, name)).or_default().add(line, name);
        }
    }
    players.retain(|_, waits| waits.longest.is_some());
    if players.is_empty() {
        return Vec::new();
    }
    let mut text = vec![
        String::new(),
        "Wait per turn, in seconds".to_string(),
        String::new(),
        "| Series | Player | Turns | Mean | p99 | Longest |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    for ((series, player), waits) in players {
        text.push(format!(
            "| {series} | {player} | {} | {} | {} | {} |",
            waits.turns.len(),
            seconds(waits.mean()),
            seconds(waits.p99()),
            longest(waits.longest.as_ref()),
        ));
    }
    text
}

/// L'attente avant et après, sur les parties finies des deux côtés ; l'écart en pourcentage de
/// l'avant.
fn wait_changes(before: &BTreeMap<Key, Line>, after: &BTreeMap<Key, Line>) -> Vec<String> {
    let mut players: BTreeMap<(&str, &str), (Waits, Waits)> = BTreeMap::new();
    for (key, new) in after.iter().filter(|(_, line)| line.finished()) {
        let Some(old) = before.get(key).filter(|line| line.finished()) else {
            continue;
        };
        for name in new.names() {
            let (before, after) = players.entry((&key.0, name)).or_default();
            before.add(old, name);
            after.add(new, name);
        }
    }
    players.retain(|_, (before, after)| before.longest.is_some() || after.longest.is_some());
    if players.is_empty() {
        return Vec::new();
    }
    let mut text = vec![
        String::new(),
        "Wait per turn, in seconds, on the same games".to_string(),
        String::new(),
        "| Series | Player | Wait | Before | After | Gap |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    let gap = |before: Option<f64>, after: Option<f64>| match (before, after) {
        (Some(before), Some(after)) if before > 0.0 => {
            format!("{:+.0} %", 100.0 * (after - before) / before)
        }
        _ => "—".to_string(),
    };
    for ((series, player), (before, after)) in players {
        let mut row = |measure: &str, old: String, new: String, change: String| {
            text.push(format!(
                "| {series} | {player} | {measure} | {old} | {new} | {change} |"
            ));
        };
        for (measure, value) in [
            ("Mean", Waits::mean as fn(&Waits) -> Option<f64>),
            ("p99", Waits::p99),
        ] {
            let (old, new) = (value(&before), value(&after));
            row(measure, seconds(old), seconds(new), gap(old, new));
        }
        let worst = |waits: &Waits| waits.longest.as_ref().map(|turn| turn.wait as f64);
        row(
            "Longest",
            longest(before.longest.as_ref()),
            longest(after.longest.as_ref()),
            gap(worst(&before), worst(&after)),
        );
    }
    text
}

/// Au-delà de tant d'erreurs types, une baisse est signalée.
const ALERT: f64 = 2.5;

/// Spec #304 : le garde-fou. Ce qui s'est dégradé de `before` à `after`, une ligne par alerte : le score
/// d'un joueur seul, les victoires du plus fort niveau d'une partie à plusieurs, ou une anomalie nouvelle.
pub fn check(before: &[String], after: &[String]) -> Vec<String> {
    let (before, _) = read(before);
    let (after, _) = read(after);
    // Les joueurs jugés d'une série, et sur quoi : un adversaire plus faible perd aussi quand l'autre
    // progresse.
    let mut judged: BTreeMap<(&str, &str), Measure> = BTreeMap::new();
    let mut alerts = Vec::new();
    for (key, line) in &after {
        let names = line.names();
        let strongest = names.iter().map(|name| strength(name)).max();
        let measure = if line.players.len() > 1 { WINS } else { SCORE };
        for name in &names {
            if Some(strength(name)) == strongest {
                judged.insert((&key.0, name), measure);
            }
        }
        let known = before.get(key).is_some_and(|old| !old.finished());
        if !line.finished() && !known {
            alerts.push(format!(
                "{}, {}: new anomaly, seed {}",
                key.0,
                names.join(" and "),
                line.seed
            ));
        }
    }
    for (player, samples) in &pairs(&before, &after) {
        let Some(&measure) = judged.get(player) else {
            continue;
        };
        if let Some(change) = Change::of(samples, measure)
            && change.drop.is_some_and(|drop| drop > ALERT)
        {
            alerts.push(format!(
                "{}, {}: {} {} → {} ({})",
                player.0, player.1, measure.0, change.before, change.after, change.gap
            ));
        }
    }
    alerts
}

/// La place d'un joueur parmi les niveaux, du plus faible au plus fort ; un fichier de paramètres, dont
/// on ne sait rien, passe pour le plus fort.
fn strength(name: &str) -> usize {
    AiLevel::ALL
        .iter()
        .position(|&level| level_name(level) == name)
        .unwrap_or(AiLevel::ALL.len())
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
        let team = line.team();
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
