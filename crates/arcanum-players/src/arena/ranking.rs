//! Spec #304 : le classement des joueurs d'après leurs duels, en points Elo (modèle de Bradley-Terry), et
//! son Markdown.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::merge;

/// Un joueur classé.
#[derive(Clone, Debug, PartialEq)]
pub struct Rank {
    pub player: String,
    pub elo: f64,
    /// L'erreur type ; `None` pour Normal, qui fixe l'échelle.
    pub error: Option<f64>,
}

/// Les duels de deux joueurs, une victoire partagée comptant pour moitié.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub players: [String; 2],
    pub games: f64,
    /// Les victoires du premier.
    pub wins: f64,
    /// La part de victoires du premier que prédisent les points.
    pub predicted: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranking {
    /// Du plus fort au plus faible.
    pub ranks: Vec<Rank>,
    /// Les paires de joueurs classés.
    pub pairs: Vec<Pair>,
    /// Les joueurs que rien ne relie à Normal.
    pub unranked: Vec<String>,
}

/// Le joueur de référence, et ses points.
const REFERENCE: &str = "normal";
const REFERENCE_ELO: f64 = 1000.0;

/// Points Elo par unité de logarithme de cote : 400 points valent une cote de dix contre un.
fn elo_per_logit() -> f64 {
    400.0 / std::f64::consts::LN_10
}

impl Pair {
    /// La part de victoires du premier.
    fn rate(&self) -> f64 {
        self.wins / self.games
    }

    /// Vrai si le résultat s'écarte de plus de deux erreurs types de ce que prédisent les points.
    pub fn surprising(&self) -> bool {
        let error = (self.predicted * (1.0 - self.predicted) / self.games).sqrt();
        (self.rate() - self.predicted).abs() > 2.0 * error
    }
}

/// Les duels de deux joueurs différents : parties et victoires du premier par ordre alphabétique.
fn duels(lines: &[String]) -> BTreeMap<[String; 2], (f64, f64)> {
    let mut duels: BTreeMap<[String; 2], (f64, f64)> = BTreeMap::new();
    let (games, _) = merge::read(lines);
    for line in games
        .values()
        .filter(|line| line.finished() && !line.team())
    {
        let ([a, b], [first, second]) = (&line.players[..], &line.seats[..]) else {
            continue;
        };
        let (Some(first), Some(second)) = (first.won, second.won) else {
            continue;
        };
        let half = |won| if won { 0.5 } else { 0.0 };
        let wins = 0.5 + half(first) - half(second);
        let (key, wins) = match a.cmp(b) {
            Ordering::Less => ([a.clone(), b.clone()], wins),
            Ordering::Equal => continue,
            Ordering::Greater => ([b.clone(), a.clone()], 1.0 - wins),
        };
        let pair = duels.entry(key).or_default();
        pair.0 += 1.0;
        pair.1 += wins;
    }
    duels
}

/// Les joueurs que des duels relient à Normal, lui compris.
fn connected(duels: &BTreeMap<[String; 2], (f64, f64)>) -> BTreeSet<String> {
    let mut known = BTreeSet::from([REFERENCE.to_string()]);
    loop {
        let before = known.len();
        for pair in duels.keys() {
            if pair.iter().any(|player| known.contains(player)) {
                known.extend(pair.iter().cloned());
            }
        }
        if known.len() == before {
            return known;
        }
    }
}

/// L'inverse d'une matrice symétrique définie positive (Gauss-Jordan, sans pivot à choisir).
fn inverse(mut matrix: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let n = matrix.len();
    for (i, row) in matrix.iter_mut().enumerate() {
        row.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
    }
    for i in 0..n {
        let pivot = matrix[i][i];
        for value in &mut matrix[i] {
            *value /= pivot;
        }
        let row = matrix[i].clone();
        for (j, other) in matrix.iter_mut().enumerate() {
            let factor = other[i];
            if j != i {
                for (value, known) in other.iter_mut().zip(&row) {
                    *value -= factor * known;
                }
            }
        }
    }
    matrix.into_iter().map(|row| row[n..].to_vec()).collect()
}

/// Un duel de joueurs classés, réduit à leurs rangs : `None` pour Normal.
struct Match {
    sides: [Option<usize>; 2],
    games: f64,
    wins: f64,
}

impl Match {
    fn predicted(&self, strengths: &[f64]) -> f64 {
        let [a, b] = self.sides.map(|side| side.map_or(0.0, |i| strengths[i]));
        1.0 / (1.0 + (b - a).exp())
    }
}

/// Les forces qui expliquent le mieux tous les duels ensemble (méthode de Newton), et leur variance ; en
/// logarithme de cote, Normal à 0.
fn fit(matches: &[Match], players: usize) -> (Vec<f64>, Vec<f64>) {
    let mut strengths = vec![0.0; players];
    let mut variances = vec![0.0; players];
    // Le pas borné mène en quelques dizaines d'itérations même à un écart extrême.
    for _ in 0..200 {
        let mut slope = vec![0.0; players];
        let mut information = vec![vec![0.0; players]; players];
        for one in matches {
            // Une partie nulle fictive par paire : un joueur invaincu garde des points finis.
            let (games, wins) = (one.games + 1.0, one.wins + 0.5);
            let p = one.predicted(&strengths);
            let weight = games * p * (1.0 - p);
            for (side, sign) in one.sides.iter().zip([1.0, -1.0]) {
                let Some(i) = *side else { continue };
                slope[i] += sign * (wins - games * p);
                information[i][i] += weight;
            }
            if let [Some(a), Some(b)] = one.sides {
                information[a][b] -= weight;
                information[b][a] -= weight;
            }
        }
        let covariance = inverse(information);
        let mut largest: f64 = 0.0;
        for (i, row) in covariance.iter().enumerate() {
            let step: f64 = row.iter().zip(&slope).map(|(c, s)| c * s).sum();
            strengths[i] += step.clamp(-1.0, 1.0);
            variances[i] = row[i];
            largest = largest.max(step.abs());
        }
        if largest < 1e-10 {
            break;
        }
    }
    (strengths, variances)
}

/// Le classement des duels des lignes de résultats (`--results`).
pub fn ranking(lines: &[String]) -> Ranking {
    let duels = duels(lines);
    let connected = connected(&duels);
    let players: Vec<&String> = connected.iter().filter(|name| *name != REFERENCE).collect();
    let place = |name: &String| players.iter().position(|player| *player == name);
    let (known, apart): (Vec<_>, Vec<_>) = duels
        .iter()
        .partition(|(pair, _)| connected.contains(&pair[0]));
    let matches: Vec<Match> = known
        .iter()
        .map(|(pair, (games, wins))| Match {
            sides: [place(&pair[0]), place(&pair[1])],
            games: *games,
            wins: *wins,
        })
        .collect();
    let (strengths, variances) = fit(&matches, players.len());
    let mut ranks: Vec<Rank> = players
        .iter()
        .zip(strengths.iter().zip(&variances))
        .map(|(player, (strength, variance))| Rank {
            player: (*player).clone(),
            elo: REFERENCE_ELO + strength * elo_per_logit(),
            error: Some(variance.sqrt() * elo_per_logit()),
        })
        .collect();
    // Sans aucun duel, il n'y a rien à classer.
    if !ranks.is_empty() {
        ranks.push(Rank {
            player: REFERENCE.to_string(),
            elo: REFERENCE_ELO,
            error: None,
        });
    }
    ranks.sort_by(|a, b| b.elo.total_cmp(&a.elo));
    let unranked: BTreeSet<&String> = apart.iter().flat_map(|(pair, _)| pair.iter()).collect();
    Ranking {
        ranks,
        pairs: known
            .iter()
            .zip(&matches)
            .map(|((players, _), one)| Pair {
                players: (*players).clone(),
                games: one.games,
                wins: one.wins,
                predicted: one.predicted(&strengths),
            })
            .collect(),
        unranked: unranked.into_iter().cloned().collect(),
    }
}

impl Ranking {
    /// Les victoires de `row` contre `column` : part et erreur type ; « — » s'ils n'ont pas joué.
    fn cell(&self, row: &str, column: &str) -> String {
        if row == column {
            return String::new();
        }
        let find = |a: &str, b: &str| {
            let pair = self.pairs.iter().find(|pair| pair.players == [a, b])?;
            Some((pair.rate(), pair.games))
        };
        let found = find(row, column)
            .or_else(|| find(column, row).map(|(rate, games)| (1.0 - rate, games)));
        found.map_or("—".to_string(), |(rate, games)| {
            let error = (rate * (1.0 - rate) / games).sqrt();
            format!("{:.0} % ± {:.0}", 100.0 * rate, 100.0 * error)
        })
    }
}

impl std::fmt::Display for Ranking {
    /// En Markdown : les points, puis les victoires de la ligne contre la colonne.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "Ranking (Elo, two-player games, {REFERENCE} at {REFERENCE_ELO})\n"
        )?;
        writeln!(f, "| Player | Elo | Above the next |\n|---|---|---|")?;
        for (index, rank) in self.ranks.iter().enumerate() {
            let error = rank.error.map_or(String::new(), |e| format!(" ± {e:.0}"));
            let next = self.ranks.get(index + 1);
            let gap = next.map_or(String::new(), |next| format!("{:.0} ", rank.elo - next.elo));
            writeln!(f, "| {} | {:.0}{error} | {gap}|", rank.player, rank.elo)?;
        }
        let names: Vec<&str> = self.ranks.iter().map(|rank| rank.player.as_str()).collect();
        writeln!(f, "\n| Wins against | {} |", names.join(" | "))?;
        writeln!(f, "|---|{}", "---|".repeat(names.len()))?;
        for row in &names {
            write!(f, "| **{row}** |")?;
            for column in &names {
                match self.cell(row, column) {
                    cell if cell.is_empty() => write!(f, " |")?,
                    cell => write!(f, " {cell} |")?,
                }
            }
            writeln!(f)?;
        }
        writeln!(f)?;
        for pair in self.pairs.iter().filter(|pair| pair.surprising()) {
            writeln!(
                f,
                "- surprising: {} against {}, {:.0} % of wins, {:.0} % expected from the ranking",
                pair.players[0],
                pair.players[1],
                100.0 * pair.rate(),
                100.0 * pair.predicted
            )?;
        }
        if !self.unranked.is_empty() {
            writeln!(f, "- unranked: {}", self.unranked.join(", "))?;
        }
        Ok(())
    }
}
